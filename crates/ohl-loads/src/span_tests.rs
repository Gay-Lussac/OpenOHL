// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Ice and wind on single spans, relative to the structure the loads are
//! for (`[[case.spans]]`, file version 8; decided 2026-11-29). Every line
//! and value here is INVENTED.

use std::path::Path;

use super::*;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

const CABLE: &str = "acsr-drake-26-7";
const H0: f64 = 20_000.0;

/// A structure: id, plan position, orientation, suspension (a 3 m string
/// of 800 N from 30 m), and its wires (set, right-of-centre offset m).
struct St {
    id: &'static str,
    at: [f64; 2],
    orientation: f64,
    suspension: bool,
    wires: Vec<(u32, f64)>,
}

/// The line of `structures` and its sections (id, set, structures in
/// order), strung at 20 kN at 15 °C. INVENTED.
fn line_of(structures: &[St], sections: &[(&str, u32, &[&str])]) -> Line {
    let st: Vec<String> = structures
        .iter()
        .map(|s| {
            let (right, _) = axes(s.orientation);
            let place = |off: f64| [s.at[0] + right[0] * off, s.at[1] + right[1] * off];
            let wires: Vec<String> = s
                .wires
                .iter()
                .map(|(set, off)| {
                    let [x, y] = place(*off);
                    format!(r#"{{"label": "W{set}", "position": [{x}, {y}, 27], "set": {set}}}"#)
                })
                .collect();
            let (points, strings): (Vec<String>, Vec<String>) = if s.suspension {
                s.wires
                    .iter()
                    .map(|(set, off)| {
                        let [x, y] = place(*off);
                        (
                            format!(r#"{{"label": "A{set}", "position": [{x}, {y}, 30]}}"#),
                            format!(
                                r#"{{"label": "S{set}", "top": "A{set}", "wire": "W{set}",
                                     "length": 3.0, "weight": 800.0, "stiffness": 5e7}}"#
                            ),
                        )
                    })
                    .unzip()
            } else {
                (Vec::new(), Vec::new())
            };
            format!(
                r#"{{"id": "{}", "position": [{}, {}, 0], "orientation_deg": {},
                     "points": [{}], "strings": [{}], "wires": [{}]}}"#,
                s.id,
                s.at[0],
                s.at[1],
                s.orientation,
                points.join(", "),
                strings.join(", "),
                wires.join(", ")
            )
        })
        .collect();
    let sec: Vec<String> = sections
        .iter()
        .map(|(id, set, on)| {
            let points: Vec<String> = on
                .iter()
                .map(|s| format!(r#"{{"structure": "{s}", "set": {set}}}"#))
                .collect();
            format!(
                r#"{{"id": "{id}", "cable": "{CABLE}", "bundle": 1, "points": [{}],
                     "stringing": {{"kind": "tension", "horizontal_tension": {H0},
                                    "temperature": 15.0}}}}"#,
                points.join(", ")
            )
        })
        .collect();
    Line::from_json(&format!(
        r#"{{"format": "ohl-line", "version": 6, "name": "invented", "crs": "local",
             "structures": [{}], "sections": [{}]}}"#,
        st.join(", "),
        sec.join(", ")
    ))
    .unwrap()
}

/// Straight along x (orientation −90: right of the line is −y).
fn straight(id: &'static str, x: f64, suspension: bool, wires: Vec<(u32, f64)>) -> St {
    St {
        id,
        at: [x, 0.0],
        orientation: -90.0,
        suspension,
        wires,
    }
}

/// T1 dead end, T2 strain, T3 dead end: two single 300 m spans, a wire
/// left (set 1, 3 m left) and right (set 2, 3 m right) of the centre,
/// each its own section each side.
fn strain_line() -> Line {
    let w = || vec![(1, -3.0), (2, 3.0)];
    line_of(
        &[
            straight("T1", 0.0, false, w()),
            straight("T2", 300.0, false, w()),
            straight("T3", 600.0, false, w()),
        ],
        &[
            ("S1L", 1, &["T1", "T2"]),
            ("S1R", 2, &["T1", "T2"]),
            ("S2L", 1, &["T2", "T3"]),
            ("S2R", 2, &["T2", "T3"]),
        ],
    )
}

/// T1 dead end, T2 suspension, T3 dead end: one wire, one section, two
/// 300 m spans.
fn suspension_line() -> Line {
    line_of(
        &[
            straight("T1", 0.0, false, vec![(1, 0.0)]),
            straight("T2", 300.0, true, vec![(1, 0.0)]),
            straight("T3", 600.0, false, vec![(1, 0.0)]),
        ],
        &[("S1", 1, &["T1", "T2", "T3"])],
    )
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"ice\"\ntemperature = \"15 °C\"\nice_thickness = \"10 mm\"\n\
         [[case]]\nname = \"bare\"\ntemperature = \"15 °C\"\n\
         [[case]]\nname = \"wind\"\ntemperature = \"15 °C\"\nwind_pressure = \"500 Pa\"\n",
    )
    .unwrap()
    .cases
}

