// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Load cases a design code's plugin made, on the foundation of an invented
//! pole: without the code's factor and with it beside them, with their
//! clause, under more than their loads, and judged by plugins that read that
//! factor differently. The "code" is invented.

use std::path::Path;

use ohl_foundation_calc::Input;
use ohl_foundation_link::check::{Checked, Norm};
use ohl_foundation_link::{
    Ask, JointOptions, Made, MadeCases, PlacedValues, SectionLibrary, Structure, default_budget,
    support_loads,
};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::SupportLoads;
use ohl_plugins::structure_load_cases as plugin;
use ohl_structure_link::made_cases::{self, MadeBy, MadeEntries};
use ohl_structure_loads::{SpanSide, WireAttachment, WireEnd};
use ohl_structures::{LibraryItem as _, StructureType};

mod example_plugin;
use example_plugin::{NAME, folder, judged_by, removed_at_end};

/// A solid pole, 300 mm, 10 m, its feet at z = −1 m; the case written by
/// hand has `times` 2 kN to the right, 3 kN down and the pole's weight.
fn pole(times: f64) -> String {
    format!(
        r#"format = "ohl-structure"
version = 23
id = "p"
name = "p"
kind = "pole"
foot = "-1 m"
[[point]]
label = "A1"
point = ["0 m", "0 m", "9 m"]
[pole]
material = "wood"
wall = "solid"
fibre_stress = "40 MPa"
density = "600 kg/m3"
elasticity = "9 GPa"
[[pole.outline]]
z = "-1 m"
diameter = "300 mm"
[[pole.outline]]
z = "9 m"
diameter = "300 mm"
[[load_case]]
name = "by hand"
self_weight = {times}
[[load_case.structure.point]]
value = "{} N"
direction = "x"
points = ["A1"]
[[load_case.structure.point]]
value = "{} N"
direction = "-z"
points = ["A1"]
"#,
        2000.0 * times,
        3000.0 * times
    )
}

/// The place P1 with one wire end, and the case made there: 2 kN and 3 kN
/// × 1.4.
fn made(text: &str) -> (MadeCases, PlacedValues) {
    let mut v = PlacedValues::pending("P1", "invented line", "p", "");
    v.wire_ends.push(WireEnd {
        section: "S1".into(),
        set: 1,
        points: vec!["A1".into()],
        at: [0.0, 0.0, 9.0],
        side: SpanSide::Back,
        to: "P0".into(),
        direction: [0.0, -1.0],
        wind_from_right: [-1.0, 0.0],
        span: 50.0,
        section_length: 500.0,
        attachment: WireAttachment::Suspended,
        earth: false,
        system: None,
        circuit: String::new(),
        phase: "L1".into(),
        wire_type: "invented".into(),
        subconductors: 1,
        pulls: Vec::new(),
        no_pulls: None,
    });
    let t = StructureType::parse(Path::new("p.ohls"), text).unwrap();
    let s = made_cases::sent(&t, Path::new("."), &SectionLibrary::default(), &v, None).unwrap();
    let by = MadeBy {
        plugin: "example".into(),
        version: "0.1.0".into(),
        hash: "00".into(),
        code: "Example rules".into(),
    };
    let point = |force| plugin::PointLoad {
        point: "A1".into(),
        force,
        what: "invented".into(),
    };
    let case = plugin::LoadCase {
        name: "wind".into(),
        clause: "E 6".into(),
        groups: Vec::new(),
        sentence: "An invented case.".into(),
        stage: None,
        twin_of: None,
        states: Vec::new(),
        pulls: Vec::new(),
        winds: Vec::new(),
        points: vec![point((2000.0, 0.0, 3000.0))],
        factor: 1.4,
        factor_from: "7.9".into(),
        notes: vec!["invented: something is left out".into()],
    };
    let answer = plugin::Made {
        cases: vec![case],
        notes: Vec::new(),
        replaces: Vec::new(),
    };
    let mut m = made_cases::made(by, MadeEntries::default(), &s, &answer);
    m.confirmed = Some(made_cases::Confirmation::default());
    (m, v)
}

fn asked<'a>(text: &'a str, sections: &'a SectionLibrary, made: Option<Made<'a>>) -> Ask<'a> {
    Ask {
        text,
        dir: None,
        sections,
        table: None,
        behind: None,
        made,
        extension: None,
        case: None,
        options: JointOptions::default(),
        stands: Default::default(),
        software: "test",
    }
}

