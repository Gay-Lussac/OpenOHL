// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of Place by station on the synthetic line: alignment `main` runs
//! east from P1 (0, 0) to P2 (640, 0) under T3, then to P3 (1250.6,
//! 107.7); T1 stands at station 0 (not tied), T2 at 310.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::app::App;
use crate::selection::Selection;
use crate::tests::{synthetic_project, synthetic_project_with};

fn main_view(model: &Model) -> AlignmentView {
    model
        .alignment_views()
        .iter()
        .find(|v| v.id == "main")
        .unwrap()
        .clone()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// A station and an offset: the plan point, right of ahead positive; the
/// orientation along the alignment (its right square to it), at an angle
/// point on the bisector; an alignment point within 5 cm with no offset
/// is the point itself.
#[test]
fn a_place_is_its_station_and_offset_on_the_alignment() {
    let model = synthetic_project("station-place-geometry");
    let v = main_view(&model);
    let p = place_at(&model, &v, 150.0, 0.0, Turn::Along, 0.0);
    assert!(
        close(p.position[0], 150.0) && close(p.position[1], 0.0),
        "{p:?}"
    );
    assert!(close(p.orientation_deg, -90.0), "{p:?}");
    assert_eq!((p.point.clone(), p.angle_point), (None, false));
    // Right of an alignment running east is south.
    let p = place_at(&model, &v, 150.0, 10.0, Turn::Along, 0.0);
    assert!(close(p.position[1], -10.0), "{p:?}");
    let p = place_at(&model, &v, 150.0, -10.0, Turn::Given, 12.5);
    assert!(
        close(p.position[1], 10.0) && p.orientation_deg == 12.5,
        "{p:?}"
    );
    // At P2 (under T3): the point, on the bisector of the line angle.
    let p = place_at(&model, &v, 640.03, 0.0, Turn::Along, 0.0);
    assert_eq!(p.point, Some(("P2".into(), 1, Some("T3".into()))));
    assert!(p.angle_point && close(p.station, 640.0), "{p:?}");
    let ahead2 = (107.6618701534968f64).atan2(610.580806867569);
    let bisector = (0.5 * ahead2).to_degrees() - 90.0;
    assert!((p.orientation_deg - bisector).abs() < 1e-9, "{p:?}");
    // With an offset: beside it, not on it.
    let p = place_at(&model, &v, 640.03, 2.0, Turn::Along, 0.0);
    assert_eq!(p.point, None);
    // Kept within the alignment.
    let p = place_at(&model, &v, -50.0, 0.0, Turn::Along, 0.0);
    assert!(close(p.station, 0.0), "{p:?}");
    // No ground in this project: the alignment's height there.
    assert!(!p.on_ground);
}

/// The cursor snaps: onto the alignment within 5 m, the station to the
/// step, an alignment point within 2 m; farther off the offset to the
/// step too; the words under it say where.
#[test]
fn the_cursor_snaps_to_the_alignment() {
    let model = synthetic_project("station-place-snap");
    let v = main_view(&model);
    let h = snap(&model, &v, [152.4, 3.0, 0.0], 1.0);
    assert_eq!((h.station, h.offset), (152.0, 0.0));
    assert!(
        h.text.contains("0+152.0") && h.text.contains("on the alignment"),
        "{}",
        h.text
    );
    let h = snap(&model, &v, [152.4, -12.3, 0.0], 1.0);
    assert_eq!((h.station, h.offset), (152.0, 12.0));
    assert!(h.text.contains("12.00 m right"), "{}", h.text);
    let h = snap(&model, &v, [152.4, 7.6, 0.0], 5.0);
    assert_eq!((h.station, h.offset), (150.0, -10.0));
    assert!(h.text.contains("10.00 m left"), "{}", h.text);
    let h = snap(&model, &v, [638.6, 1.0, 0.0], 1.0);
    assert_eq!(h.station, 640.0);
    assert!(h.text.contains("point P2"), "{}", h.text);
    // The nearest alignment of a point beside the branch.
    let views = model.alignment_views();
    assert_eq!(nearest(&views, [655.0, 400.0, 0.0]).unwrap().id, "branch");
    assert_eq!(nearest(&views, [300.0, 20.0, 0.0]).unwrap().id, "main");
}

/// The stations typed and shown are the alignment's (its start station):
/// what is kept is the distance from its first point.
#[test]
fn stations_are_as_shown_along_the_alignment() {
    let model = synthetic_project_with("station-place-start", |l| {
        l.alignments
            .iter_mut()
            .find(|a| a.id == "main")
            .unwrap()
            .start_station = 12_000.0;
    });
    let v = main_view(&model);
    let h = snap(&model, &v, [152.4, 3.0, 0.0], 1.0);
    assert_eq!(h.station, 152.0);
    assert!(h.text.contains("12+152.0"), "{}", h.text);
    let mut w = StationWindow::new(&model, Some(&h));
    assert_eq!((w.alignment.as_str(), w.station), ("main", 152.0));
    w.station = crate::stations::typed(&v.stationing, 12_400.0, 1250.0).unwrap();
    let (what, _) = w.command(&model).unwrap();
    assert!(what.contains("12+400.0"), "{what}");
}

/// Place: one structure at the station, one undo step; on a free
/// alignment point it is tied to it; where a structure stands it is
/// refused, saying which.
#[test]
fn place_adds_one_structure_in_one_step() {
    // T1 off P1 (not tied to it): the point free.
    let model = synthetic_project_with("station-place-new", |l| {
        l.structures[0].position[0] = -30.0;
    });
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let n = {
        let r = harness.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Station);
        r.use_tool(crate::selection::Use {
            target: Selection::None,
            at: Some([201.3, -0.8, 0.0]),
            on: None,
        });
        assert_eq!(r.station.as_ref().map(|w| w.station), Some(201.0));
        r.model.line.structures.len()
    };
    harness.run();
    harness.get_by_label("Place").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.station.is_none(), "{:?}", r.status);
        let l = &r.model.line;
        assert_eq!(l.structures.len(), n + 1);
        let s = l.structures.last().unwrap();
        assert_eq!(s.id, "T8");
        assert!(close(s.position[0], 201.0) && close(s.position[1], 0.0));
        assert!(close(s.orientation_deg, -90.0));
        // One step back.
        assert!(r.perform(crate::edit::Action::Undo));
        assert_eq!(r.model.line.structures.len(), n);
    }
    // At station 0: on P1 (free), tied to it.
    {
        let r = harness.state_mut().ready().unwrap();
        r.use_tool(crate::selection::Use {
            target: Selection::None,
            at: Some([0.6, 0.3, 0.0]),
            on: None,
        });
        let w = r.station.as_ref().unwrap();
        assert_eq!(w.station, 0.0);
        let (what, c) = w.command(&r.model).unwrap();
        assert!(what.contains("on alignment point P1"), "{what}");
        assert!(matches!(c, Command::Batch { .. }));
    }
    // Where T2 stands: refused.
    {
        let r = harness.state_mut().ready().unwrap();
        r.station.as_mut().unwrap().station = 310.4;
        let e = r.station.as_ref().unwrap().command(&r.model).unwrap_err();
        assert!(e.contains("T2 stands there"), "{e}");
    }
    harness.run();
    // Escape closes it, nothing changes; the tool stays held.
    harness.key_press(egui::Key::Escape);
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.station.is_none());
    assert_eq!(r.hotbar.tool(), Tool::Station);
    assert_eq!(r.model.line.structures.len(), n);
}