fn cases(text: &str) -> Vec<LoadCase> {
    LoadCases::parse(&format!("format = \"ohl-load-cases\"\nversion = 8\n{text}"))
        .unwrap()
        .cases
}

fn run(line: &Line, cases: &[LoadCase]) -> Vec<CaseLoads> {
    structure_loads(line, &library(), &weather(), cases, &default_budget()).unwrap()
}

/// The load at `structure`'s point `point` in case `case` (by name).
fn at<'a>(r: &'a [CaseLoads], case: &str, structure: &str, point: &str) -> &'a AttachmentLoad {
    r.iter()
        .find(|c| c.case.name == case)
        .unwrap_or_else(|| panic!("no case {case}"))
        .loads
        .iter()
        .find(|l| l.structure == structure && l.point == point)
        .unwrap_or_else(|| panic!("no load {structure} {point} in {case}"))
}

/// The hand calculation: the horizontal tension of a level span `span`
/// strung at `h0` with own weight `w0`, loaded to `w` at the same
/// temperature (elastic, the parabola's change of state):
/// \\( H^2 (H - H_0 + \frac{EA w_0^2 L^2}{24 H_0^2}) = \frac{EA w^2 L^2}{24} \\),
/// solved by Newton.
fn hand_tension(ea: f64, w0: f64, w: f64, span: f64, h0: f64) -> f64 {
    let a = h0 - ea * w0 * w0 * span * span / (24.0 * h0 * h0);
    let b = ea * w * w * span * span / 24.0;
    let mut h = h0 * w / w0;
    for _ in 0..60 {
        let f = h * h * (h - a) - b;
        let df = 3.0 * h * h - 2.0 * a * h;
        h -= f / df;
    }
    h
}

/// The drake's own weight and ice weight per metre with 10 mm of glaze
/// ice (913 kg/m³): \\( \rho g \pi t (t + d) \\).
fn drake() -> (f64, f64, f64) {
    let lib = library();
    let c = lib.get(CABLE).unwrap();
    let d = c.diameter.si();
    let t = 0.010;
    let ice = 913.0 * 9.80665 * std::f64::consts::PI * t * (t + d);
    (c.axial_stiffness().si(), c.weight().si(), ice)
}

/// Ice behind T2 only, at a strain structure between two single-span
/// sections: each wire pulls back with the iced span's tension less the
/// bare one's. Hand calculation (drake, 300 m, 20 kN at 15 °C, 10 mm of
/// glaze ice at 15 °C): the iced span's tension from the parabola's change
/// of state, about 31 kN, the bare span's stays 20 kN, so about 11 kN
/// backwards (longitudinal negative). The FE solve within 2 % (the
/// parabola is the approximation). Mirrored: the same ahead.
#[test]
fn ice_behind_a_strain_structure_pulls_it_back() {
    let line = strain_line();
    let c = cases(
        "[[case]]\nname = \"along\"\nweather = \"ice\"\n\
         [[case.spans]]\nside = \"back\"\nice = 1.0\n\
         [[case.spans]]\nside = \"ahead\"\nice = 0.0\n",
    );
    let r = run(&line, &c);
    let names: Vec<&str> = r.iter().map(|c| c.case.name.as_str()).collect();
    assert_eq!(
        names,
        ["along (as written)", "along (back and ahead swapped)"]
    );
    let (ea, w0, ice) = drake();
    let hand = hand_tension(ea, w0, w0 + ice, 300.0, H0) - H0;
    assert!(hand > 9_000.0 && hand < 14_000.0, "{hand}");
    for p in ["W1", "W2"] {
        let l = at(&r, "along (as written)", "T2", p).local[1];
        assert!((l + hand).abs() < 0.02 * hand, "{p}: {l} against −{hand}");
        let m = at(&r, "along (back and ahead swapped)", "T2", p).local[1];
        assert!((m - hand).abs() < 0.02 * hand, "{p}: {m} against {hand}");
    }
    // The dead ends take their own side's span as the rules say about
    // themselves: T1's only span is ahead of it — bare in the case as
    // written (20 kN), iced when swapped.
    let t1 = at(&r, "along (as written)", "T1", "W1").local[1];
    assert!((t1 - H0).abs() < 0.01 * H0, "{t1}");
    // The notes say what was assumed.
    assert!(
        r[0].notes
            .iter()
            .any(|n| n.contains("relative to each structure"))
    );
}

