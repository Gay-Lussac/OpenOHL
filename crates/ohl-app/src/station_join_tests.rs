// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of a structure put into a strung span joining its wires (O27.2)
//! on the synthetic line: S1 (set 1, 25 kN, span point L1 on its second
//! span) and S2 (set 11, clipped in) run T1–T2–T3–T4–T5 along `main`
//! (T2 at 310 m, T3 at 640 m on P2, T4 at about 940 m); T2 and T4 hang
//! the wires on suspension strings.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::app::App;
use crate::selection::Selection;
use crate::tests::{synthetic_project, synthetic_project_with};
use ohl_line::Stringing;

fn harness(model: Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// The window on copies of `id`, one at `station` on the alignment,
/// turned as `turn`.
fn copy_at(h: &mut Harness<'_, App>, id: &str, station: f64, turn: Turn) {
    let r = h.state_mut().ready().unwrap();
    r.station = None;
    r.use_tool_as(Tool::Station, Selection::Structure(id.into()), true);
    let w = r.station.as_mut().unwrap();
    w.mode = Mode::Copy;
    w.pick(&r.model, id);
    w.copies = Copies::One;
    w.station = station;
    w.offset = 0.0;
    w.turn = turn;
}

/// The window's joining as it stands.
fn joining(h: &mut Harness<'_, App>) -> Joining {
    let r = h.state_mut().ready().unwrap();
    let w = r.station.as_ref().unwrap();
    w.joining(&r.model, &w.plan(&r.model).unwrap())
}

fn structures(l: &Line, id: &str) -> Vec<(String, u32)> {
    l.sections
        .iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no section {id}"))
        .points
        .iter()
        .map(|p| (p.structure.clone(), p.set))
        .collect()
}

fn ids(list: &[(&str, u32)]) -> Vec<(String, u32)> {
    list.iter().map(|(a, b)| ((*a).to_owned(), *b)).collect()
}

/// A copy of a suspension structure put into a strung span: each section
/// through it matched by its set and clamped in, its ends and its rule
/// kept (a clipped one back in the blocks, said); the window says where
/// and how before Place; all one step. Unticked: nothing joined.
#[test]
fn a_suspension_structure_put_in_clamps_the_wires_in() {
    let mut h = harness(synthetic_project("station-join-suspension"));
    copy_at(&mut h, "T2", 150.0, Turn::Kept);
    let j = joining(&mut h);
    let (id, f) = &j.falls[0];
    assert_eq!(id, "T8");
    assert_eq!(f.span, Some(("T1".into(), "T2".into())));
    let how: Vec<(&str, u32, u32, bool)> = f
        .joints
        .iter()
        .map(|j| (j.section.as_str(), j.back, j.ahead, j.dead_end))
        .collect();
    assert_eq!(how, [("S1", 1, 1, false), ("S2", 11, 11, false)]);
    assert!(j.error.is_none(), "{:?}", j.error);
    assert!(
        j.joins
            .notes
            .iter()
            .any(|n| n.starts_with("S2 was clipped in")),
        "{:?}",
        j.joins.notes
    );
    h.run();
    h.get_by_label("Join the wires");
    h.get_by_label("T8 in the span T1–T2: S1 suspension at set 1, S2 suspension at set 11");
    h.get_by_label("Place the copy").click();
    h.run();
    let r = h.state_mut().ready().unwrap();
    assert!(r.station.is_none(), "{:?}", r.status);
    let l = r.model.stored_line().unwrap().clone();
    assert_eq!(
        structures(&l, "S1"),
        ids(&[
            ("T1", 1),
            ("T8", 1),
            ("T2", 1),
            ("T3", 1),
            ("T4", 1),
            ("T5", 1)
        ])
    );
    let s1 = l.sections.iter().find(|s| s.id == "S1").unwrap();
    assert!(matches!(
        s1.stringing,
        Stringing::Tension { horizontal_tension, .. } if horizontal_tension == 25_000.0
    ));
    assert_eq!(s1.span_points[0].span, 2, "L1 stays on T2–T3");
    let s2 = l.sections.iter().find(|s| s.id == "S2").unwrap();
    assert_eq!(s2.points.len(), 6);
    assert!(matches!(s2.stringing, Stringing::Tension { .. }), "{s2:?}");
    // Solved: the shown case has the new spans.
    assert_eq!(r.model.shape("S1", r.case).unwrap().spans.len(), 5);
    // One step back.
    assert!(r.perform(crate::edit::Action::Undo));
    let l = r.model.stored_line().unwrap();
    assert_eq!(structures(l, "S1").len(), 5);
    assert!(l.structure("T8").is_none());
    // Join the wires unticked: placed, the wires pass by.
    copy_at(&mut h, "T2", 150.0, Turn::Kept);
    let r = h.state_mut().ready().unwrap();
    let w = r.station.as_mut().unwrap();
    w.join = false;
    let (what, c) = w.command(&r.model).unwrap();
    assert!(!what.contains("joined"), "{what}");
    assert!(r.perform(crate::edit::Action::Command { what, command: c }));
    let l = r.model.stored_line().unwrap();
    assert!(l.structure("T8").is_some());
    assert_eq!(structures(l, "S1").len(), 5);
}

/// What blocks a join at a place is said and nothing is joined there: a
/// span point on the span (S1's L1 on T2–T3); beside the span (more than
/// 5 m off it) the place is not in it.
#[test]
fn what_blocks_a_join_is_said() {
    let mut h = harness(synthetic_project("station-join-refused"));
    copy_at(&mut h, "T2", 450.0, Turn::Kept);
    let j = joining(&mut h);
    let f = &j.falls[0].1;
    assert!(f.inside && f.joints.is_empty());
    let why = f.why.as_deref().unwrap();
    assert!(why.contains("span points on the span T2–T3 (L1)"), "{why}");
    h.run();
    h.get_by_label_contains("T8 in the span T2–T3: not joined — section S1 has span points");
    // Placed all the same: nothing joined.
    let r = h.state_mut().ready().unwrap();
    let (_, c) = r.station.as_ref().unwrap().command(&r.model).unwrap();
    assert!(matches!(c, Command::Put { .. }), "{c:?}");
    // 8 m beside: not in the span.
    let r = h.state_mut().ready().unwrap();
    r.station.as_mut().unwrap().station = 150.0;
    r.station.as_mut().unwrap().offset = 8.0;
    let j = joining(&mut h);
    assert!(!j.falls[0].1.inside, "{j:?}");
    assert!(j.joins.commands.is_empty());
}

/// A dead-end structure put into a strung span splits each section in
/// two there, each part keeping the section's cable, rule and settings;
/// the two parts solve to the tensions and sags of the same pair strung
/// by hand (nothing solved before kept for them).
#[test]
fn a_dead_end_structure_splits_the_sections_as_a_pair_strung_by_hand() {
    // T1's strings strain strings (a dead-end structure).
    let model = synthetic_project_with("station-join-dead-end", |l| {
        for s in &mut l.structures[0].strings {
            s.strain = true;
        }
    });
    let mut h = harness(model);
    let before = h.state_mut().ready().unwrap().model.line.clone();
    copy_at(&mut h, "T1", 800.0, Turn::Along);
    let j = joining(&mut h);
    let how: Vec<(&str, u32, bool)> = j.falls[0]
        .1
        .joints
        .iter()
        .map(|j| (j.section.as_str(), j.back, j.dead_end))
        .collect();
    assert_eq!(how, [("S1", 1, true), ("S2", 11, true)]);
    let words: Vec<String> = j
        .joins
        .sections
        .iter()
        .map(|(id, w)| format!("{id}: {w}"))
        .collect();
    assert_eq!(
        words[0],
        "S1: split in 2: S1 (T1 … T8), S4 (T8 … T5) (each with S1's cable, rule, weather and \
         settings)"
    );
    let (what, c) = {
        let r = h.state_mut().ready().unwrap();
        r.station.as_ref().unwrap().command(&r.model).unwrap()
    };
    assert!(what.contains("wires joined"), "{what}");
    let r = h.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Command { what, command: c }));
    let after = r.model.line.clone();
    assert_eq!(
        structures(&after, "S1"),
        ids(&[("T1", 1), ("T2", 1), ("T3", 1), ("T8", 1)])
    );
    assert_eq!(
        structures(&after, "S4"),
        ids(&[("T8", 1), ("T4", 1), ("T5", 1)])
    );
    assert_eq!(
        structures(&after, "S5"),
        ids(&[("T8", 11), ("T4", 11), ("T5", 11)])
    );
    // The same pair strung by hand.
    let mut hand = before.clone();
    hand.structures.push(after.structure("T8").unwrap().clone());
    let mut first = |id: &str, keep: usize| {
        let s = hand.sections.iter_mut().find(|s| s.id == id).unwrap();
        let mut ahead = s.clone();
        s.points.truncate(keep);
        s.points
            .push(ohl_line::SectionPoint::new("T8", s.points[0].set));
        ahead.points = std::iter::once(s.points.last().unwrap().clone())
            .chain(ahead.points[keep..].iter().cloned())
            .collect();
        ahead.span_points.clear();
        (s.clone(), ahead)
    };
    let (s1, mut s4) = first("S1", 3);
    let (mut s2, mut s5) = first("S2", 3);
    s4.id = "S4".into();
    s5.id = "S5".into();
    // S2 was clipped in: both parts at the tension it went back to.
    let back = after.sections.iter().find(|s| s.id == "S2").unwrap();
    s2.stringing = back.stringing.clone();
    s5.stringing = back.stringing.clone();
    for s in [s1, s2] {
        let k = hand.sections.iter().position(|x| x.id == s.id).unwrap();
        hand.sections[k] = s;
    }
    hand.sections.push(s4);
    hand.sections.push(s5);
    let case = r.model.cases[r.case].case.clone();
    let fresh = crate::model::Solved::new(&hand, &r.model.library, case);
    for id in ["S1", "S2", "S4", "S5"] {
        let a = r.model.shape(id, r.case).unwrap();
        let b = fresh.shapes.iter().find(|s| s.section == id).unwrap();
        assert_eq!(a.spans.len(), b.spans.len(), "{id}");
        for (x, y) in a.spans.iter().zip(&b.spans) {
            assert!(
                (x.horizontal_tension - y.horizontal_tension).abs() < 1e-3,
                "{id}: {} vs {}",
                x.horizontal_tension,
                y.horizontal_tension
            );
            assert!((x.sag - y.sag).abs() < 1e-6, "{id}: {} vs {}", x.sag, y.sag);
        }
    }
    // One step back: the sections as they were.
    assert!(r.perform(crate::edit::Action::Undo));
    let l = r.model.stored_line().unwrap();
    assert!(l.sections.iter().all(|s| s.id != "S4" && s.id != "S5"));
    assert_eq!(structures(l, "S1").len(), 5);
}