fn solve(text: &str, made: Option<Made>) -> Result<SupportLoads, String> {
    let sections = SectionLibrary::default();
    support_loads(&asked(text, &sections, made), &default_budget())
}

fn moment(l: &SupportLoads, case: usize) -> f64 {
    l.cases[case].feet[0].moment[1]
}

#[test]
fn made_cases_come_without_their_factor_and_with_their_clause() {
    let text = pole(1.0);
    let (cases, line) = made(&text);
    let of = Made {
        cases: &cases,
        line: &line,
        loads_at: &[],
    };
    let l = solve(&text, Some(of)).unwrap();
    assert_eq!(l.cases.len(), 1);
    let c = &l.cases[0];
    assert_eq!(c.case, "wind");
    assert_eq!(c.clause, "Example rules, E 6");
    assert_eq!(c.own_factor, Some(1.4));
    let fact = "with the factor 1.4 on every load, taken off here";
    assert!(l.notes.iter().any(|n| n.contains(fact)), "{:?}", l.notes);
    assert!(c.notes.iter().any(|n| n.contains("left out")));
    assert!(l.notes.iter().any(|n| n.contains("Example rules")));
    // What the line says of a jumper's own pull is in the code's cases too.
    let missing = "NOT ON THE SAFE SIDE for the loads at the ends of the jumpers below: J";
    let mut said = line.clone();
    let mut recipe = ohl_structure_loads::LoadCaseRecipe::new("of the line");
    recipe.description = format!("invented\n{missing}");
    said.library_cases = vec![recipe.clone(), recipe];
    let with = solve(&text, Some(Made { line: &said, ..of })).unwrap();
    assert_eq!(with.notes.iter().filter(|n| *n == missing).count(), 1);
    assert_eq!(with.cases[0].feet, c.feet);
    // One the plugin adds beyond its code is only like that clause.
    let mut more = cases.clone();
    more.cases[0].groups = vec!["G1".into(), "G2".into()];
    let of = Made { cases: &more, ..of };
    let added = solve(&text, Some(of)).unwrap();
    let like = "Example rules, E 6, beyond the code: G1, G2";
    assert_eq!(added.cases[0].clause, like);
    assert_eq!(added.cases[0].feet, c.feet);
    // Their type confirmed for other wires: the words of the structure's own
    // results, with the same loads.
    let marked = |l: &SupportLoads| l.notes.iter().filter(|n| n.contains("the type of")).count();
    assert_eq!(marked(&l), 0);
    let mut old = cases.clone();
    old.lapsed = Some("invented reason".into());
    let older = MadeCases {
        confirmed: None,
        ..cases.clone()
    };
    for (m, why) in [(&old, "invented reason"), (&older, "does not say")] {
        let said = solve(&text, Some(Made { cases: m, ..of })).unwrap();
        let words = m.kind_words().unwrap();
        assert!(words.starts_with("NOT ON THE SAFE SIDE: ") && words.contains(why));
        assert!(said.notes.contains(&words), "{:?}", said.notes);
        assert_eq!(said.cases, l.cases);
    }
    // As the same loads written by hand, and those have no clause.
    let own = solve(&text, None).unwrap();
    assert_eq!(own.cases[0].clause, "");
    assert_eq!(own.cases[0].own_factor, None);
    for k in 0..3 {
        let (a, b) = (c.feet[0].force[k], own.cases[0].feet[0].force[k]);
        assert!((a - b).abs() < 1e-6, "{a} {b}");
    }
    assert!((moment(&l, 0) / moment(&own, 0) - 1.0).abs() < 1e-9);
    assert!((c.of_weight[0].force[2] / own.cases[0].of_weight[0].force[2] - 1.0).abs() < 1e-9);
}