/// One wire iced behind, every other span with 0.4 of the ice: the
/// left wire pulls back by the difference of a full and a 0.4 iced span,
/// the right one is balanced (both its spans 0.4): torsion of the
/// difference times the 6 m between the wires. Hand calculation: the
/// left wire's unbalance from the change of state for the full and the
/// 0.4 ice load (within 2 %), the right one's below 1 N.
#[test]
fn one_wire_iced_twists_the_structure() {
    let line = strain_line();
    let c = cases(
        "[[case]]\nname = \"torsion\"\nweather = \"ice\"\nmirror = false\n\
         [[case.spans]]\nside = \"back\"\nwire_side = \"left\"\nice = 1.0\n\
         [[case.spans]]\nice = 0.4\n",
    );
    let r = run(&line, &c);
    assert_eq!(r.len(), 1, "mirror = false: as written only");
    let (ea, w0, ice) = drake();
    let full = hand_tension(ea, w0, w0 + ice, 300.0, H0);
    let part = hand_tension(ea, w0, w0 + 0.4 * ice, 300.0, H0);
    let left = at(&r, "torsion", "T2", "W1").local[1];
    let right = at(&r, "torsion", "T2", "W2").local[1];
    assert!(
        (left + (full - part)).abs() < 0.02 * (full - part),
        "{left} {full} {part}"
    );
    assert!(right.abs() < 1.0, "{right}");
    assert!(
        r[0].notes.iter().any(|n| n.contains("mirror = false")),
        "{:?}",
        r[0].notes
    );
}

/// The wind behind a straight strain structure only: its transverse load
/// is half the uniform case's (the wind span is half), the hand
/// calculation \\( p \, d \, L / 2 \\) = 500 Pa × the drake's diameter ×
/// 150 m per wire; the uniform case \\( p \, d \, L \\).
#[test]
fn wind_on_one_side_halves_the_wind_span() {
    let line = strain_line();
    let c = cases(
        "[[case]]\nname = \"wind all\"\nweather = \"wind\"\n\
         [[case]]\nname = \"wind back\"\nweather = \"wind\"\nmirror = false\n\
         [[case.spans]]\nside = \"ahead\"\nwind = 0.0\n",
    );
    let r = run(&line, &c);
    let d = library().get(CABLE).unwrap().diameter.si();
    let all = at(&r, "wind all", "T2", "W1").local[0].abs();
    let back = at(&r, "wind back", "T2", "W1").local[0].abs();
    assert!((all - 500.0 * d * 300.0).abs() < 0.01 * all, "{all}");
    assert!((back - 500.0 * d * 150.0).abs() < 0.01 * back, "{back}");
}

/// Ice behind a suspension structure: the string swings back until it
/// holds the difference of the spans' pulls — longitudinal backwards,
/// less than at a strain structure (the hand value of
/// [`ice_behind_a_strain_structure_pulls_it_back`]: the swing relieves
/// it), equal to the difference of the pulls the load reports.
#[test]
fn ice_behind_a_suspension_structure_swings_its_string() {
    let line = suspension_line();
    let c = cases(
        "[[case]]\nname = \"ice back\"\nweather = \"ice\"\nmirror = false\n\
         [[case.spans]]\nside = \"back\"\nice = 1.0\n\
         [[case.spans]]\nice = 0.0\n",
    );
    let r = run(&line, &c);
    let l = at(&r, "ice back", "T2", "A1");
    let (ea, w0, ice) = drake();
    let hand = hand_tension(ea, w0, w0 + ice, 300.0, H0) - H0;
    assert!(l.local[1] < -100.0, "{:?}", l.local);
    assert!(-l.local[1] < hand, "{} {hand}", l.local[1]);
    let pulls = l.pull_back[1] + l.pull_ahead[1];
    assert!(
        (pulls - l.local[1]).abs() < 0.05 * l.local[1].abs(),
        "{pulls} {:?}",
        l.local
    );
    // One section through every structure: three line solves.
    assert_eq!(spans::line_solves(&line), (3, 3));
}

