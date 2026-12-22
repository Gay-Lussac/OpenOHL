// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a plugin gives through `structure-load-cases` is taken only when
//! it is an answer; the example plugin's answers through the host
//! (invented structure and rules).

use super::*;
use std::path::PathBuf;

fn plugin(relative: &str) -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join(relative);
    if crate::Manifest::load(&dir).unwrap().entry_path().is_file() {
        return Some(dir);
    }
    assert!(
        ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugin not built: {relative}"
    );
    eprintln!("skipping: {relative} not built");
    None
}

fn end(set: u32, point: &str, side: Side, direction: (f64, f64), held: Held) -> WireEnd {
    WireEnd {
        section: format!("S{set}"),
        set,
        points: vec![point.into()],
        at: (0.0, 0.0, 20.0 + f64::from(set)),
        side,
        to: if side == Side::Back { "P0" } else { "P2" }.into(),
        direction,
        span: 300.0,
        section_length: 900.0,
        held,
        earth: set == 2,
        system: None,
        phase: String::new(),
        subconductors: 1,
        wind_from_right: (-1.0, 0.0),
        pulls: ["wind", "cold"]
            .map(|c| Pull {
                line_case: c.into(),
                force: (2e4 * direction.0, 2e4 * direction.1),
            })
            .to_vec(),
        no_pulls: None,
    }
}

fn structure() -> PlacedStructure {
    let both = |set, point: &str| {
        [(Side::Back, -1.0), (Side::Ahead, 1.0)]
            .map(|(s, y)| end(set, point, s, (0.0, y), Held::Suspended))
    };
    PlacedStructure {
        id: "P1".into(),
        height: 25.0,
        local_wind: 1.0,
        material: "steel".into(),
        body: Body::AngleLattice,
        ends: [both(1, "a"), both(2, "e")].concat(),
        points: [("a", 1), ("e", 2)]
            .map(|(label, set)| AttachmentPoint {
                label: label.into(),
                sets: vec![set],
                string_area: 0.0,
            })
            .to_vec(),
        line_cases: vec!["wind".into(), "cold".into()],
        parameters: String::new(),
    }
}

fn offered() -> Offered {
    let c = |id: &str| Choice {
        id: id.into(),
        name: id.into(),
        what: String::new(),
    };
    Offered {
        code: "test".into(),
        kinds: vec![c("suspension"), c("strain")],
        groups: vec![c("alone")],
        options: Vec::new(),
    }
}

fn case(name: &str) -> LoadCase {
    LoadCase {
        name: name.into(),
        clause: "1".into(),
        groups: Vec::new(),
        sentence: "All wires pull.".into(),
        stage: None,
        twin_of: None,
        states: [1, 2]
            .map(|set| SetState {
                set,
                line_case: "wind".into(),
            })
            .to_vec(),
        pulls: vec![WirePull {
            end: 0,
            share: 1.0,
            direction: None,
        }],
        winds: vec![BodyWind {
            towards: (-1.0, 0.0),
            pressure: 500.0,
            includes_shape: true,
            lee: 1.0,
            above: Some((80.0, 700.0)),
        }],
        points: vec![PointLoad {
            point: "a".into(),
            force: (10.0, 0.0, 0.0),
            what: "strings".into(),
        }],
        factor: 1.2,
        factor_from: "1".into(),
        notes: Vec::new(),
    }
}

fn made(cases: Vec<LoadCase>) -> Made {
    Made {
        cases,
        notes: Vec::new(),
        replaces: vec!["wind".into()],
    }
}

