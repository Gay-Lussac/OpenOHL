// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the search leaves: combinations solved in full, gaping, pulled and
//! sliding, against the ends and those it asks for solved so too. Fifty
//! invented frames under a structure on four legs that lean, stiff along them
//! and `across` times less across. Behind the words [`crate::giving`] says of it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use nalgebra::{SMatrix, SVector};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::Foot;

use super::*;
use crate::giving::with_law;

type F12 = SMatrix<f64, 12, 12>;

/// A frame, its ground and the structure on it.
#[derive(Debug, Clone, Copy)]
struct Of {
    /// Between the footings across and along, m.
    apart: [f64; 2],
    /// A pad's side, m.
    pad: f64,
    /// A beam's width and height, m.
    beam: [f64; 2],
    /// The soft ground's stiffness, Pa, and how much stiffer the stiff is;
    /// none: no highest given.
    soft: f64,
    times: Option<f64>,
    /// The beams lie on the ground.
    lies: bool,
    /// The legs' flexibility along them, m/N, and so many times that across.
    leg: f64,
    across: f64,
    /// The depth, m, and what a leg leans by.
    deep: f64,
    leans: f64,
    /// So many times the loads, kN.
    loads: f64,
    /// The ground falls away so much, degrees, that way, clockwise from ahead.
    slope: [f64; 2],
}

const PLAIN: Of = Of {
    apart: [6.0, 6.0],
    pad: 2.4,
    beam: [0.5, 0.8],
    soft: 20e6,
    times: Some(3.0),
    lies: true,
    leg: 1e-9,
    across: 30.0,
    deep: 2.5,
    leans: 0.12,
    loads: 60.0,
    slope: [0.0; 2],
};

/// Weight; wind over a side, over the other, over a corner; the corner with
/// the weight; a wire broken at an arm's end.
const LOADS: [(&str, [f64; 6]); 5] = [
    ("weight and side", [1.0, 0.0, -1.0, 0.0, 20.0, 0.0]),
    ("other side", [0.0, 1.0, 0.0, -20.0, 0.0, 0.0]),
    ("corner", [0.7, 0.7, 0.0, -14.0, 14.0, 0.0]),
    ("corner and weight", [0.7, 0.7, -2.0, -14.0, 14.0, 0.0]),
    ("twist", [0.0, 0.5, -1.0, -10.0, 0.0, 3.0]),
];

impl Of {
    fn foundation(&self) -> FoundationType {
        let Self {
            pad, beam, deep, ..
        } = self;
        FoundationType::parse(&format!(
            r#"
            id = "tied"
            [footing]
            length = "{pad} m"
            width = "{pad} m"
            pad_height = "0.6 m"
            chimney_width = "0.7 m"
            depth = "{deep} m"
            above_ground = "0.3 m"
            contact = "backfilled"
            [concrete]
            density = "2400 kg/m3"
            [frame]
            width = "{} m"
            height = "{} m"
            underside = "{} m"
            on_ground = {}
            origin = "test"
            elasticity = "30 GPa"
            cracked_share = 0.4
            "#,
            beam[0],
            beam[1],
            deep - 0.7,
            self.lies,
        ))
        .unwrap()
    }

    fn ground(&self) -> GroundProfile {
        let stiff = self.times.map_or(String::new(), |t| {
            format!("stiffness_upper = \"{} MPa\"", t * self.soft / 1e6)
        });
        GroundProfile::parse(&format!(
            r#"
            id = "sand"
            origin = "test"
            slope = "{} deg"
            slope_direction = "{} deg"
            dug_away_to = "0 m"
            [water]
            depth = "6 m"
            [[layer]]
            name = "Sand"
            weight = "19 kN/m3"
            weight_saturated = "21 kN/m3"
            friction_angle = "33 deg"
            stiffness = "{} MPa"
            {stiff}
            poisson_ratio = 0.3
            subgrade_constant = "40 MN/m3"
            "#,
            self.slope[0],
            self.slope[1],
            self.soft / 1e6
        ))
        .unwrap()
    }