/// At a line angle of 20° (T2 a strain structure along the bisector),
/// ice behind only: transverse \\( (H_b + H_a) \sin 10° \\) and
/// longitudinal \\( -(H_b - H_a) \cos 10° \\), with \\( H_b \\) the iced
/// span's tension and \\( H_a \\) the bare one's, both read from the
/// uniform cases (each section on its own: superposition is exact at a
/// strain structure).
#[test]
fn ice_behind_an_angle_structure() {
    let a = 20f64.to_radians();
    let t3 = [300.0 + 300.0 * a.cos(), 300.0 * a.sin()];
    let line = line_of(
        &[
            straight("T1", 0.0, false, vec![(1, 0.0)]),
            St {
                id: "T2",
                at: [300.0, 0.0],
                orientation: -80.0,
                suspension: false,
                wires: vec![(1, 0.0)],
            },
            St {
                id: "T3",
                at: t3,
                orientation: -70.0,
                suspension: false,
                wires: vec![(1, 0.0)],
            },
        ],
        &[("S1", 1, &["T1", "T2"]), ("S2", 1, &["T2", "T3"])],
    );
    let c = cases(
        "[[case]]\nname = \"ice\"\nweather = \"ice\"\n\
         [[case]]\nname = \"bare\"\nweather = \"bare\"\n\
         [[case]]\nname = \"ice back\"\nweather = \"ice\"\nmirror = false\n\
         [[case.spans]]\nside = \"ahead\"\nice = 0.0\n",
    );
    let r = run(&line, &c);
    let hb = -at(&r, "ice", "T2", "W1").pull_back[1] / (10f64.to_radians().cos());
    let ha = at(&r, "bare", "T2", "W1").pull_ahead[1] / (10f64.to_radians().cos());
    let l = at(&r, "ice back", "T2", "W1");
    let (s, c10) = (10f64.to_radians().sin(), 10f64.to_radians().cos());
    let along = -(hb - ha) * c10;
    let across = (hb + ha) * s;
    assert!(
        (l.local[1] - along).abs() < 0.005 * along.abs(),
        "{:?} {along}",
        l.local
    );
    assert!(
        (l.local[0].abs() - across).abs() < 0.005 * across,
        "{:?} {across}",
        l.local
    );
}

/// An added weight of once the wire's own weight (a code's fictitious
/// overload) behind a strain structure equals ice of that load per metre
/// behind it.
#[test]
fn added_weight_is_a_load_per_metre() {
    let line = strain_line();
    let (_, w0, _) = drake();
    let mut weather = weather();
    weather.push(
        ohl_weather::WeatherCases::parse(&format!(
            "[[case]]\nname = \"own weight as ice\"\ntemperature = \"15 °C\"\n\
             ice_load = \"{w0} N/m\"\n"
        ))
        .unwrap()
        .cases
        .remove(0),
    );
    let c = cases(
        "[[case]]\nname = \"overload\"\nweather = \"bare\"\nmirror = false\n\
         [[case.spans]]\nside = \"back\"\nweight = 1.0\n\
         [[case]]\nname = \"as ice\"\nweather = \"own weight as ice\"\nmirror = false\n\
         [[case.spans]]\nside = \"ahead\"\nice = 0.0\n",
    );
    let r = structure_loads(&line, &library(), &weather, &c, &default_budget()).unwrap();
    let a = at(&r, "overload", "T2", "W1").local[1];
    let b = at(&r, "as ice", "T2", "W1").local[1];
    assert!(a < -1000.0, "{a}");
    assert!((a - b).abs() < 1e-3 * b.abs(), "{a} {b}");
}

/// Rules that change nothing (factors 1) give the loads of the case
/// without rules bit for bit: every structure solved in its group, each
/// keeping its own loads, adds up to the one solve.
#[test]
fn rules_of_factor_one_change_nothing() {
    for line in [strain_line(), suspension_line()] {
        let c = cases(
            "[[case]]\nname = \"plain\"\nweather = \"ice\"\n\
             [[case]]\nname = \"ones\"\nweather = \"ice\"\nmirror = false\n\
             [[case.spans]]\nside = \"back\"\nice = 1.0\nwind = 1.0\n",
        );
        let r = run(&line, &c);
        assert_eq!(r[0].loads, r[1].loads);
    }
}

/// Old files read and write as before: a version-7 file stays at 7,
/// a case with rules is written at 8 and read back the same; bad values
/// are refused.
#[test]
fn version_8_only_with_rules() {
    let old = "format = \"ohl-load-cases\"\nversion = 7\n[[case]]\nname = \"a\"\n\
               weather = \"ice\"\nwind_direction = 180\n";
    let set = LoadCases::parse(old).unwrap();
    assert_eq!(set.written_version(), 7);
    assert!(set.cases[0].spans.is_empty() && set.cases[0].mirror);
    let text = "format = \"ohl-load-cases\"\nversion = 8\n[[case]]\nname = \"b\"\n\
                weather = \"ice\"\nmirror = false\n[[case.spans]]\nside = \"back\"\n\
                spans = 3\nwires = \"phases\"\nwire_side = \"left\"\nsets = [1, 2]\n\
                circuit = \"A\"\nice = 0.3\nwind = 0.5\nweight = 1.0\n";
    let set = LoadCases::parse(text).unwrap();
    assert_eq!(set.written_version(), 8);
    let again = LoadCases::parse(&set.to_toml()).unwrap();
    assert_eq!(again.cases, set.cases);
    assert!(set.to_toml().contains("version = 8"));
    for bad in [
        "spans = 0\n",
        "ice = 11.0\n",
        "wind = -1.0\n",
        "side = \"up\"\n",
        "colour = 1\n",
    ] {
        let t = format!(
            "format = \"ohl-load-cases\"\nversion = 8\n[[case]]\nname = \"c\"\n\
             weather = \"ice\"\n[[case.spans]]\n{bad}"
        );
        assert!(LoadCases::parse(&t).is_err(), "{bad}");
    }
    // A version-7 program refuses a version-8 file (it is "newer").
    assert!(
        ohl_core::files::check_header(
            Some(LOAD_CASE_FILE_FORMAT),
            Some(8),
            LOAD_CASE_FILE_FORMAT,
            7,
            "load case"
        )
        .is_err()
    );
}

