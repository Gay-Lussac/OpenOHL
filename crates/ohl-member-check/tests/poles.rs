// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The pole codes moving out of the core (roadmap O4 stage 3, 2026-12-22):
//! the results of a wide set of invented poles — round and polygonal
//! shafts, walls, yields, both steel codes, every strength and moisture
//! class of the wood, tilted bases, P-Delta on and off, strength factors —
//! recorded from the core's own checks (every number's bits and what
//! governs, [`FIXTURE`]) before they go.

use std::fmt::Write as _;

use ohl_structures_fe::pole::{Pole, PoleCheck, PoleLoad};

/// What the core gave, one line per pole and load case.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/poles-core.txt");

/// One invented load case.
struct Case {
    name: &'static str,
    loads: Vec<PoleLoad>,
    wind: [f64; 2],
    strength: f64,
    self_weight: f64,
    lean: [f64; 2],
    p_delta: bool,
}

/// The load cases of a pole `h` m high, `f` N the size of its loads.
fn cases(h: f64, f: f64) -> Vec<Case> {
    let load = |point: [f64; 3], force: [f64; 3], moment: [f64; 3]| PoleLoad {
        point,
        force,
        moment,
    };
    let arms = || {
        vec![
            load([0.0, 0.0, h], [0.2 * f, 0.05 * f, -0.3 * f], [0.0; 3]),
            load([1.7, 0.0, 0.9 * h], [0.4 * f, 0.1 * f, -0.6 * f], [0.0; 3]),
            load(
                [-1.9, 0.0, 0.8 * h],
                [0.4 * f, -0.3 * f, -0.7 * f],
                [0.0, 0.05 * f, 0.02 * f],
            ),
        ]
    };
    vec![
        Case {
            name: "across",
            loads: vec![load([0.0, 0.0, h], [f, 0.0, -1.5 * f], [0.0; 3])],
            wind: [0.0; 2],
            strength: 1.0,
            self_weight: 1.0,
            lean: [0.0; 2],
            p_delta: true,
        },
        Case {
            name: "arms and wind",
            loads: arms(),
            wind: [-900.0, 300.0],
            strength: 0.9,
            self_weight: 1.2,
            lean: [0.0; 2],
            p_delta: true,
        },
        Case {
            name: "uplift",
            loads: vec![load(
                [0.0, 0.0, 0.95 * h],
                [0.0, 0.7 * f, 6.0 * f],
                [0.0; 3],
            )],
            wind: [700.0, 0.0],
            strength: 0.8,
            self_weight: 0.9,
            lean: [0.0; 2],
            p_delta: false,
        },
        Case {
            name: "tilted",
            loads: arms(),
            wind: [500.0, -200.0],
            strength: 1.0,
            self_weight: 1.35,
            lean: [0.012, -0.02],
            p_delta: true,
        },
        Case {
            name: "twist",
            loads: vec![load(
                [0.0, 1.0, 0.6 * h],
                [-0.1 * f, 0.0, -0.1 * f],
                [0.0, 0.0, 6.0 * f],
            )],
            wind: [0.0; 2],
            strength: 0.75,
            self_weight: 1.0,
            lean: [0.0; 2],
            p_delta: false,
        },
        Case {
            name: "heavy",
            loads: vec![load([0.1, 0.0, h], [0.01 * f, 0.0, -40.0 * f], [0.0; 3])],
            wind: [0.0; 2],
            strength: 1.0,
            self_weight: 1.0,
            lean: [0.0; 2],
            p_delta: true,
        },
    ]
}

