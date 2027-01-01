// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The equipment in the internal clearances, by hand calculation. The
//! pieces and the rule are INVENTED.

use std::path::{Path, PathBuf};

use ohl_core::units::{Stress, Temperature};
use ohl_line::solve::SectionShape;
use ohl_structures::LibraryItem as _;
use ohl_weather::WeatherCase;

use super::*;
use crate::internal::{InternalReport, InternalRow, InternalRule, Part, SolvedCase, check};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The example line, its T2 of a type "T" with `pieces`: a joint J 5 m to
/// the right, 10 m ahead and 15 m up, and an extension of 3 m. T2 stands at
/// (310, 0, 505), its right towards −y, ahead of it +x.
fn line(pieces: &str) -> (Line, StructureLibrary) {
    let file = root().join("examples/synthetic-line/synthetic-line.ohl.json");
    let mut line = Line::load(&file).unwrap();
    let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
    assert_eq!(
        (s.position, s.orientation_deg),
        ([310.0, 0.0, 505.0], -90.0)
    );
    s.structure_type = Some("T".into());
    let text = format!(
        "format = \"ohl-structure\"\nversion = 44\nid = \"T\"\nname = \"t\"\nkind = \"lattice\"\n\
         [[node]]\nid = \"J\"\npoint = [\"5 m\", \"10 m\", \"15 m\"]\n\
         [[extension]]\nname = \"+3\"\ndz = \"3 m\"\n{pieces}"
    );
    let path = PathBuf::from("t.ohls");
    let mut types = StructureLibrary::default();
    let t = StructureType::parse(&path, &text).unwrap();
    types.insert(&path, t).unwrap();
    (line, types)
}

/// T2 with one member, far above the wires.
fn bodies() -> Vec<StructureBody> {
    vec![StructureBody {
        structure: "T2".into(),
        members: vec![BodyMember {
            id: Some("far".into()),
            line: vec![[310.0, 0.0, 600.0], [310.0, 0.0, 625.0]],
            solid: vec![[
                [310.0, 0.0, 600.0],
                [310.0, 0.5, 600.0],
                [310.0, 0.0, 625.0],
            ]],
        }],
        equipment: Vec::new(),
    }]
}

fn solved(line: &Line, case: &WeatherCase) -> Vec<SectionShape> {
    let library = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    (ohl_line::solve::solve_line(line, &library, case).into_iter())
        .map(Result::unwrap)
        .collect()
}

/// The check of `line` with the equipment of `types` in the wires `shapes`.
fn run(line: &Line, types: &StructureLibrary, shapes: &[SectionShape]) -> InternalReport {
    let mut bodies = bodies();
    let notes = place(&mut bodies, line, types);
    let rule = InternalRule {
        distance: crate::rules::Requirement::Fixed(2.5),
        ..InternalRule::blank("invented")
    };
    let case = SolvedCase {
        name: "case",
        wind: false,
        sections: shapes,
        jumpers: &[],
        sets: None,
    };
    let budget = ohl_core::budget::Budget::new().max_iterations(1000);
    let mut r = check(
        line,
        &[case],
        &bodies,
        &[],
        &[rule],
        &Default::default(),
        &budget,
    )
    .unwrap();
    r.notes.splice(0..0, notes);
    // The report's views draw the piece, marked where it is the nearest.
    for v in crate::internal_view::views(&r, &[case], &bodies) {
        assert!(
            !v.row.equipment || v.members.iter().any(|m| m.1),
            "{:?}",
            v.row
        );
    }
    r
}

/// The row of S1's span from T2 to T3.
fn of_span(r: &InternalReport) -> InternalRow {
    let part = Part::Conductor {
        section: "S1".into(),
        span: 1,
    };
    r.rows.iter().find(|x| x.part == part).unwrap().clone()
}