/// While the tool is held, the 3D view shows the cursor snapped to the
/// alignment and its station; what Place would add is drawn where it
/// goes; another tool closes the window.
#[test]
fn the_view_shows_the_snapped_cursor_and_what_would_be_placed() {
    let model = synthetic_project("station-place-hover");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Station);
        r.measure_hover = Some(crate::selection::Use {
            target: Selection::None,
            at: Some([400.2, 1.0, 0.0]),
            on: None,
        });
    }
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let (at, text) = r.view3d.station_hover.clone().expect("the cursor snapped");
        assert!(close(at[0], 400.0) && close(at[1], 0.0), "{at:?}");
        assert!(text.contains("main st. 0+400.0"), "{text}");
        r.use_tool(crate::selection::Use {
            target: Selection::None,
            at: Some([400.2, 1.0, 0.0]),
            on: None,
        });
    }
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let g = &r.view3d.ghost;
        assert_eq!(g.points.len(), 1);
        assert!(close(g.points[0][0], 400.0), "{g:?}");
        assert!(!g.lines.is_empty());
        r.hotbar.hold(Tool::Select);
    }
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.station.is_none() && r.view3d.station_hover.is_none());
    assert!(r.view3d.ghost.is_empty());
}

/// Move by station: a structure clicked with the tool (or Move by
/// station… on its menu) opens the window on it, at its own station and
/// offset; moved along the alignment its points and wire points go with
/// it, as one step; one tied to an alignment point is untied, the point
/// and the alignment staying where they are; onto another structure it
/// is refused.
#[test]
fn move_by_station_moves_a_structure_along_the_alignment() {
    let model = synthetic_project("station-place-move");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (wires, n) = {
        let r = harness.state_mut().ready().unwrap();
        r.use_tool_as(Tool::Station, Selection::Structure("T2".into()), true);
        let w = r.station.as_ref().expect("the window open");
        assert_eq!(w.mode, Mode::Move);
        assert_eq!(w.title(), "Move T2 by station");
        assert!(close(w.station, 310.0) && close(w.offset, 0.0), "{w:?}");
        let s = r.model.stored_line().unwrap().structure("T2").unwrap();
        let wires: Vec<[f64; 3]> = s.wires.iter().map(|w| w.position).collect();
        (wires, r.model.line.structures.len())
    };
    harness.run();
    harness.get_by_label("Move T2");
    {
        let r = harness.state_mut().ready().unwrap();
        r.station.as_mut().unwrap().station = 400.0;
        r.station.as_mut().unwrap().turn = Turn::Kept;
    }
    harness.run();
    harness.get_by_label("Move").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.station.is_none(), "{:?}", r.status);
        let l = r.model.stored_line().unwrap();
        let s = l.structure("T2").unwrap();
        assert!(
            close(s.position[0], 400.0) && close(s.position[1], 0.0),
            "{s:?}"
        );
        assert!(close(s.orientation_deg, -90.0));
        assert!(!wires.is_empty());
        for (w, before) in s.wires.iter().zip(&wires) {
            assert!(close(w.position[0], before[0] + 90.0), "{w:?}");
        }
        assert_eq!(r.model.line.structures.len(), n);
        assert!(r.perform(crate::edit::Action::Undo));
        let s = r.model.stored_line().unwrap().structure("T2").unwrap();
        assert!(close(s.position[0], 310.0));
    }
    // T3 stands on P2 (tied): moved off it, untied; P2 stays.
    {
        let r = harness.state_mut().ready().unwrap();
        r.station = None;
        r.use_tool_as(Tool::Station, Selection::Structure("T3".into()), true);
        let w = r.station.as_mut().unwrap();
        assert!(close(w.station, 640.0), "{w:?}");
        w.station = 700.0;
        assert_eq!(w.untied(&r.model).as_deref(), Some("P2"));
        let (what, c) = w.command(&r.model).unwrap();
        assert!(what.contains("untied from alignment point P2"), "{what}");
        assert!(r.perform(crate::edit::Action::Command { what, command: c }));
        let l = r.model.stored_line().unwrap();
        let p2 = l.alignment_point("P2").unwrap();
        assert_eq!(p2.structure, None);
        assert_eq!([p2.position[0], p2.position[1]], [640.0, 0.0]);
        let t3 = l.structure("T3").unwrap();
        assert!(
            close((t3.position[0] - 640.0).hypot(t3.position[1]), 60.0) && t3.position[1] > 0.0,
            "{t3:?}"
        );
        // One step back: on P2 again, tied.
        assert!(r.perform(crate::edit::Action::Undo));
        let l = r.model.stored_line().unwrap();
        assert_eq!(
            l.alignment_point("P2").unwrap().structure.as_deref(),
            Some("T3")
        );
    }
    // Onto T1: refused.
    let r = harness.state_mut().ready().unwrap();
    r.station.as_mut().unwrap().station = 0.0;
    let e = r.station.as_ref().unwrap().command(&r.model).unwrap_err();
    assert!(e.contains("T1 stands there"), "{e}");
}

