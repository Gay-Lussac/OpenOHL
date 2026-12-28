// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The pole codes as methods of the bundled plugins (moved out of the core
//! 2026-12-22, roadmap O4 stage 3): **the same numbers and words as the core
//! gave before the move** on a wide set of invented poles — round and
//! polygonal shafts, walls, yields, both steel codes, every strength and
//! moisture class of the wood, tilted bases, P-Delta on and off, strength
//! factors ([`FIXTURE`]) —, the checks by hand that were the core's, and
//! the structure's parameter file reaching a pole's shaft. The plugins are
//! built for wasm32-wasip2 by the full check; without them these tests skip
//! (fail with `OHL_REQUIRE_PLUGIN_TESTS`).

use std::path::Path;

use ohl_structures_fe::pole::{
    Pole, PoleCheck, PoleLoad, PoleLoading, ShaftAnswer, ShaftCode, ShaftInput, check_pole_cases,
};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// What the core gave, one line per pole and load case: `pole|case|usage|
/// height|moment|capacity|ground moment|wind moment|amplification|governs`,
/// the numbers as their bits. Recorded by the ignored test
/// `record_the_cores_poles` of the commit before the move ([`RECORDED_AT`]),
/// whose core still held the codes; never recorded again from the plugins.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/poles-core.txt");

/// The commit whose core [`FIXTURE`] is recorded from.
const RECORDED_AT: &str = "9a8112f9f";

/// Whether the bundled plugins are built (else skip, or fail when the
/// plugin tests are required).
fn built() -> bool {
    let missing: Vec<&str> = ["sia263", "asce10"]
        .into_iter()
        .filter(|p| {
            !Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!(
                    "../../plugins/codes/{p}/target/wasm32-wasip2/release/{p}.wasm"
                ))
                .is_file()
        })
        .collect();
    if missing.is_empty() {
        return true;
    }
    assert!(
        std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugins/codes/{missing:?} not built"
    );
    eprintln!("skipping: plugins/codes/{missing:?} not built");
    false
}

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

impl Case {
    fn loading(&self) -> PoleLoading<'_> {
        PoleLoading {
            name: self.name,
            loads: &self.loads,
            wind: self.wind,
            strength: self.strength,
            self_weight: self.self_weight,
            lean: self.lean,
        }
    }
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
    Pole::parse(text)
        .unwrap_or_else(|e| panic!("{e}\n{text}"))
        .with_wind_values(ohl_member_check::load_values::wind())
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

/// The checks of `pole` in `cases` by the plugin of its code (every load
/// case in one call), with the parameter files beside a structure in `dir`.
fn check(pole: &Pole, cases: &[Case], dir: Option<&Path>) -> Vec<Result<PoleCheck, String>> {
    let code = ohl_member_check::pole::find(pole, dir);
    let budget = ohl_structures_fe::default_budget();
    // P-Delta on and off: a call each.
    let mut out: Vec<Option<Result<PoleCheck, String>>> = cases.iter().map(|_| None).collect();
    for p_delta in [true, false] {
        let at: Vec<usize> = (0..cases.len())
            .filter(|k| cases[*k].p_delta == p_delta)
            .collect();
        let loadings: Vec<PoleLoading> = at.iter().map(|k| cases[*k].loading()).collect();
        let checked = check_pole_cases(pole, &loadings, p_delta, &code, &budget);
        for (k, c) in at.into_iter().zip(checked) {
            out[k] = Some(c);
        }
    }
    out.into_iter().map(Option::unwrap).collect()
}

/// Whether the plugin's trigonometry gives the bits of the machine the
/// fixture was recorded on for a shaft of `sides`: the round shafts and the
/// wood need none; tan(π/n) and cos(π/n) of a polygon come from another
/// mathematical library inside a WebAssembly plugin than in the core built
/// for the machine, and differ in the last bit for some n (6, 8 and 16 of
/// those here).
fn same_trigonometry(sides: Option<u32>) -> bool {
    sides.is_none_or(|n| [3, 4, 7, 9, 10, 12, 18].contains(&n))
}

/// A code given the moments of its load cases times the P-Delta factors
/// recorded: the ground line's, which the core put on every height until
/// 2026-12-24 (since then each height has its own second-order moment).
struct Times<'a>(&'a dyn ShaftCode, Vec<f64>);

