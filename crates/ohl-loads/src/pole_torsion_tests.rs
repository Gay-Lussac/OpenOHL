// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The torsion of a bent pole against the closed solution of a straight
//! shaft of one width, and what a check says of it, with an invented code.

use std::cell::Cell;

use ohl_structures_fe::check::not_safe;
use ohl_structures_fe::default_budget;
use ohl_structures_fe::pole::ShaftResult;

use super::*;
use crate::pole::{PoleCase, check_loadings};

/// Height, m; vertical load, N, and its arm, m; pull across the arm, N.
const TOP: f64 = 20.0;
const DOWN: f64 = 30e3;
const ARM: f64 = 1.5;
const PULL: f64 = 5e3;

/// A steel tube 400 × 8 mm all the way up, without a weight.
fn pole(more: &str) -> Pole {
    Pole::parse(&format!(
        "format = \"ohl-pole\"\nversion = 1\nid = \"p\"\nname = \"Invented\"\n\
         material = \"steel\"\nlength = \"20 m\"\ntop_diameter = \"400 mm\"\n\
         ground_diameter = \"400 mm\"\nwall = \"8 mm\"\nyield = \"355 MPa\"\ndrag = 1.0\n{more}"
    ))
    .unwrap()
}

fn elastic() -> Pole {
    pole("elasticity = \"210 GPa\"\n")
}

/// The load on its arm (x) and a pull at the top.
fn loads(down: f64, pull: [f64; 2]) -> Vec<PoleLoad> {
    let load = |x: f64, force: [f64; 3]| PoleLoad {
        point: [x, 0.0, TOP],
        force,
        moment: [0.0; 3],
    };
    vec![
        load(ARM, [0.0, 0.0, -down]),
        load(0.0, [pull[0], pull[1], 0.0]),
    ]
}

fn on<'a>(name: &'a str, loads: &'a [PoleLoad]) -> PoleLoading<'a> {
    PoleLoading {
        name,
        loads,
        wind: [0.0; 2],
        strength: 1.0,
        self_weight: 1.0,
        lean: [0.0; 2],
    }
}

/// An invented code: usage (M + T)/capacity.
struct Sum {
    capacity: f64,
    calls: Cell<usize>,
    /// From this call on it fails.
    fails_from: usize,
}

impl Sum {
    fn of(capacity: f64) -> Self {
        Self {
            capacity,
            calls: Cell::new(0),
            fails_from: usize::MAX,
        }
    }
}

impl ShaftCode for Sum {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        self.calls.set(self.calls.get() + 1);
        if self.calls.get() >= self.fails_from {
            return Err("the plugin stopped".into());
        }
        let results = (input.cases.iter())
            .map(|c| {
                let usage = |k: usize| (c.forces[k].moment + c.forces[k].torsion) / self.capacity;
                let section = (0..c.forces.len())
                    .rev()
                    .max_by(|a, b| usage(*a).total_cmp(&usage(*b)))
                    .unwrap();
                ShaftResult {
                    section,
                    usage: usage(section),
                    capacity: self.capacity,
                    check: "sum".into(),
                    basis: String::new(),
                    not_safe: None,
                }
            })
            .collect();
        Ok(ShaftAnswer {
            title: "Invented code".into(),
            results,
        })
    }
}

fn check(pole: &Pole, loads: &[PoleLoad], code: &Sum) -> PoleCheck {
    check_loadings(pole, &[on("a", loads)], true, code, &default_budget())
        .pop()
        .unwrap()
        .unwrap()
}

/// The torsion about the straight axis is 0: the pull goes through it. Bent
/// sideways by the load on the arm, by δ = e (sec kH − 1), k² = P/EI, the
/// pull at the top is δ beside the foot: T = H δ. Higher up from the closed
/// solution of both ways of bending.
#[test]
fn the_torsion_about_the_bent_axis_by_hand() {
    let ei = 210e9 * std::f64::consts::PI / 64.0 * (0.4_f64.powi(4) - 0.384_f64.powi(4));
    let k = (DOWN / ei).sqrt();
    let tip = ARM * (1.0 / (k * TOP).cos() - 1.0);
    let foot = PULL * tip;
    assert!((foot - 1295.0).abs() < 1.0, "{foot}");

    let l = loads(DOWN, [0.0, PULL]);
    let bent = Bent::of(&elastic(), &on("a", &l), &default_budget())
        .unwrap()
        .unwrap();
    let (a, b) = (-PULL * (k * TOP).tan() / (DOWN * k), PULL / (DOWN * k));
    let tip_y = PULL / DOWN * ((k * TOP).tan() / k - TOP);
    for z in [0.0, 5.0, 10.0, 15.0] {
        let (s, c) = (k * z).sin_cos();
        let (u, u1) = ((ARM + tip) * (1.0 - c), (ARM + tip) * k * s);
        let v = tip_y + PULL / DOWN * (TOP - z) + a * c + b * s;
        let v1 = -PULL / DOWN - a * k * s + b * k * c;
        let mx = -DOWN * (tip_y - v) - PULL * (TOP - z);
        let my = DOWN * (ARM + tip - u);
        let want = mx * u1 + my * v1 + PULL * (tip - u);
        let got = bent.torsion(z);
        assert!((got - want).abs() < 5e-3 * foot, "{z}: {got} {want}");
    }
}