/// S1's span from T2 to T3 made a straight wire 6 m to the right of T2 and
/// 15 m above its feet, `aside` m nearer to it 30 m ahead: the distance to
/// what is nearest, with what the check takes off for the wire's size put
/// back.
fn beside(line: &Line, types: &StructureLibrary, aside: f64) -> (f64, InternalRow, InternalReport) {
    let case = WeatherCase::still("case", Temperature::from_celsius(10.0));
    let mut shapes = solved(line, &case);
    let s1 = shapes.iter_mut().find(|s| s.section == "S1").unwrap();
    s1.spans[1].points = vec![[310.0, -6.0, 520.0], [340.0, -6.0 + aside, 520.0]];
    let off = s1.spans[1].surface_radius + s1.spans[1].polyline_error;
    let r = run(line, types, &shapes);
    let row = of_span(&r);
    (row.distance + off, row, r)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

/// 3 m to the right, 10 m ahead, 15 m up; 2 m wide, 4 m long, 2 m high.
const BOX: &str = "[[equipment]]\nlabel = \"Antenna\"\nat = [\"3 m\", \"10 m\", \"15 m\"]\n\
                   size = [\"2 m\", \"4 m\", \"2 m\"]\n";

/// The wire at rest: 6 m to the right, the box's side at 4 m: 2 m.
#[test]
fn a_box_beside_a_wire_at_rest() {
    let (line, types) = line(BOX);
    let (d, row, r) = beside(&line, &types, 0.0);
    near(d, 2.0);
    assert_eq!(row.against(), "equipment Antenna");
    assert!(row.equipment && row.to_surface && !row.pass());
    // On the box's side, y = −4, between 318 and 322 along the line.
    near(row.on_member[1], -4.0);
    assert!((318.0..=322.0).contains(&row.on_member[0]), "{row:?}");
    // Its name in the CSV; what is not known of it said once.
    let csv = r.csv(&[InternalRule::blank("invented")]);
    assert!(csv.contains(",T2,S1 span 2,equipment Antenna,"), "{csv}");
    let said: Vec<&String> = r.notes.iter().filter(|n| n.contains("equipment")).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with(
            "NOT ON THE SAFE SIDE: the equipment on 1 structure(s) is measured to as earthed \
             solids, as the members are: type T (Antenna) on T2. Left out: "
        ) && said[0].contains("Why it can be unsafe: ")
            && said[0].contains("To make it safe: "),
        "{said:?}"
    );
    // The members' own notes do not count it.
    assert!(
        !r.notes
            .iter()
            .any(|n| n.contains("members measured to their"))
    );
}

/// The box turns with the structure: a quarter turn puts it 8 to 12 m to the
/// left of the line, 14 m from the wire; at 30° its nearest corner is
/// 4 − 2√3 m to the left, 10 − 2√3 m from the wire.
#[test]
fn a_box_on_a_structure_turned() {
    let (mut line, types) = line(BOX);
    for (turned, d) in [(0.0, 14.0), (-60.0, 10.0 - 12f64.sqrt())] {
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        s.orientation_deg = turned;
        let (found, row, _) = beside(&line, &types, 0.0);
        near(found, d);
        near(row.on_member[1], d - 6.0);
        assert!(row.equipment);
    }
}

/// On the extension the box is 3 m higher: its lower face 2 m above the
/// wire and its side 2 m beside it, √8 m.
#[test]
fn a_box_on_an_extension() {
    let (mut line, types) = line(BOX);
    let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
    s.extension = Some("+3".into());
    let (d, row, _) = beside(&line, &types, 0.0);
    near(d, 8f64.sqrt());
    near(row.on_member[2], 505.0 + 17.0);
}

/// The wire swung towards the box, 1.2 m nearer 30 m ahead: 1.52 m beside
/// the box's far corner, 12 m ahead, square to a wire 1 in 25 aslant.
#[test]
fn a_wire_swung_towards_a_box() {
    let (line, types) = line(BOX);
    let (d, row, _) = beside(&line, &types, 1.2);
    near(d, (2.0 - 0.04 * 12.0) / (1.0f64 + 0.04 * 0.04).sqrt());
    near(row.on_member[0], 322.0);
}

/// The wires as solved, at rest and in a wind that blows one of them towards
/// the box between them: the check gives the distance found by looking at
/// the wire every few millimetres.
#[test]
fn the_solved_wires_against_a_box() {
    let (line, types) = line(
        "[[equipment]]\nat = [\"0 m\", \"8 m\", \"25 m\"]\nsize = [\"6 m\", \"2 m\", \"4 m\"]\n",
    );
    let mut least = Vec::new();
    for wind in [0.0, 700.0] {
        let mut case = WeatherCase::still("case", Temperature::from_celsius(10.0));
        case.wind_pressure = Stress::from_si(wind);
        let shapes = solved(&line, &case);
        let r = run(&line, &types, &shapes);
        let mut nearest = f64::INFINITY;
        for shape in shapes.iter().filter(|s| s.section != "S3") {
            let span = &shape.spans[1];
            let mut by_hand = f64::INFINITY;
            for w in span.points.windows(2) {
                for k in 0..=2000 {
                    let p =
                        [0, 1, 2].map(|i| w[0][i] + (w[1][i] - w[0][i]) * f64::from(k) / 2000.0);
                    // In the box's own axes: right −y, ahead x.
                    let q = [-p[1], p[0] - 310.0 - 8.0, p[2] - 505.0 - 25.0];
                    let out = [q[0].abs() - 3.0, q[1].abs() - 1.0, q[2].abs() - 2.0];
                    let d = out.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
                    by_hand = by_hand.min(d);
                }
            }
            let part = Part::Conductor {
                section: shape.section.clone(),
                span: 1,
            };
            let row = r.rows.iter().find(|x| x.part == part).unwrap();
            let d = row.distance + span.surface_radius + span.polyline_error;
            assert!(
                (d - by_hand).abs() < 1e-4,
                "{}: {d} {by_hand}",
                shape.section
            );
            assert_eq!(row.against(), "equipment 1");
            nearest = nearest.min(d);
        }
        least.push(nearest);
    }
    assert!(least[1] < least[0] - 0.1, "blown nearer: {least:?}");
}

