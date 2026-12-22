// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a design code is asked of a pole's shaft and what the check makes
//! of its answer (2026-12-22, roadmap O4 stage 3), with an invented code:
//! the forces along the shaft by hand, one call with every load case, the
//! words of what governs, a failing code never a pass. The design codes'
//! own numbers are tested in their plugins and, with the pole check, in
//! `ohl-member-check`.

use std::cell::RefCell;

use crate::pole::{
    NoShaftCode, Pole, PoleLoad, PoleLoading, ShaftAnswer, ShaftCase, ShaftCode, ShaftInput,
    ShaftResult, check_pole_cases, check_pole_leaning,
};
use crate::{check_pole, default_budget};

/// An invented code: a section's usage is N/1 MN + M/1 MN m + V/1 MN +
/// T/1 MN m over the strength factor. Keeps what it was asked.
#[derive(Default)]
struct Invented {
    /// Per call, the heights and the load cases sent.
    asked: RefCell<Vec<(Vec<f64>, Vec<ShaftCase>)>>,
    basis: &'static str,
    not_safe: Option<&'static str>,
}

impl ShaftCode for Invented {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        self.asked
            .borrow_mut()
            .push((input.heights.clone(), input.cases.clone()));
        let results = input
            .cases
            .iter()
            .map(|c| {
                let (mut section, mut usage) = (0, f64::NEG_INFINITY);
                for (k, f) in c.forces.iter().enumerate() {
                    let u =
                        (f.axial.abs() + f.moment + f.shear + f.torsion.abs()) / 1e6 / c.strength;
                    if u > usage {
                        (section, usage) = (k, u);
                    }
                }
                ShaftResult {
                    section,
                    usage,
                    capacity: 1e6,
                    check: "shares (1.1)".into(),
                    basis: self.basis.into(),
                    not_safe: self.not_safe.map(str::to_owned),
                }
            })
            .collect();
        Ok(ShaftAnswer {
            title: "Invented code".into(),
            results,
        })
    }
}

/// One load case of `loads` alone, upright, no wind.
fn loading<'a>(name: &'a str, loads: &'a [PoleLoad]) -> PoleLoading<'a> {
    PoleLoading {
        name,
        loads,
        wind: [0.0; 2],
        strength: 1.0,
        self_weight: 1.0,
        lean: [0.0; 2],
    }
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * b.abs().max(1.0)
}

const STEEL: &str = "format = \"ohl-pole\"\nversion = 1\nid = \"s\"\nmaterial = \"steel\"\n\
     length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"400 mm\"\n\
     ground_diameter = \"400 mm\"\nwall = \"8 mm\"\n";

const WOOD: &str = "format = \"ohl-pole\"\nversion = 1\nid = \"w\"\nmaterial = \"wood\"\n\
     length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"300 mm\"\n\
     ground_diameter = \"300 mm\"\nstrength_class = \"C24\"\ndensity = \"650 kg/m3\"\n";

/// Which method checks a pole, by its name in the files: a hollow steel
/// shaft with its yield stress its code's (ASCE/SEI 48-19 the default), a
/// solid wood pole with its strength class SIA 265's; none with a capacity
/// of its own.
#[test]
fn a_poles_method_by_its_name() {
    let steel = |extra: &str| Pole::parse(&format!("{STEEL}{extra}"));
    let of = |extra: &str| steel(extra).unwrap().code_method();
    assert_eq!(of("yield = \"345 MPa\"\n"), Some("asce48-19"));
    assert_eq!(
        of("yield = \"345 MPa\"\ncode = \"sia263-2013\"\n"),
        Some("sia263-2013")
    );
    assert_eq!(
        of("yield = \"345 MPa\"\nmoment_capacity = \"500 kN m\"\n"),
        None
    );
    let e = steel("yield = \"345 MPa\"\ncode = \"other\"\n").unwrap_err();
    assert!(e.contains("asce48-19 (default) or sia263-2013"), "{e}");
    // Neither a capacity nor a yield stress: refused, naming the yield.
    let e = steel("").unwrap_err();
    assert!(e.contains("yield"), "{e}");
    assert_eq!(
        Pole::parse(WOOD).unwrap().code_method(),
        Some("sia265-2012")
    );
}