impl ShaftCode for Times<'_> {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        let mut input = input.clone();
        assert_eq!(input.cases.len(), self.1.len());
        for (c, times) in input.cases.iter_mut().zip(&self.1) {
            c.forces.iter_mut().for_each(|f| f.moment *= times);
        }
        self.0.check_shaft(&input)
    }
}

/// What governs, without the moment in kN m and what is said of P-Delta.
fn without_p_delta(governs: &str) -> String {
    const LEFT_OUT: &str = "P-Delta not computed (P-Delta turned off): the moments are first \
                            order, low by the amplification";
    let words = governs
        .replace(&format!(" [not on the safe side: {LEFT_OUT}]"), "")
        .replace(&format!("{LEFT_OUT}, "), "");
    let Some((before, after)) = words.split_once("; moment ") else {
        return words;
    };
    let after = after.find(" [").map_or("", |k| &after[k..]);
    format!("{before}{after}")
}

/// The recorded P-Delta factor of a line's parts.
fn times_of(parts: &[&str]) -> f64 {
    f64::from_bits(u64::from_str_radix(parts[8], 16).unwrap())
}

/// The plugins give what the core gave before the move: every number bit
/// for bit and the words of what governs — but for the usage and the
/// capacity of the polygons whose tan(π/n) differs in its last bit in a
/// plugin ([`same_trigonometry`]): those to 1e-13 of their value, the words
/// the same. A wood pole in net uplift has a higher usage: its tension is
/// counted since 2026-12-22. With P-Delta the codes are asked with the
/// recorded factor ([`Times`]); a pole that buckled still does, and one without an
/// elasticity says so.
#[test]
fn the_poles_give_the_cores_numbers() {
    if !built() {
        return;
    }
    let recorded = std::fs::read_to_string(FIXTURE).unwrap_or_else(|e| {
        panic!(
            "{FIXTURE}: {e}: record it once from the core of commit {RECORDED_AT} (its ignored \
             test record_the_cores_poles, OHL_POLES_RECORD naming this file)"
        )
    });
    let mut recorded = recorded.lines();
    let (mut exact, mut near, mut raised, mut wrong) = (0, 0, 0, Vec::new());
    for (pole, f) in poles() {
        let cases: Vec<Case> = cases(pole.height(), f)
            .into_iter()
            // The heaviest load on some of the poles only (as recorded).
            .filter(|c| c.name != "heavy" || pole.wall.is_none_or(|w| w <= 0.005))
            .collect();
        let lines: Vec<Vec<&str>> = cases
            .iter()
            .map(|case| {
                let at = format!("{}|{}", pole.id, case.name);
                let line = recorded
                    .next()
                    .unwrap_or_else(|| panic!("{at}: not recorded"));
                let parts: Vec<&str> = line.splitn(10, '|').collect();
                assert_eq!(parts.len(), 10, "{line}");
                assert_eq!(format!("{}|{}", parts[0], parts[1]), at);
                parts
            })
            .collect();
        // (Without an elasticity too: the check says itself why there is none.)
        let (as_asked, others): (Vec<usize>, Vec<usize>) = (0..cases.len()).partition(|k| {
            pole.elasticity.is_none() && cases[*k].p_delta || times_of(&lines[*k]).is_infinite()
        });
        let code = ohl_member_check::pole::find(&pole, None);
        let ask = |at: &[usize], p_delta: bool, code: &dyn ShaftCode| {
            let loadings: Vec<PoleLoading> = at.iter().map(|k| cases[*k].loading()).collect();
            let budget = ohl_structures_fe::default_budget();
            let checked = check_pole_cases(&pole, &loadings, p_delta, code, &budget);
            at.iter().copied().zip(checked).collect::<Vec<_>>()
        };
        let times = others.iter().map(|k| times_of(&lines[*k])).collect();
        let mut checked = ask(&others, false, &Times(&code, times));
        checked.extend(ask(&as_asked, true, &code));
        for (k, c) in checked {
            let (case, parts) = (&cases[k], &lines[k]);
            let at = format!("{}|{}", pole.id, case.name);
            let times = times_of(parts);
            let c = match c {
                Ok(c) => c,
                Err(e) => {
                    wrong.push(format!("{at}: refused: {e}"));
                    continue;
                }
            };
            // SIA 265's tension in net uplift, left out by the core (and by
            // the plugin as moved): counted since 2026-12-22, by (21).
            if pole.strength_class.is_some() && case.name == "uplift" {
                let before = f64::from_bits(u64::from_str_radix(parts[2], 16).unwrap());
                if c.governs.contains("(21)") {
                    assert!(c.usage > before, "{at}: {} {before}", c.usage);
                    raised += 1;
                    continue;
                }
            }
            let same = if !case.p_delta {
                c.governs == parts[9]
            } else if pole.code_method().is_none() && times.is_finite() {
                true // (Its words are the moment's.)
            } else {
                without_p_delta(&c.governs) == without_p_delta(parts[9])
            };
            if !same {
                wrong.push(format!(
                    "{at}: governs \"{}\", recorded \"{}\"",
                    c.governs, parts[9]
                ));
            }
            let own = pole.code_method().is_none();
            let numbers = [
                ("usage", if own { c.usage * times } else { c.usage }),
                ("height", c.height),
                ("moment", c.moment * times),
                ("capacity", c.capacity),
                ("ground moment", c.ground_moment),
                ("wind moment", c.wind_moment),
            ];
            for ((what, x), bits) in numbers.into_iter().zip(&parts[2..8]) {
                let r = f64::from_bits(u64::from_str_radix(bits, 16).unwrap());
                let of_the_plugin = matches!(what, "usage" | "capacity");
                if x.to_bits() == r.to_bits() {
                    exact += 1;
                } else if of_the_plugin
                    && (own || !same_trigonometry(pole.sides))
                    && (x - r).abs() <= 1e-13 * r.abs()
                {
                    near += 1;
                } else {
                    wrong.push(format!("{at}: {what} {x:?}, recorded {r:?}"));
                }
            }
        }
    }
    assert_eq!(recorded.next(), None, "more recorded than checked");
    eprintln!(
        "{exact} numbers bit for bit, {near} of polygons to 1e-13; {raised} wood poles in net \
         uplift above the core's usage"
    );
    assert!(raised > 0);
    assert!(
        wrong.is_empty(),
        "{} difference(s):\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// 5 or 10 kN across and 20 kN down at the top, 10 m above the ground.
fn top(across: f64) -> Case {
    Case {
        name: "top",
        loads: vec![PoleLoad {
            point: [0.0, 0.0, 10.0],
            force: [across, 0.0, -20e3],
            moment: [0.0; 3],
        }],
        wind: [0.0; 2],
        strength: 1.0,
        self_weight: 1.0,
        lean: [0.0; 2],
        p_delta: false,
    }
}

fn one(pole: &Pole, case: Case, dir: Option<&Path>) -> Result<PoleCheck, String> {
    check(pole, &[case], dir).pop().unwrap()
}

fn steel(wall: &str, extra: &str) -> Pole {
    parse(&format!(
        "format = \"ohl-pole\"\nversion = 1\nid = \"s\"\nmaterial = \"steel\"\n\
         length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"400 mm\"\n\
         ground_diameter = \"400 mm\"\nwall = \"{wall}\"\n{extra}"
    ))
}

fn wood(class: &str) -> Pole {
    parse(&format!(
        "format = \"ohl-pole\"\nversion = 1\nid = \"w\"\nmaterial = \"wood\"\n\
         length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"300 mm\"\n\
         ground_diameter = \"300 mm\"\n{class}"
    ))
}

/// A hollow steel pole with its yield stress and no capacity given is
/// checked by ASCE/SEI 48-19 (decided 2026-11-03): a round shaft 400 mm ×
/// 8 mm (D/t 50: F_a = F_b = F_y, Eqs. 5.2-13, 5.2-15), 10 m above
/// ground, 10 kN across and 20 kN down at its top: at the ground line P =
/// 20 kN, M = 100 kN m, V = 10 kN; the compression side's combined stress
/// √((P/A + Mc/I)² + 3 (2V/A)²) over F_y governs (5.2-21).
#[test]
fn a_steel_shaft_by_asce48() {
    if !built() {
        return;
    }
    let c = one(&steel("8 mm", "yield = \"345 MPa\"\n"), top(10e3), None).unwrap();
    let (d, t) = (0.4f64, 0.008f64);
    let a = std::f64::consts::PI / 4.0 * (d * d - (d - 2.0 * t).powi(2));
    let i = std::f64::consts::PI / 64.0 * (d.powi(4) - (d - 2.0 * t).powi(4));
    let sigma = 20e3 / a + 100e3 * 0.2 / i;
    let tau = 2.0 * 10e3 / a;
    let expected = (sigma * sigma + 3.0 * tau * tau).sqrt() / 345e6;
    assert!((c.usage - expected).abs() < 1e-9, "{expected} {c:?}");
    assert!(c.height.abs() < 1e-9);
    assert!(
        c.governs
            .starts_with("ASCE/SEI 48-19 at 0.0 m: compression side"),
        "{}",
        c.governs
    );
}

/// A solid wood pole with its strength class by SIA 265 (decided
/// 2026-11-03): η_w 0.6 when no moisture class is given, said; its words;
/// a class the code does not know refused with those it knows, never a
/// pass.
#[test]
fn a_wood_pole_by_sia265() {
    if !built() {
        return;
    }
    let of = |class: &str| one(&wood(class), top(5e3), None);
    let c = of("strength_class = \"C24\"\n").unwrap();
    assert!(
        c.governs
            .starts_with("SIA 265:2012 at 0.0 m, C24 η_w 0.6 (moisture class 3 assumed): "),
        "{}",
        c.governs
    );
    let third = of("strength_class = \"C24\"\nmoisture_class = 3\n").unwrap();
    assert_eq!(c.usage.to_bits(), third.usage.to_bits());
    let e = of("strength_class = \"C99\"\n").unwrap_err();
    assert!(
        e.contains("strength_class \"C99\"")
            && e.contains("C24")
            && e.contains(ohl_member_check::NOT_CHECKED),
        "{e}"
    );
    let e = of("strength_class = \"C24\"\nmoisture_class = 4\n").unwrap_err();
    assert!(e.contains("moisture_class 4"), "{e}");
    let classes = ohl_member_check::pole::wood_classes().unwrap();
    let names: Vec<&str> = classes.strength.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["C16", "C24", "C30", "D30"]);
    assert_eq!(classes.moisture, [1, 2, 3]);
    // Each with its 5 % modulus, offered in Pole design.
    assert!(
        classes
            .strength
            .iter()
            .all(|c| c.elasticity.is_some_and(|e| (5e9..9e9).contains(&e))),
        "{classes:?}"
    );
}

/// A steel shaft by SIA 263 where its code says so, its buckling as a
/// member not checked, named (2026-11-08); and the structure's parameter
/// file for the plugin (`Plugins/sia263.toml`) is the pole's too: a γ_M1 of
/// 1.1 instead of 1.05 raises the usage in their ratio, said. A file that
/// does not read: not checked, never without it.
#[test]
fn the_parameter_file_reaches_a_poles_shaft() {
    if !built() {
        return;
    }
    let pole = steel("10 mm", "yield = \"355 MPa\"\ncode = \"sia263-2013\"\n");
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-pole-parameters-{}", std::process::id())),
    );
    let plugins = dir.join(ohl_member_check::BESIDE);
    std::fs::create_dir_all(&plugins).unwrap();
    let plain = one(&pole, top(10e3), Some(&dir)).unwrap();
    assert!(
        plain.governs.starts_with("SIA 263:2013 at 0.0 m: ")
            && plain
                .governs
                .contains("the pole's buckling as a member not checked (SIA 263 4.5.1)"),
        "{}",
        plain.governs
    );
    let file = plugins.join("sia263.toml");
    std::fs::write(&file, "[resistance]\ngamma_m1 = 1.1\n").unwrap();
    let c = one(&pole, top(10e3), Some(&dir)).unwrap();
    assert!(
        (c.usage / plain.usage - 1.1 / 1.05).abs() < 1e-12,
        "{c:?} {plain:?}"
    );
    assert!(
        c.governs.starts_with("SIA 263:2013 at 0.0 m, γ_M1 1.1"),
        "{}",
        c.governs
    );
    std::fs::write(&file, "[resistance\n").unwrap();
    let e = one(&pole, top(10e3), Some(&dir)).unwrap_err();
    assert!(e.contains(ohl_member_check::NOT_CHECKED), "{e}");
    std::fs::remove_dir_all(&dir).ok();
}