/// The check is the code's with that torsion: its usage counts, and what
/// governs says why.
#[test]
fn the_usage_is_the_one_with_that_torsion() {
    let code = Sum::of(150e3);
    let c = check(&elastic(), &loads(DOWN, [0.0, PULL]), &code);
    assert_eq!(code.calls.get(), 2);
    let with = (c.moment + 1294.7) / 150e3;
    assert!((c.usage - with).abs() < 5e-5, "{} {with}", c.usage);
    assert_eq!(c.height, 0.0);
    let words = "Invented code at 0.0 m, torsion about the bent pole: sum";
    assert!(c.governs.starts_with(words), "{}", c.governs);
    // (Its own weight, not given, is said; of the torsion nothing is.)
    assert!(!c.governs.contains("straight pole"), "{}", c.governs);
    // Mirrored loads, the same check.
    let mirrored = check(&elastic(), &loads(DOWN, [0.0, -PULL]), &code);
    assert!((c.usage - mirrored.usage).abs() < 1e-12);
    assert_eq!(c.governs, mirrored.governs);
}

/// Where the torsion makes another height govern, all of the check is that
/// height's: here one with 1 kN m less capacity than the foot, 5 m up, in a
/// code that counts torsion only there.
#[test]
fn the_height_moment_and_capacity_are_that_answer_s() {
    struct Joint;
    impl ShaftCode for Joint {
        fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
            let up = input.heights.iter().position(|h| *h >= 5.0).unwrap();
            let results = (input.cases.iter())
                .map(|c| {
                    let foot = c.forces[0].moment / 150e3;
                    let there = (c.forces[up].moment + 100.0 * c.forces[up].torsion) / 149e3;
                    let (section, usage, capacity) = if there > foot {
                        (up, there, 149e3)
                    } else {
                        (0, foot, 150e3)
                    };
                    ShaftResult {
                        section,
                        usage,
                        capacity,
                        check: "sum".into(),
                        basis: "a joint".into(),
                        not_safe: None,
                    }
                })
                .collect();
            Ok(ShaftAnswer {
                title: "Invented code".into(),
                results,
            })
        }
    }
    let l = loads(DOWN, [0.0, PULL]);
    let of = |p: &Pole, p_delta: bool| {
        check_loadings(p, &[on("a", &l)], p_delta, &Joint, &default_budget())
            .pop()
            .unwrap()
            .unwrap()
    };
    let straight = of(&elastic(), false);
    assert_eq!((straight.height, straight.capacity), (0.0, 150e3));
    let bent = of(&elastic(), true);
    assert!(bent.height >= 5.0 && bent.height < 6.0, "{}", bent.height);
    assert_eq!(bent.capacity, 149e3);
    assert!(bent.moment < straight.moment, "{}", bent.moment);
    assert!(bent.usage > straight.usage);
    let words = "a joint, torsion about the bent pole";
    assert!(bent.governs.contains(words), "{}", bent.governs);
}