/// A tension structure with two dead-end wire points on each structure
/// point (back and ahead): the part behind ends at the one facing back,
/// the part ahead starts at the other, a jumper joins them; matched by
/// side and height (no set in common).
#[test]
fn two_dead_end_wire_points_take_the_two_sides_and_a_jumper_joins_them() {
    let model = synthetic_project_with("station-join-two-sides", |l| {
        let td: ohl_line::Structure = serde_json::from_value(serde_json::json!({
            "id": "TD",
            "position": [3000.0, -500.0, 500.0],
            "orientation_deg": -90.0,
            "points": [
                {"label": "A1", "position": [3000.0, -506.0, 530.0]},
                {"label": "A11", "position": [3000.0, -494.0, 530.0]}
            ],
            "wires": [
                {"label": "W21", "position": [2995.0, -506.0, 530.0], "set": 21},
                {"label": "W41", "position": [3005.0, -506.0, 530.0], "set": 41},
                {"label": "W31", "position": [2995.0, -494.0, 530.0], "set": 31},
                {"label": "W51", "position": [3005.0, -494.0, 530.0], "set": 51}
            ],
            "strings": [
                {"label": "S21", "top": "A1", "wire": "W21", "length": 5.0, "angle_deg": 90.0, "direction_deg": 180.0, "strain": true},
                {"label": "S41", "top": "A1", "wire": "W41", "length": 5.0, "angle_deg": 90.0, "strain": true},
                {"label": "S31", "top": "A11", "wire": "W31", "length": 5.0, "angle_deg": 90.0, "direction_deg": 180.0, "strain": true},
                {"label": "S51", "top": "A11", "wire": "W51", "length": 5.0, "angle_deg": 90.0, "strain": true}
            ]
        }))
        .unwrap();
        l.structures.push(td);
    });
    let mut h = harness(model);
    copy_at(&mut h, "TD", 800.0, Turn::Along);
    let j = joining(&mut h);
    assert!(j.error.is_none(), "{:?}", j.error);
    let how: Vec<(&str, u32, u32)> = j.falls[0]
        .1
        .joints
        .iter()
        .map(|j| (j.section.as_str(), j.back, j.ahead))
        .collect();
    assert_eq!(how, [("S1", 21, 41), ("S2", 31, 51)]);
    let (what, c) = {
        let r = h.state_mut().ready().unwrap();
        r.station.as_ref().unwrap().command(&r.model).unwrap()
    };
    let r = h.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Command { what, command: c }));
    let l = r.model.stored_line().unwrap();
    let t = l.structures.last().unwrap().id.clone();
    assert_eq!(structures(l, "S1").last().unwrap(), &(t.clone(), 21));
    assert_eq!(structures(l, "S4")[0], (t.clone(), 41));
    let jumpers: Vec<(String, String)> = l
        .jumpers
        .iter()
        .filter_map(|j| match (&j.from, &j.to) {
            (ohl_line::JumperEnd::Wire(a), ohl_line::JumperEnd::Wire(b)) if a.structure == t => {
                Some((format!("{}", a.set), format!("{}", b.set)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        jumpers,
        [("21".into(), "41".into()), ("31".into(), "51".into())]
    );
    // One conductor path through the jumper.
    let paths = ohl_line::electrical::conductor_paths(l);
    assert!(
        paths
            .iter()
            .any(|p| p.contains(&"S1".to_owned()) && p.contains(&"S4".to_owned())),
        "{paths:?}"
    );
}

/// Copies every so many metres into one strung section: every copy in
/// the span joined in order, all one step; the window lists each copy
/// and what the sections become.
#[test]
fn copies_every_so_many_metres_are_all_joined_in_one_step() {
    let mut h = harness(synthetic_project("station-join-copies"));
    {
        let r = h.state_mut().ready().unwrap();
        r.use_tool_as(Tool::Station, Selection::Structure("T2".into()), true);
        let w = r.station.as_mut().unwrap();
        w.mode = Mode::Copy;
        w.pick(&r.model, "T2");
        w.copies = Copies::Every;
        w.from = 50.0;
        w.to = 290.0;
        w.every = 100.0;
        w.turn = Turn::Kept;
    }
    h.run();
    h.get_by_label("3 of 3 places in a strung span");
    h.get_by_label(
        "0+050.0 · T8 in the span T1–T2: S1 suspension at set 1, S2 suspension at set 11",
    );
    h.get_by_label_contains("S1: 3 structures clamped in, 7 spans now");
    h.get_by_label("Place 3 copies").click();
    h.run();
    let r = h.state_mut().ready().unwrap();
    assert!(r.station.is_none(), "{:?}", r.status);
    let l = r.model.stored_line().unwrap();
    assert_eq!(
        structures(l, "S1")[..5],
        ids(&[("T1", 1), ("T8", 1), ("T9", 1), ("T10", 1), ("T2", 1)])
    );
    assert!(r.perform(crate::edit::Action::Undo));
    let l = r.model.stored_line().unwrap();
    assert_eq!(structures(l, "S1").len(), 5);
    assert!(l.structure("T8").is_none());
}

/// Move by station: a structure strung nowhere moved into a strung span
/// is joined there; one strung already stays in its sections (said:
/// taking it out is not built).
#[test]
fn a_structure_moved_into_a_strung_span_joins_it_one_strung_stays() {
    let model = synthetic_project_with("station-join-move", |l| {
        let mut x = l.structures[1].moved_to([150.0, 60.0, 500.0]);
        x.id = "TX".into();
        l.structures.push(x);
    });
    let mut h = harness(model);
    {
        let r = h.state_mut().ready().unwrap();
        r.use_tool_as(Tool::Station, Selection::Structure("TX".into()), true);
        let w = r.station.as_mut().unwrap();
        assert_eq!(w.mode, Mode::Move);
        w.station = 150.0;
        w.offset = 0.0;
    }
    let j = joining(&mut h);
    assert!(j.strung.is_empty());
    assert_eq!(j.falls[0].1.joints.len(), 2, "{j:?}");
    let r = h.state_mut().ready().unwrap();
    let (what, c) = r.station.as_ref().unwrap().command(&r.model).unwrap();
    assert!(r.perform(crate::edit::Action::Command { what, command: c }));
    let l = r.model.stored_line().unwrap();
    assert_eq!(structures(l, "S1")[1], ("TX".to_owned(), 1));
    // T2 is strung: moved, it stays in its sections.
    r.station = None;
    r.use_tool_as(Tool::Station, Selection::Structure("T2".into()), true);
    r.station.as_mut().unwrap().station = 400.0;
    let j = joining(&mut h);
    assert_eq!(j.strung, ["S1", "S2"]);
    assert!(j.joins.commands.is_empty());
    h.run();
    h.get_by_label_contains("It is strung (S1, S2): moved, it stays in its sections.");
}