/// Copies: of a structure clicked, one at a station or every so many
/// metres from one station to another; a station where a structure
/// stands left out (said); the copies' points, strings and wire points
/// as the original's in its own axes (turned with it); new ids after the
/// line's last; all of them one step; more than 200 asked first; more
/// than 5 000 refused.
#[test]
fn copies_every_so_many_metres_from_one_station_to_another() {
    let model = synthetic_project("station-place-copies");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let n = {
        let r = harness.state_mut().ready().unwrap();
        r.use_tool_as(Tool::Station, Selection::Structure("T2".into()), true);
        let w = r.station.as_mut().unwrap();
        w.mode = Mode::Copy;
        w.pick(&r.model, "T2");
        assert_eq!(w.title(), "Copies of T2");
        // The stations after it by default: one spacing on, three more
        // (the alignment ends at 1 260 m).
        assert!(close(w.from, 610.0) && (w.to - 1260.0).abs() < 0.1, "{w:?}");
        w.copies = Copies::Every;
        w.from = 340.0;
        w.to = 1200.0;
        w.every = 100.0;
        w.turn = Turn::Kept;
        r.model.line.structures.len()
    };
    harness.run();
    let plan = {
        let r = harness.state_mut().ready().unwrap();
        let w = r.station.as_ref().unwrap();
        w.plan(&r.model).unwrap()
    };
    let stations: Vec<f64> = plan.places.iter().map(|p| p.station).collect();
    assert_eq!(
        stations,
        [340.0, 440.0, 540.0, 740.0, 840.0, 1040.0, 1140.0]
    );
    harness.get_by_label("7 copies, every 100 m from 0+340.0 to 1+140.0");
    harness.get_by_label("Left out, a structure standing there: 0+640.0 (T3), 0+940.0 (T4)");
    // In the strung spans: joined (O27.2), but in T2–T3 (S1's span point
    // L1 there).
    harness.get_by_label("7 of 7 places in a strung span, 3 not joined");
    harness.get_by_label("Place 7 copies").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.station.is_none(), "{:?}", r.status);
        let l = r.model.stored_line().unwrap();
        assert_eq!(l.structures.len(), n + 7);
        let t2 = l.structure("T2").unwrap();
        let copies: Vec<&Structure> = l.structures[n..].iter().collect();
        for (c, p) in copies.iter().zip(&plan.places) {
            assert_eq!(c.position, p.position);
            assert_eq!(c.structure_type, t2.structure_type);
            assert_eq!(c.wires.len(), t2.wires.len());
            assert!(close(c.orientation_deg, t2.orientation_deg));
            let local = |s: &Structure, p: [f64; 3]| {
                ohl_structures::structures::to_local(s.position, s.orientation_deg, p)
            };
            for (a, b) in c.wires.iter().zip(&t2.wires) {
                let (a, b) = (local(c, a.position), local(t2, b.position));
                assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-6), "{a:?} {b:?}");
            }
            assert!(c.foot_movements.is_none() && c.soil_resistivity_ohm_m.is_none());
        }
        let ids: std::collections::HashSet<&str> =
            l.structures.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids.len(), n + 7, "ids unique");
        // All of them one step.
        assert!(r.perform(crate::edit::Action::Undo));
        assert_eq!(r.model.stored_line().unwrap().structures.len(), n);
    }
    // Turned: the copy's points turn with it about its base.
    {
        let r = harness.state_mut().ready().unwrap();
        let t2 = r.model.stored_line().unwrap().structure("T2").unwrap();
        let mut place = place_at(&r.model, &main_view(&r.model), 400.0, 0.0, Turn::Given, 0.0);
        place.orientation_deg = t2.orientation_deg + 90.0;
        let c = copy_of(t2, "C1", &place, Vec::new());
        for (a, b) in c.wires.iter().zip(&t2.wires) {
            let a = ohl_structures::structures::to_local(c.position, c.orientation_deg, a.position);
            let b =
                ohl_structures::structures::to_local(t2.position, t2.orientation_deg, b.position);
            assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-6), "{a:?} {b:?}");
        }
    }
    // More than 200: asked first (a tick); more than 5 000: refused.
    let r = harness.state_mut().ready().unwrap();
    r.station = None;
    r.use_tool_as(Tool::Station, Selection::Structure("T2".into()), true);
    let w = r.station.as_mut().unwrap();
    w.mode = Mode::Copy;
    w.copies = Copies::Every;
    w.from = 0.0;
    w.to = 1250.0;
    w.every = 5.0;
    let plan = w.plan(&r.model).unwrap();
    assert!(plan.places.len() > 200, "{}", plan.places.len());
    let e = w.command(&r.model).unwrap_err();
    assert!(e.contains("tick “Place all"), "{e}");
    w.many = true;
    assert!(w.command(&r.model).is_ok());
    w.to = 20_000.0;
    w.every = 1.0;
    let e = w.stations().unwrap_err();
    assert!(e.contains("at most 5000 at once"), "{e}");
}