    fn at(&self) -> [[f64; 2]; 4] {
        let [x, y] = self.apart.map(|a| a / 2.0);
        [[-x, -y], [x, -y], [x, y], [-x, y]]
    }

    fn feet(&self) -> Vec<Foot> {
        (self.at().iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{k}"),
                position: [*x, *y, 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .collect()
    }

    /// What the structure resists its feet's movements with, and the loads on
    /// feet that do not move.
    fn structure(&self) -> (F12, SMatrix<f64, 12, 5>) {
        let at = self.at();
        // The feet moved with a stiff structure, and what is square to that.
        let mut rigid = SMatrix::<f64, 12, 6>::zeros();
        let mut own = F12::zeros();
        for (k, [x, y]) in at.iter().enumerate() {
            let r = 3 * k;
            for i in 0..3 {
                rigid[(r + i, i)] = 1.0;
            }
            (rigid[(r + 2, 3)], rigid[(r + 2, 4)]) = (*y, -x);
            (rigid[(r, 5)], rigid[(r + 1, 5)]) = (-y, *x);
            let d = SVector::<f64, 3>::new(-x.signum() * self.leans, -y.signum() * self.leans, 1.0)
                .normalize();
            let along = d * d.transpose();
            let of = (along + (SMatrix::<f64, 3, 3>::identity() - along) * self.across) * self.leg;
            own.fixed_view_mut::<3, 3>(r, r).copy_from(&of);
        }
        let e = (rigid * rigid.transpose()).symmetric_eigen();
        let mut order: Vec<usize> = (0..12).collect();
        order.sort_by(|a, b| e.eigenvalues[*a].total_cmp(&e.eigenvalues[*b]));
        let square = SMatrix::<f64, 12, 6>::from_fn(|i, j| e.eigenvectors[(i, order[j])]);
        let loads = SMatrix::<f64, 6, 5>::from_fn(|i, j| 1e3 * self.loads * LOADS[j].1[i]);
        let held = rigid * (rigid.transpose() * rigid).try_inverse().unwrap() * loads;
        let stiff = square
            * (square.transpose() * own * square).try_inverse().unwrap()
            * square.transpose();
        (stiff, held - stiff * own * held)
    }
}

impl Of {
    /// The load case `load` as the search takes it, solved in nothing yet.
    fn case(&self, load: usize) -> Case {
        let (_, held) = self.structure();
        let on = held.column(load);
        Case {
            fixed: (0..4)
                .map(|k| FootLoad {
                    force: std::array::from_fn(|i| on[3 * k + i]),
                    moment: [0.0; 3],
                })
                .collect(),
            slip: vec![[0.0; 6]; 4],
            less: None,
            members: Vec::new(),
            solved: Vec::new(),
        }
    }
}

/// Members invented: what each has per force on the feet, most of it from
/// what strains the structure.
fn members(stiff: &F12) -> Vec<SVector<f64, 12>> {
    let mut seed = 7_u64;
    let mut any = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as f64 / f64::from(1_u32 << 31) * 2.0 - 1.0
    };
    let e = stiff.symmetric_eigen();
    (0..40)
        .map(|k| {
            let q = SVector::<f64, 12>::from_fn(|_, _| any());
            // (Without what the balance with the loads decides alone.)
            let strained: SVector<f64, 12> = (0..12)
                .filter(|i| e.eigenvalues[*i] > 1e-6 * e.eigenvalues.max())
                .map(|i| e.eigenvectors.column(i) * e.eigenvectors.column(i).dot(&q))
                .sum();
            strained + (q - strained) * (f64::from(k % 4) / 3.0)
        })
        .collect()
}

/// `case` solved in full in `state`.
fn solve(x: &Search, case: &Case, state: State) -> Option<Solved> {
    let loads = x.agreed(case, &x.line(case, state.cracked), &state, None)?;
    let feet = x.ties.rests(&state, &x.pushed(&loads)).ok()?.feet;
    Some(Solved { state, loads, feet })
}

/// Every foot of `of` moved by itself: the loads on all, the members' forces.
fn moved(of: &Of) -> (Vec<Vec<[f64; 6]>>, Vec<Vec<f64>>) {
    let (stiff, _) = of.structure();
    let q = members(&stiff);
    let loads: Vec<Vec<[f64; 6]>> = (0..24)
        .map(|j| {
            (0..4)
                .map(|k| {
                    std::array::from_fn(|i| {
                        if i < 3 && j % 6 < 3 {
                            0.0 - stiff[(3 * k + i, 3 * (j / 6) + j % 6)]
                        } else {
                            0.0
                        }
                    })
                })
                .collect()
        })
        .collect();
    let axial: Vec<Vec<f64>> = (0..24)
        .map(|j| {
            (q.iter())
                .map(|q| {
                    if j % 6 < 3 {
                        0.0 - (stiff.column(3 * (j / 6) + j % 6)).dot(q)
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();
    (loads, axial)
}

/// What came of a frame's load case.
struct Left {
    /// Solves in full asked for, and those of them without an answer.
    asked: usize,
    without: usize,
    /// How far any force goes beyond those solved: on a foot, under a footing,
    /// in the beams, in a member; with the ends alone, and with the search.
    beyond: [[f64; 4]; 2],
    /// Combinations tried, and without an answer.
    tried: [usize; 2],
}

const KINDS: [std::ops::Range<usize>; 3] = [
    0..4 * ON_FOOT,
    4 * ON_FOOT..FORCES - IN_BEAMS,
    FORCES - IN_BEAMS..FORCES,
];

/// The largest of the force `i`'s kind there is in `of`; of a member 1.
fn largest(of: &[f64], i: usize) -> f64 {
    let kind = |i: usize| match i {
        _ if i < KINDS[0].end => [0, 0, 1, 2, 2, 2, 2][i % ON_FOOT],
        _ if i < KINDS[1].end => 3 + [0, 0, 1, 2, 3, 4, 5, 6][(i - KINDS[1].start) % ON_GROUND],
        _ if i < FORCES => 10 + [0, 0, 1, 2, 3, 3, 4, 5, 5][i - KINDS[2].start],
        _ => 99,
    };
    if i >= FORCES {
        return 1.0;
    }
    (0..FORCES)
        .filter(|j| kind(*j) == kind(i))
        .map(|j| of[j])
        .fold(0.0, f64::max)
}

/// The load case `load` of `of` with the combinations `tried`, and all that the
/// search finds the worst in for one force or another.
fn left(of: &Of, load: usize, tried: &(dyn Fn(usize) -> bool + Sync)) -> Option<Left> {
    let q = members(&of.structure().0);
    let (loads, axial) = moved(of);
    let feet = of.feet();
    with_law(&of.foundation(), &of.ground(), &feet, |law| {
        let searches = (law.search(Structure {
            loads: &loads,
            axial: &axial,
        }))
        .unwrap()
        .unwrap();
        let x = &searches.0;
        let mut case = of.case(load);
        for state in law.states() {
            case.solved.extend(solve(x, &case, state));
        }
        if case.solved.is_empty() {
            return None;
        }
        case.members = (q.iter())
            .map(|q| {
                let on =
                    |l: &[FootLoad]| -> f64 { (0..12).map(|i| q[i] * l[i / 3].force[i % 3]).sum() };
                let most = (case.solved.iter())
                    .map(|s| on(&s.loads).abs())
                    .fold(on(&case.fixed).abs(), f64::max);
                Member {
                    force: on(&case.fixed),
                    // (Used to seven tenths there.)
                    resists: [most / 0.7; 2],
                }
            })
            .collect();
        // (A member that hardly carries anything is not made so thin.)
        let least = (case.members.iter().map(|m| m.resists[0])).fold(0.0, f64::max) / 5.0;
        for m in &mut case.members {
            m.resists = m.resists.map(|r| r.max(least));
        }
        let lines: Vec<Line> = (0..2).map(|c| x.line(&case, c == 1)).collect();
        let sizes = x.sizes(&lines);
        let take = |all: &mut Vec<f64>, of: &[f64]| {
            for (a, v) in all.iter_mut().zip(of) {
                *a = a.max(*v);
            }
        };
        let none = vec![f64::NEG_INFINITY; FORCES + 2 * q.len()];
        let mut ours = [none.clone(), none.clone()];
        for s in &case.solved {
            let of = x.solved(&case, s, &sizes).unwrap().over;
            ours.iter_mut().for_each(|o| take(o, &of));
        }
        let found = x.worst(std::slice::from_ref(&case)).remove(0);
        let mut without = 0;
        for w in &found {
            let Some(loads) = w.loads.clone() else {
                without += 1;
                continue;
            };
            let feet = x.ties.rests(&w.state, &x.pushed(&loads)).unwrap().feet;
            let state = w.state.clone();
            let s = Solved { state, loads, feet };
            take(&mut ours[1], &x.solved(&case, &s, &sizes).unwrap().over);
        }
        let all = Mutex::new((none, [0_usize; 2]));
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    loop {
                        let n = next.fetch_add(64, Ordering::Relaxed);
                        if n >= COMBINATIONS {
                            return;
                        }
                        for n in (n..n + 64).filter(|n| tried(*n)) {
                            let (ends, cracked) = numbered(n);
                            let v = solve(x, &case, x.ties.state(&ends, cracked))
                                .and_then(|s| x.solved(&case, &s, &sizes))
                                .map(|f| f.over);
                            let mut all = all.lock().unwrap();
                            all.1[0] += 1;
                            match v {
                                Some(v) => take(&mut all.0, &v),
                                None => all.1[1] += 1,
                            }
                        }
                    }
                });
            }
        });
        let (all, tried) = all.into_inner().unwrap();
        let beyond = ours.map(|o| {
            let of = |r: std::ops::Range<usize>| {
                r.map(|i| (all[i] - o[i]) / largest(&o, i))
                    .fold(0.0, f64::max)
            };
            let [a, b, c] = KINDS.map(of);
            [a, b, c, of(FORCES..o.len())]
        });
        Some(Left {
            asked: found.len(),
            without,
            beyond,
            tried,
        })
    })
    .unwrap()
}

/// The corners taken out one after the other move as all solved at once.
#[test]
fn every_combination_in_proportion() {
    let (loads, axial) = moved(&PLAIN);
    with_law(&PLAIN.foundation(), &PLAIN.ground(), &PLAIN.feet(), |law| {
        let searches = law
            .search(Structure {
                loads: &loads,
                axial: &axial,
            })
            .unwrap()
            .unwrap();
        let x = &searches.0;
        let case = PLAIN.case(2);
        let line = x.line(&case, true);
        let mut n = 0;
        for beds in [0, 5, 15] {
            let kind = 16 + beds;
            every(
                &x.kinds[kind].0,
                &line.springs,
                &line.corners,
                &mut |flags, u| {
                    n += 1;
                    if flags % 211 == 7 {
                        let all = x.moved(&line, (kind << 12) | flags).unwrap();
                        assert!((u - all).norm() < 1e-9 * all.norm(), "{kind} {flags:x}");
                    }
                },
            );
        }
        assert_eq!(n, 3 << 12);
    })
    .unwrap();
}

/// Of combinations without a result a few are solved in full, how many more
/// there are is handed on: loads no combination holds leave all of them.
#[test]
fn those_nothing_is_found_for_are_counted() {
    let full = |over: &[f64]| {
        Some(Full {
            over: over.to_vec(),
            springs: V::zeros(),
            loads: Vec::new(),
        })
    };
    let mut all: BTreeMap<usize, Option<Full>> = (10..10 + NONE + 3).map(|n| (n, None)).collect();
    all.insert(1, full(&[1.0, 0.0, 0.0]));
    all.insert(2, full(&[0.0, 0.5, 0.5]));
    all.insert(3, full(&[0.0, 1.0, 0.5]));
    all.insert(4, full(&[0.0, 0.0, 0.51]));
    // (1 is solved; 3 is the one the rest is near its worst in.)
    let few = fewest(&all, &[1]);
    assert_eq!(
        few,
        [&[3][..], &(10..10 + NONE).collect::<Vec<_>>()].concat()
    );
}

/// One frame, a part of all combinations: nothing much beyond what the search
/// asks for, and more than that beyond the ends alone.
#[test]
fn the_search_finds_the_worst() {
    let l = left(&PLAIN, 2, &|n| n % 257 == 3).unwrap();
    println!(
        "=== {:?} asked, beyond {:?}, {:?}",
        l.asked, l.beyond, l.tried
    );
    assert!(
        l.beyond[1].iter().all(|b| *b < 2.0 * NEAR),
        "{:?}",
        l.beyond
    );
    assert!(l.beyond[0].iter().any(|b| *b > 2.0 * NEAR));
    assert!(l.asked > 4 && l.asked < 120);
}

/// Weak to strong ground, its stiff end twice to ten times the soft one
/// or without a highest stiffness, beams short, long and
/// slender; and one frame after the other changed in one thing.
fn frames() -> Vec<(String, Of)> {
    let mut all = Vec::new();
    for (ground, soft) in [("weak", 3e6), ("middling", 20e6), ("strong", 100e6)] {
        for times in [Some(2.0), Some(3.0), Some(10.0), None] {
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
                    // (What the ground carries.)
                    loads: PLAIN.loads * (soft / PLAIN.soft).sqrt().min(1.0),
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
                slope: [12.0, 90.0],
                ..PLAIN
            },
        ),
        (
            "slope over a corner",
            Of {
                slope: [12.0, 45.0],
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
        ("deep", Of { deep: 5.0, ..PLAIN }),
        ("small pads", Of { pad: 1.5, ..PLAIN }),
        ("large pads", Of { pad: 3.5, ..PLAIN }),
    ];
    all.extend(changed.map(|(name, of)| (name.to_owned(), of)));
    all
}

/// Every frame and load case, a part of all combinations.
#[test]
#[ignore = "minutes"]
fn many_frames() {
    let every: usize = std::env::var("EVERY").map_or(61, |v| v.parse().unwrap());
    let begun = std::time::Instant::now();
    let mut most = [[[0.0_f64; 4]; 2]; 3];
    let mut asked = 0;
    for (name, of) in frames() {
        let at = of.times.map_or(2, |t| usize::from(t > 3.0));
        for (load, (on, _)) in LOADS.iter().enumerate() {
            let Some(l) = left(&of, load, &|n| n % every == 0) else {
                println!("=== {name} x{:?}, {}: no answer", of.times, on);
                continue;
            };
            asked = asked.max(l.asked);
            for (m, b) in most[at].iter_mut().flatten().zip(l.beyond.iter().flatten()) {
                *m = m.max(*b);
            }
            println!(
                "=== {name} x{:?}, {}: {:?} asked; {:.3?}; {:?}",
                of.times,
                on,
                [l.asked, l.without],
                l.beyond,
                l.tried
            );
        }
    }
    println!("=== most {most:.3?}; {asked:?}; {:.0?}", begun.elapsed());
}

/// All of them, in a few frames.
#[test]
#[ignore = "many minutes"]
fn all_in_full() {
    for (name, of) in [
        ("plain", PLAIN),
        (
            "more loaded",
            Of {
                loads: 110.0,
                ..PLAIN
            },
        ),
        (
            "weak ground",
            Of {
                soft: 5e6,
                times: Some(10.0),
                loads: 30.0,
                ..PLAIN
            },
        ),
    ] {
        let begun = std::time::Instant::now();
        match left(&of, 3, &|_| true) {
            Some(l) => println!(
                "=== {name}: {:?} asked; {:.3?}; {:?}; {:.0?}",
                [l.asked, l.without],
                l.beyond,
                l.tried,
                begun.elapsed()
            ),
            None => println!("=== {name}: no answer"),
        }
    }
}