/// The ways of a mirrored case, and the structures' groups at level 2
/// (apart where their sections are) and at level 3 and 4 (one each).
#[test]
fn ways_and_groups() {
    let c = cases(
        "[[case]]\nname = \"x\"\nweather = \"ice\"\n\
         [[case.spans]]\nside = \"back\"\nwire_side = \"right\"\nice = 1.0\n\
         [[case.spans]]\nice = 0.5\n",
    );
    let ways = spans::expand_mirrors(c.clone());
    assert_eq!(ways.len(), 4);
    assert_eq!(ways[3].spans[0].side, SpanSide::Ahead);
    assert_eq!(ways[3].spans[0].wire_side, Some(WireSide::Left));
    assert!(ways.iter().all(|w| w.set_name() == "x"));
    // The strain line: the back and ahead sections end on T2's one wire
    // point, so they are solved together (shared assembly) — every
    // structure reaches all four: three solves.
    assert_eq!(spans::line_solves(&strain_line()), (3, 3));
    // Two sections apart at T3 (back on set 1, ahead on set 2): T1 and T4
    // share a solve, T2 and T5 another, T3 its own — 3 solves for 5
    // structures at level 2, 5 at level 3 and 4.
    let line = line_of(
        &[
            straight("T1", 0.0, false, vec![(1, 0.0)]),
            straight("T2", 300.0, true, vec![(1, 0.0)]),
            straight("T3", 600.0, false, vec![(1, 0.0), (2, 0.0)]),
            straight("T4", 900.0, true, vec![(2, 0.0)]),
            straight("T5", 1200.0, false, vec![(2, 0.0)]),
        ],
        &[
            ("S1", 1, &["T1", "T2", "T3"]),
            ("S2", 2, &["T3", "T4", "T5"]),
        ],
    );
    assert_eq!(spans::line_solves(&line), (3, 5));
    // And the loads of each structure as if solved alone: the colours
    // change nothing.
    let c = cases(
        "[[case]]\nname = \"u\"\nweather = \"ice\"\nmirror = false\n\
         [[case.spans]]\nside = \"back\"\nice = 0.3\n",
    );
    let together = run(&line, &c);
    let lib = library();
    let facts = spans::Facts::of(&line, Some(&lib));
    for st in ["T1", "T2", "T3", "T4", "T5"] {
        let mut alone = line.clone();
        for (k, sp) in spans::spans_at(&line, &facts, &c[0], st, false) {
            alone.sections[k].case_spans = sp;
        }
        let plain = LoadCase {
            spans: Vec::new(),
            ..c[0].clone()
        };
        let r = run(&alone, &[plain]);
        let mine = |r: &[CaseLoads]| -> Vec<AttachmentLoad> {
            r[0].loads
                .iter()
                .filter(|l| l.structure == st)
                .cloned()
                .collect()
        };
        assert_eq!(mine(&together), mine(&r), "{st}");
    }
}

/// T1 dead end, T2 suspension, T3 strain, T4 suspension, T5 dead end, one
/// wire: S1 (T1–T3) and S2 (T3–T5) end on T3's one wire point, or, with
/// `jumper`, S2 starts at T3's set 2 and a jumper joins sets 1 and 2.
/// INVENTED.
fn strain_next_to(jumper: bool) -> Line {
    let line = line_of(
        &[
            straight("T1", 0.0, false, vec![(1, 0.0)]),
            straight("T2", 300.0, true, vec![(1, 0.0)]),
            straight("T3", 600.0, false, vec![(1, 0.0), (2, 0.0)]),
            straight("T4", 900.0, true, vec![(1, 0.0)]),
            straight("T5", 1200.0, false, vec![(1, 0.0)]),
        ],
        &[
            ("S1", 1, &["T1", "T2", "T3"]),
            ("S2", 1, &["T3", "T4", "T5"]),
        ],
    );
    if !jumper {
        return line;
    }
    let mut line = line;
    line.sections[1].points[0].set = 2;
    // A jumper of the example line, moved to T3.
    let example = Line::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap();
    line.jumpers.push(ohl_line::Jumper {
        id: "J".into(),
        cable: CABLE.into(),
        from: ohl_line::JumperEnd::wire("T3", 1),
        to: ohl_line::JumperEnd::wire("T3", 2),
        ..example.jumpers[0].clone()
    });
    line
}