/// The worst of the load cases is found with it: a pull along the arm bends
/// the pole more than one across it, by less than the second twists it.
#[test]
fn the_ranking_of_the_load_cases_uses_it() {
    let code = Sum::of(150e3);
    let across = loads(DOWN, [0.0, PULL]);
    let moment = {
        // (In a code of its own: without P-Delta's second question.)
        let c = check(&elastic(), &across, &Sum::of(1e12));
        c.moment
    };
    // The pull along the arm whose moment is 0.5 kN m more.
    let along = |h: f64| loads(DOWN, [h, 0.0]);
    let (mut low, mut high) = (0.0, 2.0 * PULL);
    for _ in 0..50 {
        let mid = 0.5 * (low + high);
        if check(&elastic(), &along(mid), &code).moment < moment + 500.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    let along = along(high);
    let cases = [on("along", &along), on("across", &across)];
    let [a, b] = check_loadings(&elastic(), &cases, true, &code, &default_budget())
        .into_iter()
        .map(Result::unwrap)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    assert!(a.moment > b.moment, "{} {}", a.moment, b.moment);
    assert!(usage_order(b.usage, a.usage).is_gt(), "{b:?} {a:?}");
}

/// Bent in the plane of its loads a pole does not twist: the code is asked
/// once.
#[test]
fn bent_in_one_plane_the_code_is_asked_once() {
    let code = Sum::of(150e3);
    let c = check(&elastic(), &loads(DOWN, [PULL, 0.0]), &code);
    assert_eq!(code.calls.get(), 1);
    assert!(!c.governs.contains("torsion"), "{}", c.governs);
}

/// However little it is, it counts: 0.03 percentage points here, and 99.9 %
/// that become more than the whole.
#[test]
fn a_little_counts_too() {
    let quarter = loads(DOWN, [0.0, 0.2 * PULL]);
    let of = |capacity: f64| check(&elastic(), &quarter, &Sum::of(capacity));
    let c = of(1e6);
    let more = c.usage - c.moment / 1e6;
    assert!((more - 0.2 * 1294.7 / 1e6).abs() < 2e-6, "{more}");
    let c = of(c.moment / 0.999);
    assert!(c.moment / c.capacity < 1.0 && c.usage > 1.0, "{c:?}");
}

/// A code that gives less with more torsion does not lower the check.
#[test]
fn never_lower_than_the_first_answer() {
    struct Less(Cell<usize>);
    impl ShaftCode for Less {
        fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
            let first = Sum::of(150e3).check_shaft(input)?;
            self.0.set(self.0.get() + 1);
            let results = (first.results.into_iter())
                .map(|r| ShaftResult {
                    usage: 0.5 / self.0.get() as f64,
                    ..r
                })
                .collect();
            Ok(ShaftAnswer { results, ..first })
        }
    }
    let code = Less(Cell::new(0));
    let l = loads(DOWN, [0.0, PULL]);
    let c = check_loadings(&elastic(), &[on("a", &l)], true, &code, &default_budget())
        .pop()
        .unwrap()
        .unwrap();
    assert_eq!((code.0.get(), c.usage), (2, 0.5));
    assert!(!c.governs.contains("torsion"), "{}", c.governs);
}

/// Each load case gets its own answer, also after one that buckles and is
/// not sent to the code.
#[test]
fn each_load_case_has_its_own() {
    let (buckles, plane, twists) = (
        loads(1e6, [0.0, PULL]),
        loads(DOWN, [PULL, 0.0]),
        loads(DOWN, [0.0, PULL]),
    );
    let cases = [
        on("buckles", &buckles),
        on("plane", &plane),
        on("twists", &twists),
    ];
    let code = Sum::of(150e3);
    let bent: Vec<bool> = check_loadings(&elastic(), &cases, true, &code, &default_budget())
        .into_iter()
        .map(|c| c.unwrap().governs.contains(BENT))
        .collect();
    assert_eq!(bent, [false, false, true]);
    assert_eq!(code.calls.get(), 2);
}

/// No second answer: the check as it was, not on the safe side.
#[test]
fn a_code_that_fails_the_second_time() {
    let code = Sum {
        fails_from: 2,
        ..Sum::of(150e3)
    };
    let c = check(&elastic(), &loads(DOWN, [0.0, PULL]), &code);
    assert!((c.usage - c.moment / 150e3).abs() < 1e-12);
    assert!(not_safe(&c.governs));
    for words in [
        "not known (the plugin stopped)",
        "safe once its shaft is checked with the bent pole's torsion]",
    ] {
        assert!(c.governs.contains(words), "{}", c.governs);
    }
}

/// Without P-Delta, or with a capacity of its own, the check says what it
/// leaves out itself.
#[test]
fn not_beside_what_is_said_already() {
    let l = loads(DOWN, [0.0, PULL]);
    let own = pole("elasticity = \"210 GPa\"\nmoment_capacity = \"150 kN m\"\n");
    for (p, p_delta) in [(&own, true), (&elastic(), false), (&pole(""), true)] {
        let code = Sum::of(150e3);
        let c = check_loadings(p, &[on("a", &l)], p_delta, &code, &default_budget())
            .pop()
            .unwrap()
            .unwrap();
        assert!(!c.governs.contains("torsion is taken"), "{}", c.governs);
        assert!(!c.governs.contains(BENT), "{}", c.governs);
        assert!(code.calls.get() <= 1);
    }
}

/// A straight pole on a base that leans is not twisted by a pull through its
/// axis: the lever beside the foot and the lean of the moment cancel. And a
/// load case's check goes the same way as the command line's.
#[test]
fn on_a_leaning_base() {
    let pole = elastic();
    let l = loads(0.0, [0.0, PULL]);
    let leaning = PoleLoading {
        lean: [0.01, 0.0],
        ..on("a", &l)
    };
    let bent = Bent::of(&pole, &leaning, &default_budget())
        .unwrap()
        .unwrap();
    // (The lever alone: 0.01 × 20 m × 5 kN = 1 kN m.)
    let t = bent.torsion(0.0);
    assert!(t.abs() < 1.0, "{t}");

    let mut case = PoleCase::new(1.0, 1.0);
    case.loads = loads(DOWN, [0.0, PULL]);
    let code = Sum::of(150e3);
    let (c, _) = case.check("a", &pole, &code, &default_budget()).unwrap();
    assert_eq!(c, check(&pole, &case.loads, &code));
}