#[test]
fn a_bad_answer_is_refused_with_its_reason() {
    let s = structure();
    let o = offered();
    check_made(&o, &s, &made(vec![case("a"), case("b")])).unwrap();
    let refused = |why: &str, change: &dyn Fn(&mut LoadCase)| {
        let mut c = case("bad");
        change(&mut c);
        let e = check_made(&o, &s, &made(vec![case("a"), c])).unwrap_err();
        assert!(e.contains(why), "{why}: {e}");
    };
    refused("wire end 4 pulls, 4 sent", &|c| c.pulls[0].end = 4);
    refused("share of 1.01 (0 to 1)", &|c| c.pulls[0].share = 1.01);
    refused("share of -0.1", &|c| c.pulls[0].share = -0.1);
    refused("share of NaN", &|c| c.pulls[0].share = f64::NAN);
    refused("pulls twice", &|c| c.pulls.push(c.pulls[0]));
    refused("no direction", &|c| c.pulls[0].direction = Some((1.0, 1.0)));
    refused("its set is in no line case", &|c| {
        c.states.remove(0);
    });
    refused("no wire set", &|c| c.states.clear());
    refused("set 7 has no wire", &|c| c.states[0].set = 7);
    refused("set 1 named twice", &|c| c.states[1].set = 1);
    refused("\"ice\" is no line case", &|c| {
        c.states[0].line_case = "ice".into();
    });
    refused("no point sent", &|c| c.points[0].point = "z".into());
    refused("a load of NaN N", &|c| c.points[0].force.2 = f64::NAN);
    refused("a wind of -1 Pa", &|c| c.winds[0].pressure = -1.0);
    refused("a wind of inf Pa", &|c| {
        c.winds[0].above = Some((80.0, f64::INFINITY));
    });
    refused("a wind above NaN m", &|c| {
        c.winds[0].above = Some((f64::NAN, 1.0));
    });
    refused("a lee factor of 1.2", &|c| c.winds[0].lee = 1.2);
    refused("no direction", &|c| c.winds[0].towards = (0.0, 0.0));
    refused("a factor of 0", &|c| c.factor = 0.0);
    refused("group \"x\" is not offered", &|c| {
        c.groups = vec!["x".into()]
    });
    refused("no other case", &|c| c.twin_of = Some("bad".into()));
    refused("no other case", &|c| c.twin_of = Some("nowhere".into()));
    refused("not said in words", &|c| c.sentence = " ".into());
    refused("over 2000 characters", &|c| c.sentence = "x".repeat(2001));
    refused("over 200 characters", &|c| c.name = "x".repeat(201));
    refused("without a name", &|c| c.name = String::new());
    refused("two load cases named \"a\"", &|c| c.name = "a".into());
    // The case is named.
    refused("load case \"bad\"", &|c| c.factor = f64::NAN);

    let many = made((0..=MAX_CASES).map(|i| case(&i.to_string())).collect());
    let e = check_made(&o, &s, &many).unwrap_err();
    assert!(e.contains("5001 load cases, at most 5000"), "{e}");
    let mut other = made(vec![case("a")]);
    other.replaces = vec!["ice".into()];
    let e = check_made(&o, &s, &other).unwrap_err();
    assert!(e.contains("replaces \"ice\""), "{e}");
}

/// The line gives the forces of a point's sets together: they cannot be in
/// two line cases, or one strung and one not.
#[test]
fn the_sets_of_one_point_stay_together() {
    let mut s = structure();
    s.points[0].sets = vec![1, 2];
    check_made(&offered(), &s, &made(vec![case("a")])).unwrap();
    let mut c = case("a");
    c.states[1].line_case = "cold".into();
    let e = check_made(&offered(), &s, &made(vec![c.clone()])).unwrap_err();
    assert!(e.contains("point a holds sets [1, 2]"), "{e}");
    c.states.pop();
    assert!(check_made(&offered(), &s, &made(vec![c])).is_err());
}