/// Without a size: to its middle, 3 m; with its joint 5 m to the right, to
/// the rod that ends there, 1 m. To a centre line, and said.
#[test]
fn a_piece_without_a_size() {
    let at = "at = [\"3 m\", \"10 m\", \"15 m\"]\n";
    for (joint, d) in [("", 3.0), ("joint = \"J\"\n", 1.0)] {
        let (line, types) = line(&format!("[[equipment]]\nlabel = \"Switch\"\n{at}{joint}"));
        let (found, row, r) = beside(&line, &types, 0.0);
        near(found, d);
        assert_eq!(row.against(), "equipment Switch");
        assert!(row.equipment && !row.to_surface);
        let said = "NOT ON THE SAFE SIDE: equipment without a size on 1 structure(s): type T \
                    (Switch) on T2. ";
        assert!(r.notes.iter().any(|n| n.starts_with(said)), "{:?}", r.notes);
        assert!(
            !r.notes
                .iter()
                .any(|n| n.contains("whose place is not known"))
        );
    }
    // With a size too the rod is measured to: it can be nearer than the box.
    let (line, types) = line(&format!("{BOX}joint = \"J\"\n"));
    let (found, row, _) = beside(&line, &types, 0.0);
    near(found, 1.0);
    assert!(!row.to_surface);
}

/// At a joint that is not the type's own: its place is not known, so it is
/// not checked and named; the piece beside it is measured to.
#[test]
fn a_piece_whose_place_is_not_known() {
    let (line, types) = line(&format!(
        "[[equipment]]\nlabel = \"Lamp\"\njoint = \"K\"\n{BOX}"
    ));
    let (found, _, r) = beside(&line, &types, 0.0);
    near(found, 2.0);
    let said = "NOT CHECKED, NOT ON THE SAFE SIDE: equipment on 1 structure(s) whose place is not \
                known: type T (Lamp) on T2. ";
    assert!(r.notes[0].starts_with(said), "{:?}", r.notes);
    // Counted with what is not checked: the result is never green.
    assert_eq!(crate::not_checked::left_out(&r.notes[..1]), 1);
    assert!(!r.notes[1].contains("Lamp") && r.notes[1].contains("(Antenna) on T2"));
}

/// A box farther out than the reach along the wire: said with the members.
#[test]
fn a_box_beyond_the_reach() {
    let (near_by, types) = line(BOX);
    let (_, _, r) = beside(&near_by, &types, 0.0);
    assert!(!r.notes.iter().any(|n| n.contains("the reach of")));
    let piece = BOX.replace("10 m", "40 m");
    let (line, types) = line(&piece);
    let (_, _, r) = beside(&line, &types, 0.0);
    assert!(
        r.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: T2: members or equipment up to ")),
        "{:?}",
        r.notes
    );
}

/// On a pole the rod goes to its axis, at the height of the middle.
#[test]
fn a_piece_on_a_pole() {
    let dir = root().join("examples/tutorial-structures/tutorial-pole.ohls");
    let text = std::fs::read_to_string(&dir).unwrap();
    let mut t = StructureType::parse(&dir, &text).unwrap();
    assert!(t.pole.is_some());
    let boxed = line(BOX).1;
    t.equipment = boxed.get("T").unwrap().equipment.clone();
    let of = OfType::of(&t);
    assert_eq!(of.parts.len(), 2);
    assert_eq!(of.parts[0].solid.len(), 12);
    assert_eq!(of.parts[1].line, [[0.0, 0.0, 15.0], [3.0, 10.0, 15.0]]);
}