/// The forces a code is sent, by hand: 10 kN across and 20 kN down at the
/// top of a 10 m shaft: N 20 kN and V 10 kN at every height below it, M
/// 10 kN × (10 m − h), at 41 heights from the ground line to the top; every
/// load case in one call; the words of what governs.
#[test]
fn a_code_is_asked_once_with_every_load_case() {
    let pole = Pole::parse(&format!("{STEEL}yield = \"345 MPa\"\n")).unwrap();
    let loads = [PoleLoad {
        point: [0.0, 0.0, 10.0],
        force: [10e3, 0.0, -20e3],
        moment: [0.0; 3],
    }];
    let half = [PoleLoad {
        force: [5e3, 0.0, -10e3],
        ..loads[0]
    }];
    let code = Invented {
        basis: "as given",
        not_safe: Some("something not checked (1.2)"),
        ..Invented::default()
    };
    let cases = [
        loading("full", &loads),
        PoleLoading {
            strength: 0.5,
            ..loading("half", &half)
        },
    ];
    let c = check_pole_cases(&pole, &cases, false, &code, &default_budget());
    let asked = code.asked.borrow();
    assert_eq!(asked.len(), 1);
    let (heights, sent) = &asked[0];
    assert_eq!(heights.len(), 41);
    assert_eq!((heights[0], heights[40]), (0.0, 10.0));
    assert_eq!(
        sent.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        ["full", "half"]
    );
    for (h, f) in heights.iter().zip(&sent[0].forces).take(40) {
        assert!(close(f.axial, 20e3, 1e-12), "{h}: {f:?}");
        assert!(close(f.shear, 10e3, 1e-12), "{h}: {f:?}");
        assert!(close(f.moment, 10e3 * (10.0 - h), 1e-9), "{h}: {f:?}");
        assert!(f.torsion.abs() < 1e-9, "{h}: {f:?}");
    }
    let c: Vec<_> = c.into_iter().map(Result::unwrap).collect();
    // (20 + 100 + 10)/1000; half of it over a strength factor of 0.5.
    assert!(close(c[0].usage, 0.13, 1e-12), "{c:?}");
    assert!(close(c[1].usage, 0.13, 1e-12), "{c:?}");
    assert_eq!((c[0].height, c[0].capacity), (0.0, 1e6));
    assert_eq!(
        c[1].governs,
        "Invented code at 0.0 m, as given: shares (1.1) × 0.5; moment 50.0 kN m [not on the \
         safe side: P-Delta not computed (P-Delta turned off): the moments are first order, low \
         by the amplification, something not checked (1.2)]"
    );
}

/// Torsion and a post insulator's twisting moment reach the code: 3 kN m
/// about the axis is the couple of ±3 kN across at y = ±0.5 m.
#[test]
fn a_twisting_moment_reaches_the_code() {
    let pole = Pole::parse(&format!("{STEEL}yield = \"345 MPa\"\n")).unwrap();
    let at = |point: [f64; 3], force: [f64; 3], moment: [f64; 3]| PoleLoad {
        point,
        force,
        moment,
    };
    let top = at([0.0, 0.0, 10.0], [10e3, 0.0, -20e3], [0.0; 3]);
    let t = 3e3;
    let twisted = [top, at([0.0, 0.0, 10.0], [0.0; 3], [0.0, 0.0, t])];
    let pair = [
        top,
        at([0.0, 0.5, 10.0], [-t, 0.0, 0.0], [0.0; 3]),
        at([0.0, -0.5, 10.0], [t, 0.0, 0.0], [0.0; 3]),
    ];
    let code = Invented::default();
    let c = check_pole_cases(
        &pole,
        &[
            loading("plain", &[top]),
            loading("twisted", &twisted),
            loading("pair", &pair),
        ],
        false,
        &code,
        &default_budget(),
    );
    let u: Vec<f64> = c.into_iter().map(|c| c.unwrap().usage).collect();
    assert!(close(u[1], u[2], 1e-9), "{u:?}");
    assert!(close(u[1], u[0] + 0.003, 1e-9), "{u:?}");
}