#[test]
fn what_is_offered_proposed_and_sent_is_checked() {
    let o = offered();
    check_offered(&o).unwrap();
    let mut two = o.clone();
    two.kinds.push(two.kinds[0].clone());
    assert!(check_offered(&two).unwrap_err().contains("suspension"));
    two.kinds.clear();
    assert!(check_offered(&two).is_err());

    let mut s = structure();
    let p = Proposal {
        kind: "strain".into(),
        reason: "dead-ended".into(),
        top_earth_sets: vec![2],
    };
    check_proposal(&o, &s, &p).unwrap();
    for bad in [
        Proposal {
            kind: "tree".into(),
            ..p.clone()
        },
        Proposal {
            reason: String::new(),
            ..p.clone()
        },
        Proposal {
            top_earth_sets: vec![9],
            ..p
        },
    ] {
        assert!(check_proposal(&o, &s, &bad).is_err());
    }

    let first = s.ends[0].clone();
    s.ends = vec![first; MAX_ENDS + 1];
    assert!(check_sent(&s).unwrap_err().contains("1001 wire ends"));
    s = structure();
    s.line_cases = vec!["x".into(); MAX_LINE_CASES + 1];
    assert!(check_sent(&s).unwrap_err().contains("201 line cases"));
}

fn entries(kind: &str) -> Entries {
    Entries {
        kind: kind.into(),
        top_earth_sets: vec![2],
        stages: Vec::new(),
        groups_off: Vec::new(),
        options: Vec::new(),
    }
}

/// The example plugin through the host: what it offers, proposes and makes.
#[test]
fn the_example_makes_the_cases_of_a_structure() {
    let Some(dir) = plugin("examples/structure-load-cases-example") else {
        return;
    };
    let host = WasmHost::new().unwrap();
    let o = host.structure_load_cases_offer(&dir).unwrap().unwrap();
    assert_eq!(o.kinds.len(), 2);
    let s = structure();
    let p = host.propose_structure(&dir, &s).unwrap().unwrap();
    assert_eq!((p.kind.as_str(), p.top_earth_sets), ("suspension", vec![2]));

    let make = |e: &Entries| host.make_structure_load_cases(&dir, &s, e);
    let m = make(&entries("suspension")).unwrap().unwrap();
    // Two line cases with the wind from two sides; four wires broken; four
    // alone.
    assert_eq!(m.cases.len(), 2 * 2 + 4 + 4);
    let off = Entries {
        groups_off: vec!["alone".into()],
        options: vec!["lee".into()],
        stages: vec![Stage {
            name: "first".into(),
            sets: vec![1],
        }],
        ..entries("strain")
    };
    let m = make(&off).unwrap().unwrap();
    assert_eq!(m.cases.len(), 2 * 2 * 2 + 4);
    assert_eq!(m.cases[0].winds[0].lee, 0.7);
    assert_eq!(m.cases[4].states.len(), 1, "the stage has one set");

    // Entries the plugin does not offer, or without a wire.
    let refused = |e: Entries, why: &str| {
        let e = make(&e).unwrap_err().to_string();
        assert!(
            e.contains(why) && e.contains("structure-load-cases-example"),
            "{e}"
        );
    };
    refused(entries("tree"), "no type \"tree\"");
    refused(
        Entries {
            groups_off: vec!["x".into()],
            ..entries("strain")
        },
        "no group \"x\"",
    );
    refused(
        Entries {
            top_earth_sets: vec![9],
            ..entries("strain")
        },
        "set 9",
    );
    // The plugin's own refusal.
    let mut none = structure();
    none.line_cases.clear();
    let e = host
        .make_structure_load_cases(&dir, &none, &entries("strain"))
        .unwrap_err();
    assert!(e.to_string().contains("gives no load case"), "{e}");
}

/// A plugin without the export (as built before it existed) loads as
/// before and gives none.
#[test]
fn a_plugin_without_the_export_gives_none() {
    let host = WasmHost::new().unwrap();
    for name in ["code-old", "code-presets", "hello-wasm"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/compat-0.3")
            .join(name);
        assert!(host.check_plugin(&dir).passed(), "{name}");
        assert!(host.structure_load_cases_offer(&dir).unwrap().is_none());
        assert!(
            host.propose_structure(&dir, &structure())
                .unwrap()
                .is_none()
        );
        let none = host.make_structure_load_cases(&dir, &structure(), &entries("strain"));
        assert!(none.unwrap().is_none());
    }
}
