// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A fixed post insulator on a lattice pylon (2026-11-14, the post plan's
//! phase 2c): the typed example's T2 holding its set 1 on an upright post
//! 1.5 m tall standing on its attachment point A1. The line's values at A1
//! are its loads summed — the post's top and its own weight and wind at its
//! middle — once per quantity (before, the second was sent and never
//! read); the post's moment is sent split by the force components; a
//! structure load case takes it with its factors, exactly; the
//! finite-element load puts it at A1's joint where a frame meets it, else
//! leaves it out and says NOT ON THE SAFE SIDE.

use std::path::{Path, PathBuf};

use ohl_line::Line;
use ohl_loads::{CaseLoads, LoadCases};
use ohl_structure_link::{fe_loads, line_values};
use ohl_structure_loads::{LineQuantity, StructureLoadCases, evaluate};
use ohl_structures::{LibraryItem, StructureLibrary, StructureType};
use ohl_structures_fe::Model;

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/synthetic-line")
}

fn type_02() -> StructureType {
    let path = ex().join("Structures/type-02.ohls");
    StructureType::parse(&path, &std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// The typed example with T2's set 1 on an upright fixed post on A1.
fn with_a_post() -> (Line, Vec<CaseLoads>) {
    with_posts_on(&["T2"])
}

/// The typed example with set 1 of each structure `ids` on an upright
/// fixed post on A1, made by hand on the line.
fn with_posts_on(ids: &[&str]) -> (Line, Vec<CaseLoads>) {
    let types = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    for id in ids {
        let t2 = line.structures.iter_mut().find(|s| s.id == *id).unwrap();
        let w = t2.wire_at_set(1).unwrap().label.clone();
        let base = t2.point("A1").unwrap().position;
        t2.strings.retain(|x| x.wire != w || x.top == "A1");
        let x = t2.strings.iter_mut().find(|x| x.wire == w).unwrap();
        x.post = true;
        x.strain = false;
        x.angle_deg = 180.0;
        x.length = 1.5;
        x.weight = 450.0;
        x.wind_area = 0.3;
        let wire = t2.wires.iter_mut().find(|v| v.label == w).unwrap();
        wire.position = [base[0], base[1], base[2] + 1.5];
    }
    line.validate().unwrap();
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let cases = LoadCases::load(&ex().join("load-cases.ohllc")).unwrap();
    let loads = ohl_loads::structure_loads(
        &line,
        &library,
        &weather,
        &cases.cases,
        &ohl_wirefe::default_fe_budget(),
    )
    .unwrap();
    (line, loads)
}

const CASE: &str = r#"
[[load_case]]
name = "post"
description = "Invented factors."

[[load_case.line]]
result = "wind"
vertical = 1.35
transverse = 1.5
longitudinal = 1.1
"#;

#[test]
fn a_posts_moment_reaches_the_pylon() {
    let (line, loads) = with_a_post();
    let values = line_values(&loads, &line, "T2");
    let wind = loads.iter().find(|c| c.case.name == "wind").unwrap();
    let at_a1: Vec<&ohl_loads::AttachmentLoad> = wind
        .loads
        .iter()
        .filter(|l| l.structure == "T2" && l.point == "A1")
        .collect();
    // The top's load and the post's own at its middle.
    assert!(at_a1.len() >= 2, "{at_a1:?}");
    // One value per quantity at A1, the loads summed.
    let rows: Vec<_> = values
        .values
        .iter()
        .filter(|v| {
            v.case == "wind"
                && v.point.as_deref() == Some("A1")
                && v.set.is_none()
                && v.quantity == LineQuantity::Transverse
        })
        .collect();
    assert_eq!(rows.len(), 1);
    let sum: f64 = at_a1.iter().map(|l| l.local[0]).sum();
    assert!(
        (rows[0].value - sum).abs() < 1e-9,
        "{} {sum}",
        rows[0].value
    );
    // The moment, split by component, as the loads give it.
    let m = values
        .moments
        .iter()
        .find(|m| m.case == "wind" && m.point == "A1")
        .expect("the post's moment sent");
    let wind_moment: f64 = m.from_transverse.iter().map(|x| x * x).sum::<f64>().sqrt();
    assert!(wind_moment > 100.0, "{m:?}");
    // A structure load case takes it with its factors: exactly the
    // loads' factored moment about A1.
    let f: [f64; 3] = [1.5, 1.1, 1.35];
    let expected = at_a1.iter().fold([0.0; 3], |mut a, l| {
        let by = l.moments_by_component();
        let largest = f[0].max(f[1]).max(f[2]);
        for k in 0..3 {
            a[k] += f[0] * by[0][k] + f[1] * by[1][k] + f[2] * by[2][k] + largest * l.couple[k];
        }
        a
    });
    let structure = type_02();
    let recipes = StructureLoadCases::parse(CASE).unwrap().cases;
    let table = evaluate(&recipes, &structure, &values);
    let row = table
        .case("post")
        .find(|r| r.label == "A1")
        .expect("A1's line forces");
    for k in 0..3 {
        assert!(
            (row.moment[k] - expected[k]).abs() < 1e-6 * (1.0 + expected[k].abs()),
            "{:?} {expected:?}",
            row.moment
        );
    }
    // The table through CSV and back keeps it.
    let back = ohl_structure_loads::LoadTable::from_csv(&table.to_csv()).unwrap();
    assert_eq!(back, table);
    // Into the finite-element model: at A1's joint where a frame meets
    // it, else left out and said.
    let model = Model::load(&ex().join("Structures/type-02.ohls")).unwrap();
    let node = model.attachment_node("A1").unwrap();
    let loads = fe_loads(&model, &table, "post", 1.0).unwrap();
    let at = model
        .point_load_with(
            "A1",
            [row.force[0], row.force[1], -row.force[2]],
            row.moment,
        )
        .unwrap();
    let applied: Vec<_> = loads.nodal.iter().filter(|l| l.node == node).collect();
    if model.frame_at(node) {
        assert!(at.moment_applied && at.note.is_none());
        assert!(applied.iter().any(|l| l.moment != [0.0; 3]));
    } else {
        assert!(!at.moment_applied);
        let note = at.note.expect("said");
        assert!(
            note.starts_with("NOT ON THE SAFE SIDE") && note.contains("post insulator"),
            "{note}"
        );
        assert!(applied.iter().all(|l| l.moment == [0.0; 3]));
    }
}

/// type-02's text with its string S1 (A1 to W1) made a post: `post`, the
/// lines replacing its length and weight (structure file version 13).
fn type_02_with(post: &str) -> String {
    let path = ex().join("Structures/type-02.ohls");
    let text = std::fs::read_to_string(path).unwrap();
    let s1 = "label = \"S1\"\ntop = \"A1\"\nwire = \"W1\"\nlength = \"3.500 m\"\n\
              weight = \"900.0 N\"\n";
    assert!(text.contains(s1), "type-02's S1 changed");
    text.replace("version = 8", "version = 13").replace(
        s1,
        &format!("label = \"S1\"\ntop = \"A1\"\nwire = \"W1\"\n{post}"),
    )
}

/// The typed example resolved with type-02 replaced by the text
/// `type_02`, and its structure loads.
fn typed_with(type_02: &str) -> (Line, Vec<CaseLoads>) {
    let all = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut types = StructureLibrary::default();
    for t in all.iter() {
        let path = all.path(&t.id).unwrap();
        let t = if t.id == "type-02" {
            StructureType::parse(path, type_02).unwrap()
        } else {
            t.clone()
        };
        types.insert(path, t).unwrap();
    }
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let cases = LoadCases::load(&ex().join("load-cases.ohllc")).unwrap();
    let loads = ohl_loads::structure_loads(
        &line,
        &library,
        &weather,
        &cases.cases,
        &ohl_wirefe::default_fe_budget(),
    )
    .unwrap();
    (line, loads)
}

/// The same post given by the **structure type** (2026-11-15, the post
/// plan's phase 2c step 2): type-02's S1 an upright fixed post 1.5 m tall
/// on A1. The line sends the same values and moments at A1 as for the post
/// made by hand on T2; a structure load case takes the moment, and the
/// finite-element load puts it at A1's joint where a frame meets it, else
/// leaves it out and says NOT ON THE SAFE SIDE.
#[test]
fn a_typed_posts_moment_reaches_the_pylon() {
    let post = "length = \"1.5 m\"\nangle = \"180 deg\"\nweight = \"450 N\"\n\
        wind_area = \"0.3 m²\"\npost = true\ncantilever_load = \"8 kN\"\n";
    let text = type_02_with(post);
    let (line, loads) = typed_with(&text);
    let s1 = line.structure("T2").unwrap().string("S1").unwrap();
    assert!(s1.post && !s1.hinged && s1.cantilever_load == Some(8000.0));
    let typed = line_values(&loads, &line, "T2");
    // Every structure of type-02 has the post: by hand, the same ones.
    let of_type: Vec<&str> = line
        .structures
        .iter()
        .filter(|s| s.structure_type.as_deref() == Some("type-02"))
        .map(|s| s.id.as_str())
        .collect();
    assert!(of_type.len() >= 2, "{of_type:?}");
    let (hand_line, hand_loads) = with_posts_on(&of_type);
    let by_hand = line_values(&hand_loads, &hand_line, "T2");
    let moment = |v: &ohl_structure_loads::LineValues| {
        v.moments
            .iter()
            .find(|m| m.case == "wind" && m.point == "A1")
            .cloned()
            .expect("the post's moment sent")
    };
    let (m, h) = (moment(&typed), moment(&by_hand));
    let near =
        |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6 * (1.0 + a[k].abs()));
    assert!(near(m.from_transverse, h.from_transverse), "{m:?}\n{h:?}");
    assert!(near(m.from_longitudinal, h.from_longitudinal));
    assert!(near(m.from_vertical, h.from_vertical) && near(m.couple, h.couple));
    // The values at A1 as by hand, quantity by quantity.
    for v in by_hand
        .values
        .iter()
        .filter(|v| v.point.as_deref() == Some("A1"))
    {
        let t = typed
            .values
            .iter()
            .find(|t| {
                t.case == v.case && t.point == v.point && t.set == v.set && t.quantity == v.quantity
            })
            .unwrap_or_else(|| panic!("{v:?}"));
        assert!(
            (t.value - v.value).abs() < 1e-6 * (1.0 + v.value.abs()),
            "{t:?} {v:?}"
        );
    }
    // Into the structure: the case's factored moment, at A1's joint where
    // a frame meets it, else said.
    let structure = StructureType::parse(Path::new("type-02.ohls"), &text).unwrap();
    let recipes = StructureLoadCases::parse(CASE).unwrap().cases;
    let table = evaluate(&recipes, &structure, &typed);
    let row = table.case("post").find(|r| r.label == "A1").expect("A1");
    assert!(
        row.moment.iter().any(|x| x.abs() > 100.0),
        "{:?}",
        row.moment
    );
    let model = Model::load(&ex().join("Structures/type-02.ohls")).unwrap();
    let node = model.attachment_node("A1").unwrap();
    let at = model
        .point_load_with(
            "A1",
            [row.force[0], row.force[1], -row.force[2]],
            row.moment,
        )
        .unwrap();
    let fe = fe_loads(&model, &table, "post", 1.0).unwrap();
    let applied: Vec<_> = fe.nodal.iter().filter(|l| l.node == node).collect();
    if model.frame_at(node) {
        assert!(at.moment_applied && applied.iter().any(|l| l.moment != [0.0; 3]));
    } else {
        let note = at.note.expect("said");
        assert!(note.starts_with("NOT ON THE SAFE SIDE"), "{note}");
        assert!(applied.iter().all(|l| l.moment == [0.0; 3]));
    }
}

/// A **hinged** post given by the type, level outwards from A1 and braced
/// by two strings from points 1.5 m above A1, 1 m ahead and back (they
/// hold it in every direction; with a single brace it pivots: below): the
/// line sends forces at A1 and at the braces' points, no moment.
#[test]
fn a_typed_hinged_post_sends_forces_only() {
    let post = "length = \"1.5 m\"\nangle = \"90 deg\"\ndirection = \"90 deg\"\n\
        weight = \"300 N\"\npost = true\nhinged = true\n\n\
        [[point]]\nlabel = \"A1B\"\npoint = [\"6 m\", \"1 m\", \"31.5 m\"]\n\n\
        [[point]]\nlabel = \"A1C\"\npoint = [\"6 m\", \"-1 m\", \"31.5 m\"]\n\n\
        [[string]]\nlabel = \"B1\"\ntop = \"A1B\"\nwire = \"W1\"\nlength = \"2.345208 m\"\n\
        weight = \"200 N\"\n\n\
        [[string]]\nlabel = \"B2\"\ntop = \"A1C\"\nwire = \"W1\"\nlength = \"2.345208 m\"\n\
        weight = \"200 N\"\n";
    let (line, loads) = typed_with(&type_02_with(post));
    let t2 = line.structure("T2").unwrap();
    let s1 = t2.string("S1").unwrap();
    assert!(s1.post && s1.hinged);
    let w1 = t2.wire("W1").unwrap().position;
    let a1 = t2.point("A1").unwrap().position;
    assert!((w1[2] - a1[2]).abs() < 1e-3, "level: {w1:?} {a1:?}");
    let values = line_values(&loads, &line, "T2");
    assert!(
        values.moments.iter().all(|m| !m.point.starts_with("A1")),
        "{:?}",
        values.moments
    );
    for point in ["A1", "A1B", "A1C"] {
        assert!(
            values.values.iter().any(|v| v.case == "wind"
                && v.point.as_deref() == Some(point)
                && v.value.abs() > 1.0),
            "{point}: {:?}\n{:?}",
            loads
                .iter()
                .find(|c| c.case.name == "wind")
                .map(|c| (&c.failed, &c.missing, &c.notes)),
            w1
        );
    }
}

/// A hinged post given by the type braced by **one** string from a point
/// 1.5 m straight above A1 (the shape of OHL-Design's braced preset): the
/// pair turns freely about the vertical through their bases, and the
/// conductor clamped at its top holds it (decided 2026-11-15). The section
/// is solved in every case — before 2026-11-15 its rolling over the
/// sheaves did not settle and its loads were missing — each post (T2's
/// and T4's, both of type-02) swung along the line until the wires' pull
/// on its top has no part along its circle; the line sends forces at A1
/// and at the brace's point, no moment.
#[test]
fn a_typed_post_with_one_brace_pivots_and_sends_forces() {
    let post = "length = \"1.5 m\"\nangle = \"90 deg\"\ndirection = \"90 deg\"\n\
        weight = \"300 N\"\npost = true\nhinged = true\n\n\
        [[point]]\nlabel = \"A1B\"\npoint = [\"6 m\", \"0 m\", \"31.5 m\"]\n\n\
        [[string]]\nlabel = \"B1\"\ntop = \"A1B\"\nwire = \"W1\"\nlength = \"2.121320 m\"\n\
        weight = \"200 N\"\n";
    let (line, loads) = typed_with(&type_02_with(post));
    for c in &loads {
        assert!(
            c.failed.is_empty() && c.missing.is_empty(),
            "{}: {:?} {:?}",
            c.case.name,
            c.failed,
            c.missing
        );
        // Its frictionless hinge said, not on the safe side.
        let note = c
            .notes
            .iter()
            .find(|n| n.starts_with("hinged post S1 at T2 pivots"))
            .unwrap_or_else(|| panic!("{:?}", c.notes));
        assert!(note.contains("NOT ON THE SAFE SIDE"), "{note}");
    }
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let section = &line.sections[0];
    for w in &weather {
        let solved = ohl_line::solve::solve_line(&line, &library, w);
        let s = solved[0].as_ref().unwrap();
        for (k, p) in section.points.iter().enumerate() {
            let t = line.structure(&p.structure).unwrap();
            if t.structure_type.as_deref() != Some("type-02") {
                continue;
            }
            let a1 = t.point("A1").unwrap().position;
            let at = s.clamps[k];
            let r = [at[0] - a1[0], at[1] - a1[1]];
            let radius = (r[0] * r[0] + r[1] * r[1]).sqrt();
            // On its circle (but for the members' stretch).
            assert!(
                (radius - 1.5).abs() < 1e-3,
                "{} {}: {at:?}",
                w.name,
                p.structure
            );
            let tangent = [-r[1] / radius, r[0] / radius];
            let pull = s.pulls[k];
            let size = (pull[0] * pull[0] + pull[1] * pull[1] + pull[2] * pull[2]).sqrt();
            let along = pull[0] * tangent[0] + pull[1] * tangent[1];
            assert!(
                along.abs() < 1e-6 * size,
                "{} {}: {pull:?}",
                w.name,
                p.structure
            );
            let force = |label: &str| {
                s.strings[k]
                    .iter()
                    .find(|x| x.label == label)
                    .unwrap()
                    .force
            };
            assert!(force("S1") < 0.0 && force("B1") > 0.0, "{}", w.name);
        }
    }
    let values = line_values(&loads, &line, "T2");
    assert!(
        values.moments.iter().all(|m| !m.point.starts_with("A1")),
        "{:?}",
        values.moments
    );
    for point in ["A1", "A1B"] {
        assert!(
            values.values.iter().any(|v| v.case == "wind"
                && v.point.as_deref() == Some(point)
                && v.value.abs() > 1.0),
            "{point}"
        );
    }
}

/// A jumper passing through a post's clamp (2026-12-26): its force on the
/// post's top reaches the structure as the wire's of a section does — the
/// post's base point with the moment of its height, from the line's loads.
#[test]
fn a_jumper_through_a_post_sends_its_moment() {
    let types = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let cases = LoadCases::load(&ex().join("load-cases.ohllc")).unwrap();
    // The jumper at T3 cut to its free length, its middle lifted 1 m onto an
    // upright post on a point of its own.
    let still =
        ohl_weather::WeatherCase::still("still", ohl_core::units::Temperature::from_celsius(15.0));
    let solved: Vec<_> = ohl_line::solve::solve_line(&line, &library, &still)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let free =
        ohl_line::jumper::solve_one_jumper(&line, &library, &still, &solved, &line.jumpers[0])
            .unwrap();
    let low = free.points[free.points.len() / 2];
    let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    t3.points.push(ohl_line::StructurePoint {
        label: "AP".into(),
        position: [low[0], low[1], low[2] - 0.5],
        ..Default::default()
    });
    t3.wires.push(ohl_line::WirePoint {
        label: "WP".into(),
        position: [low[0], low[1], low[2] + 1.0],
        ..Default::default()
    });
    t3.strings.push(ohl_line::InsulatorString {
        label: "PJ".into(),
        top: "AP".into(),
        wire: "WP".into(),
        weight: 300.0,
        wind_area: 0.2,
        post: true,
        ..Default::default()
    });
    let j = &mut line.jumpers[0];
    j.sag = None;
    j.length = Some(free.unstressed_length);
    j.edit_supports(|c| c.push(ohl_line::JumperClamp::new("WP", 0.5)));
    line.validate().unwrap();
    let loads = ohl_loads::structure_loads(
        &line,
        &library,
        &weather,
        &cases.cases,
        &ohl_wirefe::default_fe_budget(),
    )
    .unwrap();
    let values = line_values(&loads, &line, "T3");
    let wind = loads.iter().find(|c| c.case.name == "wind").unwrap();
    let at: Vec<&ohl_loads::AttachmentLoad> = wind
        .loads
        .iter()
        .filter(|l| l.structure == "T3" && l.point == "AP")
        .collect();
    let top = at
        .iter()
        .find(|l| (l.lever[2] - 1.5).abs() < 1e-6)
        .expect("the jumper's force at the post's top");
    let down = values
        .values
        .iter()
        .find(|v| {
            v.case == "wind"
                && v.point.as_deref() == Some("AP")
                && v.set.is_none()
                && v.quantity == LineQuantity::Vertical
        })
        .expect("a vertical load at the post's base");
    assert!(top.local[2] > 20.0, "the jumper lies on it: {top:?}");
    assert!((down.value - 300.0 - top.local[2]).abs() < 1e-6, "{down:?}");
    // The moment: the top's horizontal force 1.5 m up, the post's own wind
    // half as high.
    let m = values
        .moments
        .iter()
        .find(|m| m.case == "wind" && m.point == "AP")
        .expect("the post's moment sent");
    let own = at
        .iter()
        .find(|l| (l.lever[2] - 0.75).abs() < 1e-6)
        .expect("the post's own load");
    for (k, by) in [(0, m.from_transverse), (1, m.from_longitudinal)] {
        let size = by.iter().map(|x| x * x).sum::<f64>().sqrt();
        let by_hand = (1.5 * top.local[k] + 0.75 * own.local[k]).abs();
        assert!((size - by_hand).abs() < 1e-3, "{k}: {size} {by_hand}");
    }
}