/// At calculation level 3 and 4 the spans are counted on along the route
/// through a strain structure (decided 2026-11-30): for T4, next to the
/// strain structure T3, the back spans are S2's first (1), then S1's
/// second (2) and first (3) — at the same wire point or across a jumper;
/// at level 2 S1 keeps the weather case (exact: T3 rigid). `spans = 2`
/// stops after S1's second span. Ahead of T2: S1's second span, then
/// S2's two. The rules at factor 1 give nothing anywhere.
#[test]
fn spans_counted_along_the_route_at_level_three() {
    let factors = |r: &[(usize, Vec<ohl_line::CaseSpan>)], k: usize| -> Vec<(usize, f64)> {
        r.iter()
            .filter(|(s, _)| *s == k)
            .flat_map(|(_, sp)| sp.iter().map(|c| (c.span, c.ice)))
            .collect()
    };
    for jumper in [false, true] {
        let line = strain_next_to(jumper);
        let lib = library();
        let facts = spans::Facts::of(&line, Some(&lib));
        let all = &cases(
            "[[case]]\nname = \"b\"\nweather = \"ice\"\nmirror = false\n\
             [[case.spans]]\nside = \"back\"\nice = 0.4\n",
        )[0];
        let r = spans::spans_at(&line, &facts, all, "T4", true);
        assert_eq!(factors(&r, 1), [(0, 0.4)], "{jumper}");
        assert_eq!(factors(&r, 0), [(0, 0.4), (1, 0.4)], "{jumper}");
        let rigid = spans::spans_at(&line, &facts, all, "T4", false);
        assert_eq!(factors(&rigid, 0), [], "{jumper}");
        let two = &cases(
            "[[case]]\nname = \"b\"\nweather = \"ice\"\nmirror = false\n\
             [[case.spans]]\nside = \"back\"\nspans = 2\nice = 0.4\n",
        )[0];
        let r = spans::spans_at(&line, &facts, two, "T4", true);
        assert_eq!(factors(&r, 0), [(1, 0.4)], "{jumper}");
        let ahead = &cases(
            "[[case]]\nname = \"a\"\nweather = \"ice\"\nmirror = false\n\
             [[case.spans]]\nside = \"ahead\"\nice = 1.5\n",
        )[0];
        let r = spans::spans_at(&line, &facts, ahead, "T2", true);
        assert_eq!(factors(&r, 0), [(1, 1.5)], "{jumper}");
        assert_eq!(factors(&r, 1), [(0, 1.5), (1, 1.5)], "{jumper}");
        // The structures' line copies at level 3 and 4 carry it.
        let plan = spans::plan(&line, &facts, all, true);
        let (copy, _) = plan.iter().find(|(_, s)| s.contains("T4")).unwrap();
        assert_eq!(copy.sections[0].case_spans.len(), 2, "{jumper}");
        let ones = &cases(
            "[[case]]\nname = \"o\"\nweather = \"ice\"\nmirror = false\n\
             [[case.spans]]\nside = \"back\"\nice = 1.0\n",
        )[0];
        for st in ["T1", "T2", "T3", "T4", "T5"] {
            assert!(spans::spans_at(&line, &facts, ones, st, true).is_empty());
        }
    }
}

/// Of every structure and case of `r`: wind span, least and largest weight
/// span.
fn usage_spans(
    line: &Line,
    weather: &[WeatherCase],
    r: &[CaseLoads],
) -> Vec<(String, String, f64, [f64; 2])> {
    let types = ohl_structures::StructureLibrary::default();
    capacity::usage(line, &types, &library(), weather, r)
        .into_iter()
        .flat_map(|c| {
            let case = c.case;
            c.structures.into_iter().map(move |s| {
                (
                    case.clone(),
                    s.structure,
                    s.wind_span,
                    s.weight_span.unwrap(),
                )
            })
        })
        .collect()
}

/// The two spans at T2 by hand: from each span's horizontal tension H as
/// solved and its load per metre w (`back`, `ahead`; the ice's cross-section
/// is \\( \pi t (t + d) \\), so its load times the factor), the length of
/// wire each hangs on the near clamp, C·sinh(a/2C − asinh(h/(2C·sinh(a/2C)))),
/// C = H/w.
fn weight_span_by_hand(
    line: &Line,
    weather: &WeatherCase,
    spans: Vec<ohl_line::CaseSpan>,
    w: [f64; 2],
) -> f64 {
    let mut solving = line.clone();
    solving.sections[0].case_spans = spans;
    let shape = ohl_line::solve::solve_line(&solving, &library(), weather)
        .remove(0)
        .unwrap();
    let part = |span: usize, far: usize| {
        let (near, far) = (shape.clamps[1], shape.clamps[far]);
        let a = (far[0] - near[0]).hypot(far[1] - near[1]);
        let c = shape.spans[span].horizontal_tension / w[span];
        let m = a / (2.0 * c);
        c * (m - ((far[2] - near[2]) / (2.0 * c * m.sinh())).asinh()).sinh()
    };
    let (back, ahead) = (part(0, 0), part(1, 2));
    assert!(back > 100.0 && ahead < -5.0, "{back} {ahead}");
    back + ahead
}