/// The pole under 1.5 times its loads: the solve × 1.5 is that of a case
/// written with 1.5 times the loads, and more than 1.5 times the first.
#[test]
fn a_pole_that_bends_is_solved_under_the_larger_loads() {
    let text = pole(1.0);
    let (cases, line) = made(&text);
    let of = Made {
        cases: &cases,
        line: &line,
        loads_at: &[1.5],
    };
    let l = solve(&text, Some(of)).unwrap();
    assert_eq!(l.cases.len(), 2);
    let more = &l.cases[1];
    assert_eq!(more.solve, "under 1.5 times its loads, divided by 1.5");
    assert_eq!(more.clause, l.cases[0].clause);
    assert_eq!(more.own_factor, Some(1.4));
    let by_hand = solve(&pole(1.5), None).unwrap();
    let ratio = 1.5 * moment(&l, 1) / moment(&by_hand, 0);
    assert!((ratio - 1.0).abs() < 1e-9, "{ratio}");
    // Bending makes it more than in proportion; the forces stay.
    let grows = moment(&l, 1) / moment(&l, 0);
    assert!(grows > 1.001 && grows < 1.1, "{grows}");
    let (a, b) = (more.feet[0].force, l.cases[0].feet[0].force);
    assert!((a[2] - b[2]).abs() < 1e-6 * b[2].abs(), "{a:?} {b:?}");
    assert!((more.of_weight[0].force[2] - l.cases[0].of_weight[0].force[2]).abs() < 1e-6);
    let said = format!("at most {:.1} %", 100.0 * (grows - 1.0));
    assert!(l.notes.iter().any(|n| n.contains(&said)), "{:?}", l.notes);
}

#[test]
fn cases_of_another_place_or_state_are_refused() {
    let text = pole(1.0);
    let (cases, line) = made(&text);
    let ask = |cases: &MadeCases, line: &PlacedValues, at: &[f64]| {
        let of = Made {
            cases,
            line,
            loads_at: at,
        };
        solve(&text, Some(of)).unwrap_err()
    };
    let other = PlacedValues {
        structure: "P2".into(),
        ..line.clone()
    };
    assert!(ask(&cases, &other, &[]).contains("P2"));
    let mut changed = line.clone();
    changed.wire_ends[0].span = 51.0;
    assert!(ask(&cases, &changed, &[]).contains("another state"));
    assert!(ask(&cases, &line, &[0.0]).contains("above 0"));
}

/// Made by another build of the plugin than the one beside the structure
/// (2026-12-24): refused, with the same line; by that build: taken; no
/// plugin there: calculated, and said that nobody can tell.
#[test]
fn cases_of_another_build_of_the_plugin_are_refused() {
    let text = pole(1.0);
    let (mut cases, line) = made(&text);
    cases.made_by.plugin = "invented-code".into();
    let dir = removed_at_end(
        std::env::temp_dir().join(format!("ohl-foundation-build-{}", std::process::id())),
    );
    let sections = SectionLibrary::default();
    let solve = |cases: &MadeCases| {
        let of = Made {
            cases,
            line: &line,
            loads_at: &[],
        };
        let ask = Ask {
            dir: Some(&dir),
            ..asked(&text, &sections, Some(of))
        };
        support_loads(&ask, &default_budget())
    };
    std::fs::create_dir_all(&dir).unwrap();
    let said = solve(&cases).unwrap().notes;
    let words = |n: &String| n.starts_with("NOT ON THE SAFE SIDE") && n.contains("cannot be known");
    assert!(said.iter().any(words), "{said:?}");
    let plugin = dir.join("Plugins/invented-code");
    std::fs::create_dir_all(&plugin).unwrap();
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/examples")
        .join(NAME);
    let manifest = std::fs::read_to_string(ohl_plugins::manifest_path(&from)).unwrap();
    std::fs::write(
        ohl_plugins::manifest_path(&plugin),
        manifest.replacen(NAME, "invented-code", 1),
    )
    .unwrap();
    let why = solve(&cases).unwrap_err();
    assert!(why.contains("made by invented-code"), "{why}");
    cases.made_by = MadeBy {
        code: cases.made_by.code.clone(),
        ..MadeBy::found_beside("invented-code", &[&dir]).unwrap()
    };
    let said = solve(&cases).unwrap().notes;
    assert!(!said.iter().any(words), "{said:?}");
    std::fs::remove_dir_all(&dir).ok();
}