fn parse(text: &str) -> Pole {
    Pole::parse(text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// The invented poles, each with the size of its loads, N.
fn poles() -> Vec<(Pole, f64)> {
    let mut out = Vec::new();
    // Steel: round and polygonal shafts, thin to thick walls (some beyond
    // what the codes allow), two yields, both codes; every other one with
    // a bend radius.
    let mut n = 0;
    for sides in [None, Some(6u32), Some(8), Some(12), Some(16), Some(18)] {
        for wall in ["4 mm", "7 mm", "14 mm"] {
            for fy in [235, 448] {
                for code in ["asce48-19", "sia263-2013"] {
                    let bend = if n % 4 < 2 {
                        ""
                    } else {
                        "bend_radius = \"30 mm\"\n"
                    };
                    n += 1;
                    let mut p = parse(&format!(
                        "format = \"ohl-pole\"\nversion = 1\nid = \"steel-{}-{}-{fy}-{code}\"\n\
                         material = \"steel\"\nlength = \"22 m\"\nembedment = \"2.5 m\"\n\
                         top_diameter = \"230 mm\"\nground_diameter = \"510 mm\"\n\
                         wall = \"{wall}\"\nyield = \"{fy} MPa\"\ncode = \"{code}\"\n{bend}\
                         elasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n",
                        sides.map_or("round".to_owned(), |s| s.to_string()),
                        wall.replace(' ', ""),
                    ));
                    p.sides = sides;
                    out.push((p, 9e3));
                }
            }
        }
    }
    // Wood: every class and moisture class, a slender and a stout pole.
    for class in ["C16", "C24", "c30", "D30"] {
        for moisture in ["", "1", "2", "3"] {
            for (size, top, ground) in [("slender", 170, 260), ("stout", 280, 420)] {
                let given = if moisture.is_empty() {
                    String::new()
                } else {
                    format!("moisture_class = {moisture}\n")
                };
                out.push((
                    parse(&format!(
                        "format = \"ohl-pole\"\nversion = 1\n\
                         id = \"wood-{class}-{}-{size}\"\nmaterial = \"wood\"\n\
                         length = \"13 m\"\nembedment = \"2 m\"\ntop_diameter = \"{top} mm\"\n\
                         ground_diameter = \"{ground} mm\"\nstrength_class = \"{class}\"\n{given}\
                         elasticity = \"8 GPa\"\ndensity = \"620 kg/m3\"\n",
                        if moisture.is_empty() {
                            "none"
                        } else {
                            moisture
                        },
                    )),
                    2.2e3,
                ));
            }
        }
    }
    // Neither an elasticity nor a density; a shaft with steps in its
    // taper; a capacity of its own (never a code's).
    out.push((
        parse(
            "id = \"steel-bare\"\nmaterial = \"steel\"\nlength = \"15 m\"\n\
             top_diameter = \"200 mm\"\nground_diameter = \"400 mm\"\nwall = \"6 mm\"\n\
             yield = \"355 MPa\"\n",
        ),
        6e3,
    ));
    let mut stepped = parse(
        "id = \"steel-stepped\"\nmaterial = \"steel\"\nlength = \"20 m\"\n\
         top_diameter = \"300 mm\"\nground_diameter = \"600 mm\"\nwall = \"8 mm\"\n\
         yield = \"355 MPa\"\ncode = \"sia263-2013\"\nelasticity = \"210 GPa\"\n\
         density = \"7850 kg/m3\"\n",
    );
    stepped.sides = Some(12);
    stepped.profile = vec![(0.0, 0.6), (8.0, 0.55), (12.0, 0.35), (20.0, 0.3)];
    out.push((stepped, 9e3));
    out.push((
        parse(
            "id = \"own-capacity\"\nmaterial = \"wood\"\nlength = \"12 m\"\n\
             top_diameter = \"200 mm\"\nground_diameter = \"300 mm\"\n\
             fibre_stress = \"50 MPa\"\nelasticity = \"10 GPa\"\ndensity = \"650 kg/m3\"\n",
        ),
        3e3,
    ));
    out
}

/// The check of `pole` in `case`.
fn check(pole: &Pole, case: &Case) -> Result<PoleCheck, String> {
    ohl_structures_fe::check_pole_leaning(
        pole,
        &case.loads,
        case.wind,
        case.strength,
        case.self_weight,
        case.lean,
        case.p_delta,
        &ohl_structures_fe::default_budget(),
    )
}

/// `pole|case|usage|height|moment|capacity|ground moment|wind moment|
/// amplification|governs`, the numbers as their bits.
fn lines() -> String {
    let mut out = String::new();
    for (pole, f) in poles() {
        for case in cases(pole.height(), f) {
            // The heaviest load on some of the poles only.
            if case.name == "heavy" && pole.wall.is_some_and(|w| w > 0.005) {
                continue;
            }
            let _ = write!(out, "{}|{}", pole.id, case.name);
            match check(&pole, &case) {
                Ok(c) => {
                    for x in [
                        c.usage,
                        c.height,
                        c.moment,
                        c.capacity,
                        c.ground_moment,
                        c.wind_moment,
                        c.amplification,
                    ] {
                        let _ = write!(out, "|{:016x}", x.to_bits());
                    }
                    let _ = writeln!(out, "|{}", c.governs);
                }
                Err(e) => {
                    let _ = writeln!(out, "|refused|{e}");
                }
            }
        }
    }
    out
}

/// Writes what the core gives into [`FIXTURE`] (or the file named by
/// `OHL_POLES_RECORD`). To be run on the commit adding this test, whose
/// core still holds the pole codes; never on a later one.
#[test]
#[ignore = "records the core's results before the pole codes leave it"]
fn record_the_cores_poles() {
    let to = std::env::var("OHL_POLES_RECORD").unwrap_or_else(|_| FIXTURE.to_owned());
    let text = lines();
    assert!(!text.contains("|refused|"), "{text}");
    std::fs::write(&to, &text).unwrap_or_else(|e| panic!("{to}: {e}"));
    eprintln!("{} lines written to {to}", text.lines().count());
}