/// [`suspension_line`], T3 90 m higher: its span pulls T2 up.
fn climbing_line() -> Line {
    let mut line = suspension_line();
    line.structures[2].wires[0].position[2] += 90.0;
    line
}

/// Unbalanced ice, the span pulling up with less (or more) of it: the
/// weight span is each span's part over the load per metre it was solved
/// with, against the catenaries by hand. Before 2026-12-23 every span's
/// part was taken over the weather case's full ice: with less ice on the
/// span pulling up its part was too short, the least weight span too long.
#[test]
fn unbalanced_ice_gives_each_span_its_own_load_per_metre() {
    let line = climbing_line();
    let weather = weather();
    let (_, own, ice) = drake();
    for f in [0.3, 2.0] {
        let c = cases(&format!(
            "[[case]]\nname = \"ahead\"\nweather = \"ice\"\nmirror = false\n\
             [[case.spans]]\nside = \"ahead\"\nice = {f:?}\n"
        ));
        let spans = vec![ohl_line::CaseSpan {
            span: 1,
            ice: f,
            wind: 1.0,
            weight: 0.0,
        }];
        let hand = weight_span_by_hand(&line, &weather[0], spans, [own + ice, own + f * ice]);
        let r = run(&line, &c);
        let found = usage_spans(&line, &weather, &r);
        let t2 = found.iter().find(|x| x.1 == "T2").unwrap();
        for x in t2.3 {
            // (The wire's stretch, some 0.1 %, is not in the hand value.)
            assert!((x - hand).abs() < 0.5, "{f}: {x} {hand}");
        }
    }
}

/// An added weight of twice the wire's own on the span pulling up counts in
/// its load per metre (before 2026-12-23: left out, the span's part three
/// times too long).
#[test]
fn an_added_weight_counts_in_the_weight_span() {
    let line = climbing_line();
    let weather = weather();
    let (_, own, _) = drake();
    let c = cases(
        "[[case]]\nname = \"overload\"\nweather = \"bare\"\nmirror = false\n\
         [[case.spans]]\nside = \"ahead\"\nweight = 2.0\n",
    );
    let spans = vec![ohl_line::CaseSpan {
        span: 1,
        ice: 1.0,
        wind: 1.0,
        weight: 2.0 * own,
    }];
    let hand = weight_span_by_hand(&line, &weather[1], spans, [own, 3.0 * own]);
    let r = run(&line, &c);
    let found = usage_spans(&line, &weather, &r);
    let t2 = found.iter().find(|x| x.1 == "T2").unwrap();
    for x in t2.3 {
        assert!((x - hand).abs() < 0.5, "{x} {hand}");
    }
}

/// The wind a case's rules put on a span counts in the wind span as its
/// local wind does: none ahead leaves half, 1.5 times ahead gives
/// (1 + 1.5)/2 of it.
#[test]
fn a_case_s_wind_on_a_span_counts_in_the_wind_span() {
    let weather = weather();
    for line in [strain_line(), suspension_line()] {
        for f in [0.0, 1.5] {
            let c = cases(&format!(
                "[[case]]\nname = \"back\"\nweather = \"wind\"\nmirror = false\n\
                 [[case.spans]]\nside = \"ahead\"\nwind = {f:?}\n"
            ));
            let found = usage_spans(&line, &weather, &run(&line, &c));
            let t2 = found.iter().find(|x| x.1 == "T2").unwrap().2;
            assert!((t2 - 150.0 * (1.0 + f)).abs() < 1e-9, "{f}: {t2}");
        }
    }
}

/// The worst of the wind spans, and the least and the largest weight span,
/// of T2 in the cases `r`.
fn worst_at_t2(line: &Line, weather: &[WeatherCase], r: &[CaseLoads]) -> [f64; 2] {
    let found = usage_spans(line, weather, r);
    let t2 = || found.iter().filter(|x| x.1 == "T2").map(|x| x.3);
    [
        t2().map(|w| w[0]).fold(f64::INFINITY, f64::min),
        t2().map(|w| w[1]).fold(f64::NEG_INFINITY, f64::max),
    ]
}