/// Without equipment, or on a structure without a body, nothing is placed
/// and nothing said; many structures are counted.
#[test]
fn nothing_where_there_is_none() {
    let (l, types) = line("");
    let mut b = bodies();
    assert_eq!(place(&mut b, &l, &types), Vec::<String>::new());
    assert_eq!(b, bodies());
    let (mut l, types) = line(BOX);
    let mut b = bodies();
    b[0].members.clear();
    assert_eq!(place(&mut b, &l, &types), Vec::<String>::new());
    let first = l.structure("T2").unwrap().clone();
    let mut many = Vec::new();
    l.structures = (1..=25)
        .map(|k| {
            let mut s = first.clone();
            s.id = format!("P{k}");
            let mut b = bodies().remove(0);
            b.structure.clone_from(&s.id);
            many.push(b);
            s
        })
        .collect();
    let said = place(&mut many, &l, &types);
    assert_eq!(said.len(), 1);
    assert!(
        said[0].contains("on 25 structure(s)")
            && said[0].contains("on P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, … and 15 more. Left"),
        "{said:?}"
    );
}

/// What two pieces on every structure cost: the example's circuit laid out
/// again and again, every structure the example's lattice tower of 178
/// members with their profiles.
///
/// ```text
/// cargo test --release -p ohl-clearance equipment_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn equipment_benchmark() {
    use std::time::Instant;
    let file = root().join("examples/synthetic-line/synthetic-line.ohl.json");
    let base = Line::load(&file).unwrap();
    let still = WeatherCase::still("case", Temperature::from_celsius(10.0));
    let of_base = solved(&base, &still);
    let (section, shape) = (&base.sections[0], &of_base[0]);
    let path = root().join("examples/synthetic-line/Structures/type-02.ohls");
    let text = std::fs::read_to_string(&path).unwrap();
    let version = text.lines().find(|l| l.starts_with("version = ")).unwrap();
    let text = text.replacen(version, "version = 44", 1);
    let sections = ohl_sections::SectionLibrary::load(&root().join("libraries/sections")).unwrap();
    let switch = "[[equipment]]\nlabel = \"Switch\"\nat = [\"0 m\", \"2.5 m\", \"8 m\"]\n";
    for n in [500, 2_000, 4_000] {
        let mut line = base.clone();
        line.structures.clear();
        line.sections.clear();
        line.jumpers.clear();
        let mut shapes = Vec::new();
        for g in 0..n / 5 {
            let aside = 1000.0 * f64::from(g);
            let mut sh = shape.clone();
            let mut se = section.clone();
            for p in &mut se.points {
                let mut s = base.structure(&p.structure).unwrap().clone();
                s.id = format!("{}-{g}", s.id);
                s.position[1] += aside;
                s.structure_type = Some("type-02".into());
                p.structure.clone_from(&s.id);
                line.structures.push(s);
            }
            se.id = format!("{}-{g}", se.id);
            sh.section.clone_from(&se.id);
            for p in sh.spans.iter_mut().flat_map(|s| &mut s.points) {
                p[1] += aside;
            }
            line.sections.push(se);
            shapes.push(sh);
        }
        for more in [String::new(), format!("{BOX}{switch}")] {
            let mut types = StructureLibrary::default();
            let t = StructureType::parse(&path, &format!("{text}\n{more}")).unwrap();
            types.insert(&path, t).unwrap();
            let made = ohl_structures_fe::drawn::Bodies::load(&types, &sections);
            let mut took = Vec::new();
            for _ in 0..5 {
                let from = Instant::now();
                let mut bodies = crate::internal::structure_bodies(&line, &made);
                let placed = from.elapsed();
                place(&mut bodies, &line, &types);
                let equipped = from.elapsed() - placed;
                let case = SolvedCase {
                    name: "case",
                    wind: false,
                    sections: &shapes,
                    jumpers: &[],
                    sets: None,
                };
                let rule = InternalRule::blank("invented");
                let budget = ohl_core::budget::Budget::new().max_iterations(1_000_000);
                let from = Instant::now();
                let r = check(
                    &line,
                    &[case],
                    &bodies,
                    &[],
                    &[rule],
                    &Default::default(),
                    &budget,
                );
                assert!(!r.unwrap().rows.is_empty());
                took.push((from.elapsed(), placed, equipped));
            }
            took.sort();
            let (checked, placed, equipped) = took[2];
            eprintln!(
                "{n} structures, equipment {:<5}: bodies {placed:.1?}, equipment {equipped:.1?}, \
                 check {checked:.1?} (median of 5)",
                !more.is_empty()
            );
        }
    }
}