fn example(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// The pole of `examples/foundations`, 2.4 m deep, in gravel under `loads`, judged by
/// `method` of the example plugin.
fn judged(
    dir: &Path,
    method: &str,
    loads: &SupportLoads,
    structure: Option<&Structure>,
) -> Checked {
    let input = Input {
        foundation: &FoundationType::parse(
            &example("pole-in-ground.ohlfo").replace("3.4 m", "2.4 m"),
        )
        .unwrap(),
        ground: &GroundProfile::parse(&example("gravel.ohlgr")).unwrap(),
        loads,
        rotation_limit: None,
        software: "test",
    };
    let norm = Norm::find(&format!("{NAME}/{method}"), dir).unwrap();
    judged_by(&norm, &input, structure, None)
}

/// The ratios in sand (Broms) of the first situation, each with its load
/// case.
fn in_sand(c: &Checked) -> Vec<(String, f64)> {
    let s = &c.situations[0];
    let r = s.results.as_ref().unwrap();
    let m = (r.feet[0].methods.iter())
        .find(|m| m.id == "broms-sand")
        .unwrap();
    (m.cases.iter())
        .map(|c| (s.cases[c.case].case.clone(), c.ratio.unwrap()))
        .collect()
}

/// By hand, Broms in sand for that pole: 0.8 m of concrete, counted on from
/// 0.3 m to 2.4 m below the surface (2.1 m), 19 kN/m³, tan 33° / 1.17:
/// (H · 2.1 + M + 0.3 H) / (19 · 0.8 · 2.1³ · K_p / 2). `times` the 2 kN,
/// 10 m up, and `bent` times the moment for the pole's lean.
fn by_hand(times: f64, bent: f64) -> f64 {
    let h = times * 2000.0;
    let m = h * 10.0 * bent;
    let phi = (33f64.to_radians().tan() / 1.17).atan();
    let kp = (std::f64::consts::FRAC_PI_4 + phi / 2.0).tan().powi(2);
    (h * 2.1 + m + 0.3 * h) / (0.5 * 19e3 * 0.8 * 2.1f64.powi(3) * kp)
}

/// How many times larger the lean makes the moment of the pole written with
/// `times` its loads.
fn bent(times: f64) -> f64 {
    moment(&solve(&pole(times), None).unwrap(), 0) / (times * 2000.0 * 10.0)
}

/// The same made cases, the code's factor 1.4 beside them: a norm that wants
/// the loads bare gets 1.23 times them, one that wants that factor back on
/// 1.23 · 1.4 = 1.722 times. For each the pole is solved under its own
/// factor, without being asked for it, and the larger ratio is that one.
#[test]
fn the_norm_says_whether_the_factor_counts() {
    let Some(dir) = folder("own-factor") else {
        return;
    };
    let text = pole(1.0);
    let (cases, line) = made(&text);
    let sections = SectionLibrary::default();
    let of = Made {
        cases: &cases,
        line: &line,
        loads_at: &[],
    };
    let structure = Structure {
        ask: asked(&text, &sections, Some(of)),
        budget: default_budget(),
    };
    let loads = support_loads(&structure.ask, &structure.budget).unwrap();
    for (method, times) in [("example-whole", 1.23), ("example-back-on", 1.722)] {
        let c = judged(&dir, method, &loads, Some(&structure));
        assert!(c.not_judged.is_empty(), "{:?}", c.not_judged);
        let found = in_sand(&c);
        let solve = format!("wind (under {times} times its loads, divided by {times})");
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!((found[0].0.as_str(), &found[1].0), ("wind", &solve));
        let expected = [by_hand(times, bent(1.0)), by_hand(times, bent(times))];
        for ((_, got), by_hand) in found.iter().zip(expected) {
            assert!((got / by_hand - 1.0).abs() < 1e-6, "{got} {by_hand}");
        }
        assert!(found[1].1 > 1.001 * found[0].1, "the pole bends");
        let s = &c.situations[0];
        assert!((s.cases[0].factor - times).abs() < 1e-12);
        assert!(s.notes.iter().any(|n| n.contains("than in proportion")));
        assert!(!s.notes.iter().any(|n| n.starts_with("NOT ON")));
        let v = (c.verdicts.iter()).find(|v| v.place == "foot pole" && v.clause == "E 3");
        assert_eq!(v.unwrap().case.as_deref(), Some(solve.as_str()));
    }
    // The loads alone: in proportion, and said.
    let c = judged(&dir, "example-back-on", &loads, None);
    let found = in_sand(&c);
    assert_eq!(found.len(), 1);
    assert!((found[0].1 / by_hand(1.722, bent(1.0)) - 1.0).abs() < 1e-6);
    assert!((c.situations[0].notes.iter()).any(|n| n.starts_with("NOT ON THE SAFE SIDE")));
}

/// Loads of which nobody says what factor is in them: asked for by the norm
/// that needs it.
#[test]
fn a_factor_that_is_not_known_is_asked_for() {
    let Some(dir) = folder("no-factor") else {
        return;
    };
    let loads = solve(&pole(1.0), None).unwrap();
    let c = judged(&dir, "example-back-on", &loads, None);
    let said = "the factor of their own code";
    assert!(
        c.not_judged.iter().any(|n| n.contains(said)),
        "{:?}",
        c.not_judged
    );
}