/// A solid wood pole's own weight is in its axial force, and in the moment
/// of a tilted base's lean (2026-12-21; before, only a hollow shaft's).
///
/// By hand, a cylinder D = 0.3 m, 10 m above the ground, 650 kg/m³:
/// A = π·0.3²/4 = 0.0706858 m², its weight 0.0706858 × 10 × 650 × 9.80665
/// = 4 505.8 N. With 20 kN down and 5 kN across at the top, at the ground
/// N = 24 505.8 N, M = 50 kN·m. Leaning by 0.01 the top load is 0.1 m off,
/// the weight's middle 0.05 m: M = 50 000 + 2 000 + 225.3 = 52 225.3 N·m.
#[test]
fn a_wood_pole_carries_its_own_weight() {
    let pole = Pole::parse(WOOD).unwrap();
    let loads = [PoleLoad {
        point: [0.0, 0.0, 10.0],
        force: [5e3, 0.0, -20e3],
        moment: [0.0; 3],
    }];
    for (factor, lean, n, m) in [
        (0.0, [0.0; 2], 20_000.0, 50_000.0),
        (1.0, [0.0; 2], 24_505.8, 50_000.0),
        (1.5, [0.0; 2], 26_758.7, 50_000.0),
        (1.0, [0.01, 0.0], 24_505.8, 52_225.3),
    ] {
        let code = Invented::default();
        let case = PoleLoading {
            self_weight: factor,
            lean,
            ..loading("own weight", &loads)
        };
        check_pole_cases(&pole, &[case], false, &code, &default_budget())
            .pop()
            .unwrap()
            .unwrap();
        let f = code.asked.borrow()[0].1[0].forces[0];
        assert!(
            close(f.axial, n, 1e-5) && close(f.moment, m, 1e-5),
            "{factor} {lean:?}: {f:?}, by hand {n} {m}"
        );
    }
}

/// A code that fails, answers for too few load cases or is not at hand: no
/// result, said NOT CHECKED, NOT ON THE SAFE SIDE; a load case that is
/// itself refused keeps its own message, a pole that buckles needs no code.
#[test]
fn a_failing_code_is_never_a_pass() {
    struct Failing;
    impl ShaftCode for Failing {
        fn check_shaft(&self, _: &ShaftInput) -> Result<ShaftAnswer, String> {
            Err("NOT CHECKED: the code is missing".into())
        }
    }
    struct Short;
    impl ShaftCode for Short {
        fn check_shaft(&self, _: &ShaftInput) -> Result<ShaftAnswer, String> {
            Ok(ShaftAnswer {
                title: "Short code".into(),
                results: Vec::new(),
            })
        }
    }
    let pole = Pole::parse(&format!(
        "{STEEL}yield = \"345 MPa\"\nelasticity = \"210 GPa\"\n"
    ))
    .unwrap();
    let load = |force: [f64; 3]| {
        [PoleLoad {
            point: [0.0, 0.0, 10.0],
            force,
            moment: [0.0; 3],
        }]
    };
    let (good, bad, heavy) = (
        load([1e3, 0.0, -1e3]),
        load([f64::NAN, 0.0, 0.0]),
        load([1e3, 0.0, -1e9]),
    );
    let cases = [
        loading("good", &good),
        loading("bad", &bad),
        loading("heavy", &heavy),
    ];
    let run = |code: &dyn ShaftCode| check_pole_cases(&pole, &cases, true, code, &default_budget());
    let c = run(&Failing);
    assert_eq!(
        c[0].as_ref().unwrap_err(),
        "NOT CHECKED: the code is missing"
    );
    assert!(c[1].as_ref().unwrap_err().contains("load 1"), "{c:?}");
    let buckled = c[2].as_ref().unwrap();
    assert!(
        buckled.usage.is_infinite() && buckled.governs.contains("buckles"),
        "{buckled:?}"
    );
    for (code, word) in [
        (&Short as &dyn ShaftCode, "Short code"),
        (&NoShaftCode, "asce48-19"),
    ] {
        let e = run(code)[0].clone().unwrap_err();
        assert!(
            e.contains("NOT CHECKED, NOT ON THE SAFE SIDE") && e.contains(word),
            "{e}"
        );
    }
    // The checks without a code refuse it as well.
    let b = default_budget();
    assert!(check_pole(&pole, &good, [0.0; 2], 1.0, true, &b).is_err());
    assert!(check_pole_leaning(&pole, &good, [0.0; 2], 1.0, 1.0, [0.01, 0.0], true, &b).is_err());
}