/// A wire broken in every span in turn: the least weight span is that of
/// the break giving it, though another break's vertical load is larger by
/// size (before 2026-12-23 only that one's was taken: above 0, where the
/// break of the back span leaves T2 pulled up). The type's least weight
/// span fails, naming the break.
#[test]
fn the_least_weight_span_is_taken_over_every_break() {
    let mut line = climbing_line();
    line.structures[2].wires[0].position[2] += 60.0;
    let weather = weather();
    let of = |span: &str| {
        cases(&format!(
            "[[case]]\nname = \"broken\"\nweather = \"bare\"\n\
             [case.broken]\nsection = \"S1\"\nspan = {span}\n"
        ))
        .remove(0)
    };
    let r = run(&line, &[of("\"every\"")]);
    let apart = run(&line, &[of("1"), of("2")]);
    let [lo, hi] = worst_at_t2(&line, &weather, &r);
    assert_eq!([lo, hi], worst_at_t2(&line, &weather, &apart));
    assert!(lo < -5.0 && hi > 100.0, "{lo} {hi}");
    // The loads kept per point: those of the largest vertical load.
    let largest = at(&r, "broken", "T2", "A1");
    assert!(largest.local[2] > 1000.0, "{:?}", largest.local);

    line.structures[1].structure_type = Some("t".into());
    let t: ohl_structures::StructureType = toml::from_str(
        "id = \"t\"\nname = \"t\"\nkind = \"lattice\"\n[[capacity.spans]]\n\
         angle = \"0 deg\"\nwind_span = \"400 m\"\nweight_span = \"600 m\"\n\
         min_weight_span = \"0 m\"\n",
    )
    .unwrap();
    let mut types = ohl_structures::StructureLibrary::default();
    types
        .insert(&std::path::PathBuf::from("t.ohls"), t)
        .unwrap();
    let u = capacity::usage(&line, &types, &library(), &weather, &r);
    let t2 = u[0]
        .structures
        .iter()
        .find(|s| s.structure == "T2")
        .unwrap();
    let check = t2.spans.as_ref().unwrap();
    assert!((check.usage - (1.0 - lo / 600.0)).abs() < 1e-9, "{check:?}");
    assert!(
        check.governs.ends_with("(uplift) (span 1 broken)"),
        "{check:?}"
    );
}

/// The uplift of one break is held against the allowable uplift though
/// another break's load down is larger by size (before 2026-12-24 it was
/// lost with the smaller load: the type passed at the other break's share
/// of its vertical load).
#[test]
fn an_uplift_of_one_break_is_checked_against_the_allowable_loads() {
    let mut line = climbing_line();
    line.structures[2].wires[0].position[2] += 60.0;
    line.structures[1].structure_type = Some("t".into());
    let weather = weather();
    let of = |span: &str| {
        cases(&format!(
            "[[case]]\nname = \"broken\"\nweather = \"bare\"\n\
             [case.broken]\nsection = \"S1\"\nspan = {span}\n"
        ))
        .remove(0)
    };
    let t: ohl_structures::StructureType = toml::from_str(
        "id = \"t\"\nname = \"t\"\nkind = \"lattice\"\n[[capacity.attachment]]\n\
         point = \"A1\"\nvertical = \"900 kN\"\nuplift = \"0.1 kN\"\n\
         transverse = \"900 kN\"\nlongitudinal = \"900 kN\"\n",
    )
    .unwrap();
    let mut types = ohl_structures::StructureLibrary::default();
    types
        .insert(&std::path::PathBuf::from("t.ohls"), t)
        .unwrap();
    let worst = |cases: &[LoadCase]| {
        let r = run(&line, cases);
        capacity::usage(&line, &types, &library(), &weather, &r)
            .iter()
            .flat_map(|u| &u.structures)
            .filter(|s| s.structure == "T2")
            .filter_map(|s| s.loads.clone())
            .max_by(|a, b| a.usage.total_cmp(&b.usage))
            .unwrap()
    };
    let (every, apart) = (worst(&[of("\"every\"")]), worst(&[of("1"), of("2")]));
    assert!(apart.usage > 1.0, "{apart:?}");
    assert!(
        (every.usage - apart.usage).abs() < 1e-9,
        "{every:?} {apart:?}"
    );
    assert!(
        every.governs.contains("uplift") && every.governs.ends_with("(span 1 broken)"),
        "{every:?}"
    );
}

/// The load per metre of a span with some of its bundle broken: the wires
/// left when the broken ones are gone, all of them when they hang in the
/// spacers; of a whole phase broken, what hung there.
#[test]
fn a_broken_bundle_carries_the_load_per_metre_of_its_reading() {
    let mut line = suspension_line();
    line.sections[0].bundle = 4;
    let (lib, weather) = (library(), weather());
    let (_, own, ice) = drake();
    let w = |span: usize, subconductors: Option<u32>, hanging: bool| {
        let b = [Break {
            span: 1,
            subconductors,
            hanging,
        }];
        let cable = lib.get(CABLE).unwrap();
        span_per_metre(&line.sections[0], cable, &weather[0], span, &b) / (own + ice)
    };
    for (span, k, hanging, wires) in [
        (1, Some(1), false, 3.0),
        (1, Some(1), true, 4.0),
        (1, None, false, 4.0),
        (0, Some(1), false, 4.0),
    ] {
        assert!((w(span, k, hanging) - wires).abs() < 1e-9, "{span} {k:?}");
    }
}