/// A centred vertical load above the buckling load is found to buckle
/// (2026-12-22; before, nothing bent the pole, the solve ended at its
/// first iteration and the pole passed at any load). A tube of one section
/// fixed at the ground line, free at its top: P_cr = π²EI/(4H²) (Euler).
#[test]
fn a_centred_load_above_the_buckling_load_buckles() {
    // No weight: P_cr is the load's alone.
    let text = format!("{STEEL}moment_capacity = \"500 kN m\"\nelasticity = \"210 GPa\"\n");
    let pole = Pole::parse(&format!("{text}density = \"1e-6 kg/m3\"\n")).unwrap();
    let (d, t, h): (f64, f64, f64) = (0.4, 0.008, 10.0);
    let i = std::f64::consts::PI / 64.0 * (d.powi(4) - (d - 2.0 * t).powi(4));
    let p_cr = std::f64::consts::PI.powi(2) * 210e9 * i / (4.0 * h * h);
    let usage = |share: f64, off: f64, lean: [f64; 2], pole: &Pole| {
        let loads = [PoleLoad {
            point: [off, 0.0, h],
            force: [0.0, 0.0, -share * p_cr],
            moment: [0.0; 3],
        }];
        let case = PoleLoading {
            lean,
            ..loading("down", &loads)
        };
        let c = check_pole_cases(pole, &[case], true, &NoShaftCode, &default_budget())
            .pop()
            .unwrap()
            .unwrap();
        assert_eq!(
            c.usage.is_infinite(),
            c.governs.contains("buckles"),
            "{c:?}"
        );
        c
    };
    // Below: stands, nothing bends it.
    for share in [0.0, 0.5, 0.99] {
        let c = usage(share, 0.0, [0.0; 2], &pole);
        assert_eq!((c.usage, c.amplification), (0.0, 1.0), "{share}: {c:?}");
    }
    // Above, by one per cent and far above: buckles, whether nothing bends
    // it, next to nothing does, or its base is tilted.
    for share in [1.01, 1.5, 10.0, 1000.0] {
        for (off, lean) in [
            (0.0, [0.0; 2]),
            (1e-12, [0.0; 2]),
            (1e-3, [0.0; 2]),
            (0.0, [1e-12, 0.0]),
            (0.0, [0.01, 0.0]),
        ] {
            let c = usage(share, off, lean, &pole);
            assert!(c.usage.is_infinite(), "{share} {off} {lean:?}: {c:?}");
        }
    }
    // An uplift never buckles it.
    assert_eq!(usage(-10.0, 0.0, [0.0; 2], &pole).usage, 0.0);
    // The shaft's own weight counts: q H = 7.837 E I/H² alone buckles it
    // (Timoshenko & Gere, "Theory of Elastic Stability", §2.12), at half
    // the load beside it well before.
    let area = std::f64::consts::PI / 4.0 * (d * d - (d - 2.0 * t).powi(2));
    let q = 7.837 * 210e9 * i / h.powi(3);
    let heavy = |share: f64| {
        Pole::parse(&format!(
            "{text}density = \"{} kg/m3\"\n",
            share * q / (area * 9.80665)
        ))
        .unwrap()
    };
    assert_eq!(usage(0.0, 0.0, [0.0; 2], &heavy(0.98)).usage, 0.0);
    assert!(usage(0.0, 0.0, [0.0; 2], &heavy(1.02)).usage.is_infinite());
    assert_eq!(usage(0.5, 0.0, [0.0; 2], &heavy(0.4)).usage, 0.0);
    assert!(usage(0.5, 0.0, [0.0; 2], &heavy(0.6)).usage.is_infinite());
}
