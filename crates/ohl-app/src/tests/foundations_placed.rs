// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The foundations under the structures of a line: drawn in 3D and in the
//! bill of materials, with numbers calculated by hand. T2 and T4 of the
//! synthetic line are of one type, four feet at ±2.5 m; the foundations, the
//! grounds and the terrain are INVENTED.

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_foundation_model::corner::Corners;
use ohl_line::StructureFoundation;

use super::types_drawings::typed_project_edited;
use super::*;
use crate::app::App;
use crate::foundation_bill::{Bill, Inputs};
use crate::scene::{Detail, Layer, Prim, StructureMaker, Structures};

fn example(file: &str) -> String {
    std::fs::read_to_string(root().join("examples/foundations").join(file)).unwrap()
}

/// What structure `id` stands on.
fn stand(line: &mut ohl_line::Line, id: &str, foundation: &str, ground: Option<&str>) {
    let s = line.structures.iter_mut().find(|s| s.id == id).unwrap();
    s.foundation = Some(Box::new(StructureFoundation {
        foundation_type: Some(foundation.into()),
        ground: ground.map(str::to_owned),
        confirmed: None,
    }));
}

/// The typed example as a project: T2 on pads in a ground whose surface the
/// terrain gives, T4 on tied pads with their bars, T3 (a type without
/// supports) and T5 (a foundation nothing says) on something that cannot be
/// counted, the others on nothing.
fn project(name: &str) -> model::Model {
    typed_project_edited(
        name,
        |structures| {
            for (folder, file) in [
                ("Foundations", "pad-footing.ohlfo"),
                ("Foundations", "pad-with-stub.ohlfo"),
                ("Foundations", "tie-beams-with-bars.ohlfo"),
                ("Grounds", "gravel.ohlgr"),
            ] {
                let dir = structures.join(folder);
                std::fs::create_dir_all(&dir).unwrap();
                let text = example(file).replace("slope = \"0 deg\"\n", "");
                std::fs::write(dir.join(file), text).unwrap();
            }
        },
        |line| {
            stand(line, "T2", "pad-2.8", Some("gravel"));
            stand(line, "T4", "tied-2.4-bars", None);
            stand(line, "T3", "pad-2.8", None);
            stand(line, "T5", "nowhere", None);
        },
    )
}

/// A terrain through T2's place falling 1 in 10 to the east, ahead of it.
fn falls_ahead(m: &mut model::Model) {
    let [x, y, z] = m.line.structure("T2").unwrap().position;
    let corners = [(-50.0, -50.0), (50.0, -50.0), (50.0, 50.0), (-50.0, 50.0)]
        .map(|(a, b)| [x + a, y + b, z - 0.1 * a]);
    m.ground = Some(Arc::new(
        ohl_terrain::Terrain::from_xyz(&corners, None).unwrap(),
    ));
}

fn bill(m: &model::Model) -> Bill {
    let i = Inputs::of(m, m.foundations_read());
    i.bill(&ohl_core::budget::CancelToken::new(), &AtomicUsize::new(0))
        .unwrap()
}

/// A foundation with invented entries of the library is counted, and named with
/// them; with the ones of a data sheet it is only counted.
#[test]
fn the_bill_says_which_entries_nobody_has_confirmed() {
    for (origin, said) in [("example", true), ("maker", false)] {
        let m = typed_project_edited(
            &format!("foundation-bill-entries-{origin}"),
            |structures| {
                for (folder, file) in [
                    ("Foundations", "pad-on-named-micropiles.ohlfo"),
                    ("FoundationParts", "example-parts.ohlfparts"),
                ] {
                    let dir = structures.join(folder);
                    std::fs::create_dir_all(&dir).unwrap();
                    let from = match folder {
                        "Foundations" => file.to_owned(),
                        _ => format!("{folder}/{file}"),
                    };
                    let of = format!("origin = \"{origin}\"");
                    let text = example(&from).replace("origin = \"example\"", &of);
                    std::fs::write(dir.join(file), text).unwrap();
                }
            },
            |line| stand(line, "T2", "pad-2.0-piles-named", None),
        );
        let b = bill(&m);
        assert_eq!(b.rows.len(), 1, "{:?}", b.open);
        let all = b.missing();
        let of = all.iter().find(|w| w.contains("nobody has confirmed"));
        assert_eq!(of.is_some(), said, "{all:?}");
        if let Some(w) = of {
            let entry = "Counted with values nobody has confirmed: concrete example-concrete-25";
            assert!(w.starts_with(entry) && w.ends_with("[structure T2]"), "{w}");
        }
    }
}

/// By hand, per foot of `pad-2.8`: the pad 2.8 · 2.8 · 0.8 = 6.272 m³ and
/// 4 · 2.8 · 0.8 = 8.96 m², the chimney 0.6 · 0.6 · (2.5 − 0.8 + 0.3) =
/// 0.72 m³ and 4 · 0.6 · 2.0 = 4.8 m². The two feet ahead of T2 stand
/// 5 · 0.1 = 0.5 m higher above the surface than the two behind: 2 · 0.5 m of
/// chimney more, 0.36 m³ and 2.4 m².
#[test]
fn the_bill_counts_as_by_hand() {
    let mut m = project("foundation-bill");
    let level = bill(&m);
    falls_ahead(&mut m);
    let falls = bill(&m);
    let of = |b: &Bill, id: &str| b.rows.iter().find(|r| r.structure == id).unwrap().clone();
    let (a, b) = (of(&level, "T2"), of(&falls, "T2"));
    assert!((a.takes.volume() - 4.0 * 6.992).abs() < 1e-9);
    assert!((a.takes.formwork() - 4.0 * 13.76).abs() < 1e-9);
    assert!((b.takes.volume() - 4.0 * 6.992 - 0.36).abs() < 1e-6);
    assert!((b.takes.formwork() - 4.0 * 13.76 - 2.4).abs() < 1e-6);
    // Nothing says how the surface falls: said, no longer with the terrain.
    let says = |b: &Bill, words: &str| b.missing().iter().any(|w| w.contains(words));
    assert!(says(
        &level,
        "neither the ground's file nor the line's terrain"
    ));
    assert!(!says(&falls, "neither the ground's file"));
    // Bars without what holds the leg: said.
    assert!(says(&level, "no stub, plate or bolts [structure T4]"));
    // Beams tie T4's: as given, on whatever the ground does.
    let (c, d) = (of(&level, "T4"), of(&falls, "T4"));
    assert_eq!(c.takes, d.takes);
    assert!(c.takes.bar_mass().is_some_and(|kg| kg > 500.0));
    // What cannot be counted is named, each with its reason.
    assert_eq!(falls.none, ["T1", "T6", "T7"]);
    let why: Vec<&str> = falls.open.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(why, ["T3", "T5"]);
    assert!(says(&falls, "type-03 has no supports") && says(&falls, "[structure T5]"));
    assert!(says(
        &falls,
        "Without a foundation in the line [structures T1, T6, T7]"
    ));
    // Item by item it adds up to the same.
    let totals = falls.totals();
    let sum = |kind: &str| -> f64 {
        let all = totals.iter().filter(|t| t.kind == kind);
        all.map(|t| t.quantity).sum()
    };
    assert_eq!(sum("Foundations"), 2.0);
    assert!((sum("Concrete") - b.takes.volume() - d.takes.volume()).abs() < 1e-9);
    assert!((sum("Formwork") - b.takes.formwork() - d.takes.formwork()).abs() < 1e-9);
    let kg: Option<f64> = (totals.iter().filter(|t| t.kind == "Bars"))
        .map(|t| t.mass)
        .sum();
    assert!((kg.unwrap() - d.takes.bar_mass().unwrap()).abs() < 1e-6);
    let pads = totals.iter().find(|t| t.what == "pad" && t.unit == "m³");
    assert_eq!(pads.unwrap().structures, ["T2", "T4"]);
    let volume = b.takes.volume() + d.takes.volume();
    assert!(falls.in_all().contains(&format!("concrete {volume:.1} m³")));
    // A part of the line has its own only.
    let one = falls.only(|s| s == "T4" || s == "T5");
    assert_eq!((one.rows.len(), one.open.len(), one.none.len()), (1, 1, 0));
}

/// Beams that are the footing have corners, no pads, in the bill as in
/// OHL-Foundations; pads with beams between them stay pads beside them. By
/// hand, four corners of 2.4 · 2.4 · 1.0 m and beams of 5 − 2.4 = 2.6 m.
#[test]
fn a_corner_of_beams_is_no_pad_in_the_bill() {
    let m = typed_project_edited(
        "foundation-bill-corner",
        |structures| {
            let dir = structures.join("Foundations");
            std::fs::create_dir_all(&dir).unwrap();
            for file in ["closed-frame-with-bars.ohlfo", "tie-beams-with-bars.ohlfo"] {
                std::fs::write(dir.join(file), example(file)).unwrap();
            }
        },
        |line| {
            stand(line, "T2", "frame-2.4-bars", None);
            stand(line, "T4", "tied-2.4-bars", None);
        },
    );
    let b = bill(&m);
    let totals = b.totals();
    let of = |what: &str, unit: &str| {
        (totals.iter().find(|t| t.what == what && t.unit == unit)).unwrap_or_else(|| {
            panic!(
                "no {what}: {:?}",
                totals.iter().map(|t| &t.what).collect::<Vec<_>>()
            )
        })
    };
    let corner = of("corner", "m³");
    assert!((corner.quantity - 4.0 * 2.4 * 2.4).abs() < 1e-9);
    for (what, on) in [("corner", ["T2"]), ("pad", ["T4"])] {
        assert_eq!(of(what, "m³").structures, on);
        assert_eq!(of(what, "m²").structures, on);
    }
    assert_eq!(of("beam", "m³").structures, ["T2", "T4"]);
    let one = b.only(|s| s == "T2");
    for said in one.missing() {
        assert_eq!(Corners::when(true).said(&said), said);
    }
}

/// What OHL-Foundations shows of the same foundation under the same structure.
#[test]
fn both_programs_count_the_same() {
    use crate::foundations_under::{Feet, standing};
    let m = project("foundation-bill-same");
    let b = bill(&m);
    let s = m.line.structure("T4").unwrap();
    let types = &m.types.as_ref().unwrap().0;
    let feet = Feet::of(Some(types), &standing(s, &Default::default()).unwrap())
        .unwrap()
        .at;
    assert_eq!(feet.len(), 4);
    assert!(feet.iter().all(|f| f[0].abs() == 2.5 && f[1].abs() == 2.5));
    let library = m.foundations_read();
    let text = std::fs::read_to_string(types.path("type-02").unwrap()).unwrap();
    let sections = m.section_library().unwrap_or_default();
    let profiles = ohl_foundation_link::profiles::profiles(&text, &sections, None, &s.legs, &feet);
    let there = ohl_foundation_link::steel::SteelInside::of(
        library.foundation("tied-2.4-bars").unwrap(),
        &feet,
        None,
        &profiles,
    )
    .unwrap();
    let here = b.rows.iter().find(|r| r.structure == "T4").unwrap();
    assert_eq!(*here.takes, there.quantities);
}

/// The filled bodies drawn of structure `id`.
fn drawn(m: &model::Model, id: &str) -> (Vec<Prim>, Option<ohl_render::Bounds>) {
    let all = Structures::new(m, &m.line, &m.cases, 0, None);
    let k = m.line.structures.iter().position(|s| s.id == id).unwrap();
    let maker = StructureMaker::new(m, &m.line, &m.cases, None, &all);
    let mut out = Vec::new();
    maker.make(&mut out, &all.items[k], Detail::Near);
    (out, all.items[k].near)
}

/// By default: pads and chimneys where the structure stands, turned
/// with it, 2.5 m deep below each foot's own surface; only of the routes
/// worked on; nothing of the line solved or changed.
#[test]
fn drawn_where_they_stand() {
    let mut m = project("foundations-drawn");
    falls_ahead(&mut m);
    let revision = m.revision();
    m.section_display.hide_foundations = true;
    let (before, _) = drawn(&m, "T2");
    m.section_display.hide_foundations = false;
    let (after, near) = drawn(&m, "T2");
    let concrete = &after[before.len()..];
    // (One colour: 4 pads and 4 chimneys of 12 triangles.)
    assert_eq!(concrete.len(), 1);
    assert_eq!(concrete[0].points.len(), 8 * 12 * 3);
    assert!(concrete[0].near && concrete[0].filled);
    let [x, y, z] = m.line.structure("T2").unwrap().position;
    let reach = |i: usize| {
        let all = concrete[0].points.iter().map(|p| p[i]);
        all.fold([f64::MAX, f64::MIN], |[a, b], v| [a.min(v), b.max(v)])
    };
    let is = |i: usize, want: [f64; 2]| {
        let got = reach(i);
        assert!(
            (0..2).all(|k| (got[k] - want[k]).abs() < 1e-6),
            "{got:?} {want:?}"
        );
    };
    // (2.5 m to the foot, 1.4 m of pad.)
    is(0, [x - 3.9, x + 3.9]);
    is(1, [y - 3.9, y + 3.9]);
    // Under the feet ahead: 2.5 + 0.3 − … below the foot, 0.5 m lower.
    is(2, [z - 2.8 - 0.5, z]);
    // What it lies within holds all of it.
    let near = near.unwrap();
    for p in &concrete[0].points {
        assert!((0..3).all(|i| near.min[i] - 1e-9 <= p[i] && p[i] <= near.max[i] + 1e-9));
    }
    // T3's type says no feet, T1 has none: nothing, and no error.
    assert_eq!(drawn(&m, "T3").0.len(), 0);
    assert_eq!(drawn(&m, "T1").0.len(), 0);
    // The copy a thread draws from has them too.
    assert_eq!(drawn(&m.shared_copy(), "T2").0.len(), after.len());
    // The whole layer: near only, and the view fitted as without them.
    let count = |m: &model::Model| {
        let all = crate::scene::prims(m, Layer::Structures, 0);
        all.iter().filter(|p| p.filled).count()
    };
    let with = count(&m);
    let fitted = format!("{:?}", crate::scene::structures_bounds(&m, 0));
    m.section_display.hide_foundations = true;
    assert_eq!(
        fitted,
        format!("{:?}", crate::scene::structures_bounds(&m, 0))
    );
    // (T2: concrete; T4: concrete and beams.)
    assert_eq!(with - count(&m), 3);
    assert_eq!(m.revision(), revision);
}

/// The routes not worked on have theirs not drawn.
#[test]
fn only_the_routes_worked_on() {
    let mut m = project("foundations-route");
    let concrete = |m: &model::Model, id: &str| {
        let all = drawn(m, id).0;
        all.iter().filter(|p| p.filled).count()
    };
    assert_eq!((concrete(&m, "T2"), concrete(&m, "T4")), (1, 2));
    // (T2 and T4 stand on the main route only.)
    m.set_work_routes(["main".to_owned()].into());
    assert_eq!((concrete(&m, "T2"), concrete(&m, "T4")), (1, 2));
    m.set_work_routes(["branch".to_owned()].into());
    assert_eq!((concrete(&m, "T2"), concrete(&m, "T4")), (0, 0));
}

/// The ray meets T2's nearest pad as by hand, and what hides it is the
/// surface between the eye and it, not the one behind.
#[test]
fn a_ray_meets_the_foundation_drawn() {
    use crate::foundations_under::hidden_by;
    let m = project("foundations-ray");
    let all = Structures::new(&m, &m.line, &m.cases, 0, None);
    let k = m.line.structures.iter().position(|s| s.id == "T2").unwrap();
    let s = &m.line.structures[k];
    let [x, y, z] = s.position;
    let hit = |from: [f64; 3], along: [f64; 3], shows: &dyn Fn([f64; 3]) -> bool| {
        (all.foundations).hit(k as u32, s, None, None, from, along, shows)
    };
    let near = |got: Option<f64>, want: f64| {
        assert!(
            got.is_some_and(|d| (d - want).abs() < 1e-6),
            "{got:?} {want}"
        );
    };
    // The pad under the foot at +2.5 m reaches 1.4 m farther, from 2.8 to
    // 2.0 m below the foot; seen from the east, 100 m away.
    let every = |_: [f64; 3]| true;
    let west = [-1.0, 0.0, 0.0];
    let east = |up: f64| [x + 100.0, y + 2.5, z + up];
    near(hit(east(-2.5), west, &every), 100.0 - 3.9);
    // Over it the chimney, 0.6 m wide; beside that nothing.
    near(hit(east(-1.0), west, &every), 100.0 - 2.8);
    assert_eq!(hit([x + 100.0, y + 2.9, z - 1.0], west, &every), None);
    assert_eq!(hit(east(0.1), west, &every), None);
    assert_eq!(hit(east(-1.0), [1.0, 0.0, 0.0], &every), None);
    // From above, on the pad beside the chimney.
    near(
        hit([x + 3.5, y + 2.5, z + 50.0], [0.0, 0.0, -1.0], &every),
        50.0 + 2.0,
    );
    // Cut 0.5 m into the chimney: its far side, 0.6 m on.
    let cut = |p: [f64; 3]| p[0] < x + 2.3;
    near(hit(east(-1.0), west, &cut), 100.0 - 2.2);
    // The surface at the foot hides what is under it from above, not from
    // below; what stands over it the other way round.
    let level = |_: f64, _: f64| Some(z);
    let down = [0.0, -0.6, -0.8];
    let above = [x, y, z + 40.0];
    assert!(hidden_by(&level, above, down, 50.1, &every));
    assert!(!hidden_by(&level, above, down, 49.9, &every));
    let under = [x, y, z - 30.0];
    assert!(!hidden_by(&level, under, [0.0, 0.0, 1.0], 29.0, &every));
    assert!(hidden_by(&level, under, [0.0, 0.0, 1.0], 31.0, &every));
    // Drawn only behind the eye, or nowhere there: it hides nothing.
    assert!(!hidden_by(&level, above, down, 50.1, &|p| p[2] < z));
    assert!(!hidden_by(&|_, _| None, above, down, 50.1, &every));
}

/// The app with T2 seen from beside, its foundation drawn, on the terrain
/// through its place.
fn beside_t2(name: &str) -> Harness<'static, App> {
    let mut m = project(name);
    falls_ahead(&mut m);
    let at = m.line.structure("T2").unwrap().position;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.run_steps(4);
    h.state_mut().show_tab(crate::app::Tab::View3d);
    let r = h.state_mut().ready().unwrap();
    r.view3d.camera = Some(ohl_render::Camera {
        target: [at[0], at[1], at[2] + 1.0],
        distance: 26.0,
        yaw: 0.6,
        pitch: 12f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    });
    drawn_now(&mut h);
    h
}

/// Steps until nothing is left to be drawn.
fn drawn_now(h: &mut Harness<'static, App>) {
    for _ in 0..200 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(h.state_mut().ready().unwrap().view3d.pending(), 0);
}

/// A click on a pad selects its structure, as one on a member does, and the
/// marker sits on the pointer; under the ground drawn, or not drawn itself, it
/// is not there for a click.
#[test]
fn a_click_on_a_foundation_selects_its_structure() {
    use crate::selection::{Selection, Snap};
    if !crate::bench::gpu() {
        return;
    }
    let mut h = beside_t2("foundations-click");
    let r = h.state_mut().ready().unwrap();
    let [x, y, z] = r.model.line.structure("T2").unwrap().position;
    let rect = r.view3d.rect.unwrap();
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    let camera = r.view3d.camera.unwrap();
    let project = camera.projector(size);
    // The middle of a pad's top, beside its chimney, of each foot.
    let on_pads: Vec<[f64; 2]> = [(2.5, 2.5), (2.5, -2.5), (-2.5, 2.5), (-2.5, -2.5)]
        .into_iter()
        .map(|(a, b)| {
            let down = if a > 0.0 { 2.8 } else { 2.3 };
            let out = |v: f64| v + 0.9 * f64::signum(v);
            project([x + out(a), y + out(b), z - down]).unwrap().0
        })
        .collect();
    let snaps = r.effective_snaps();
    let pick = |r: &crate::app::Ready, visible: &std::collections::HashSet<Layer>, at| {
        let v = &r.view3d;
        v.pick(&camera, size, &r.model, r.case, &snaps, visible, at, 10.0)
            .0
    };
    let t2 = Selection::Structure("T2".into());
    let mut open = r.visible.clone();
    open.retain(|l| !matches!(l, Layer::Ground));
    for at in &on_pads {
        assert_eq!(pick(r, &open, *at), t2);
        // Under the ground: not the foundation.
        assert_eq!(pick(r, &r.visible, *at), Selection::None);
    }
    // Its layer hidden, structures not among what is clicked: nothing.
    let mut none = open.clone();
    none.remove(&Layer::Structures);
    assert_eq!(pick(r, &none, on_pads[0]), Selection::None);
    let mut others = snaps.clone();
    others.0.remove(&Snap::Structure);
    let v = &r.view3d;
    let (picked, _) = v.pick(
        &camera, size, &r.model, r.case, &others, &open, on_pads[0], 10.0,
    );
    assert_eq!(picked, Selection::None);
    // The pointer itself: the marker, then the click.
    r.visible = open;
    drawn_now(&mut h);
    let at = egui::pos2(
        rect.min.x + on_pads[0][0] as f32,
        rect.min.y + on_pads[0][1] as f32,
    );
    h.hover_at(at);
    drawn_now(&mut h);
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    h.event(button(true));
    h.step();
    h.event(button(false));
    h.run_steps(3);
    assert_eq!(h.state_mut().ready().unwrap().selection, t2);
    // Hidden by its option: nothing there any more.
    let r = h.state_mut().ready().unwrap();
    r.model.section_display.hide_foundations = true;
    r.refresh_views();
    drawn_now(&mut h);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(pick(r, &r.visible, on_pads[0]), Selection::None);
}

/// A LiDAR point before the foundation is picked, one behind it is not.
#[test]
fn points_before_and_behind_a_foundation() {
    use crate::selection::{Front, LidarShown, Selection, Snap, pick_seen_at};
    let mut m = project("foundations-points");
    // (Away from every structure and wire.)
    let q = [7_000, 9_000, 11_000];
    *m.points = vec![(q, 2)];
    let p = crate::selection::lidar_xyz(&m, &q);
    let mut snaps = crate::selection::Snaps::default();
    snaps.0.extend([Snap::LidarPoint, Snap::Structure]);
    let front = |depth| Front {
        structure: "T2".into(),
        depth,
    };
    // (The point 10 m deep, on the pointer; nothing else in the view.)
    let project = |q: [f64; 3]| (q == p).then_some(([5.0, 5.0], 10.0));
    let pick = |f: Option<&Front>| {
        let sees = |_, _| true;
        let all = &LidarShown::Loaded;
        pick_seen_at(&m, 0, &snaps, [5.0, 5.0], 8.0, &project, &sees, f, all, &[]).0
    };
    let point = Selection::LidarPoint((q, 2));
    assert_eq!(pick(None), point);
    assert_eq!(pick(Some(&front(12.0))), point);
    assert_eq!(pick(Some(&front(9.0))), Selection::Structure("T2".into()));
}

fn until(h: &mut Harness<'static, App>, done: impl Fn(&mut crate::app::Ready) -> bool) {
    let from = std::time::Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(from.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(3);
}

/// The window: counted at Run only, per item and per structure; a foundation
/// changed is said, and counted again; no parts library is needed.
#[test]
fn the_window_shows_the_bill() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(project("foundation-bill-window"), None));
    h.run_steps(4);
    let r = h.state_mut().ready().unwrap();
    r.parts.open(&r.model);
    h.run_steps(3);
    h.get_by_label("Foundations").click();
    h.run_steps(3);
    assert!(h.query_by_label("Not counted yet: Run.").is_some());
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    r.parts.foundations.run(&r.model, &ctx);
    until(&mut h, |r| r.parts.foundations.job.generation == 1);
    let has = |h: &Harness<'static, App>, text: &str| {
        h.query_all_by_label_contains(text).next().is_some()
    };
    assert!(has(&h, "In all: 2 foundations; concrete"));
    assert!(has(&h, "Without a foundation in the line"));
    assert!(has(&h, "Ø 14 mm B500B"));
    h.get_by_label("Per structure").click();
    h.run_steps(3);
    assert!(has(&h, "tied-2.4-bars") && has(&h, "Formwork [m²]"));
    // Another pad saved: said, and counted again on a click.
    let r = h.state_mut().ready().unwrap();
    assert!(r.parts.foundations.out_of_date(&r.model).is_none());
    let work = r.model.library_dir.clone().unwrap();
    let at = (work.join(crate::model::library_folder(crate::model::FOUNDATIONS)))
        .join("pad-footing.ohlfo");
    let text = std::fs::read_to_string(&at).unwrap();
    std::fs::write(
        &at,
        text.replace("pad_height = \"0.8 m\"", "pad_height = \"0.9 m\""),
    )
    .unwrap();
    r.foundations_saved("T2");
    let said = r.parts.foundations.out_of_date(&r.model);
    assert_eq!(said.as_deref(), Some("the foundations or grounds"));
    let before = r.parts.foundations.shown(&r.model, None).unwrap().rows[0].clone();
    r.parts.foundations.run(&r.model, &ctx);
    until(&mut h, |r| r.parts.foundations.job.generation == 2);
    let r = h.state_mut().ready().unwrap();
    let after = r.parts.foundations.shown(&r.model, None).unwrap().rows[0].clone();
    // (0.1 m more of pad, less of chimney.)
    let more = after.takes.volume() - before.takes.volume();
    assert!((more - 4.0 * 0.1 * (2.8 * 2.8 - 0.36)).abs() < 1e-9);
    assert!(r.parts.foundations.out_of_date(&r.model).is_none());
    // Another structure stands on it: no result of the line changes, the bill
    // does.
    let mut form = crate::editors::StructureForm::of(&r.model, "T6").unwrap();
    form.foundation.foundation_type = Some("pad-2.8".into());
    let (what, command) = form.command(r.model.stored_line()).unwrap();
    assert!(r.perform(crate::edit::Action::Command { what, command }));
    let said = r.parts.foundations.out_of_date(&r.model);
    assert_eq!(said.as_deref(), Some("the foundations or grounds"));
}

/// `n` lattice towers `spacing` m apart, each on tied pads,
/// drawn (`shown`) or not.
fn towers(n: u32, spacing: f64, shown: bool) -> model::Model {
    let dir = crate::member_tests::scratch(&format!("foundations-{n}-{spacing}-{shown}"));
    let folder = dir.join("Structures/Foundations");
    std::fs::create_dir_all(&folder).unwrap();
    let file = "tie-beams-with-bars.ohlfo";
    std::fs::write(folder.join(file), example(file)).unwrap();
    let mut m = crate::member_tests::tower_line(&dir, n, spacing);
    let mut line = m.line.clone();
    for s in &mut line.structures {
        let on = StructureFoundation {
            foundation_type: Some("tied-2.4-bars".into()),
            ..Default::default()
        };
        s.foundation = Some(Box::new(on));
    }
    m.line = line;
    m.section_display.hide_foundations = !shown;
    m
}

/// Times 400 picks spread over the view 80 m from the middle tower.
fn clicks(m: model::Model) -> String {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.step();
    h.state_mut().show_tab(crate::app::Tab::View3d);
    let r = h.state_mut().ready().unwrap();
    let all = &r.model.line.structures;
    let mid = all[all.len() / 2].position;
    r.visible.remove(&Layer::Ground);
    r.view3d.camera = Some(ohl_render::Camera {
        target: mid,
        distance: 80.0,
        yaw: 2.0,
        pitch: 0.3,
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    });
    drawn_now(&mut h);
    let r = h.state_mut().ready().unwrap();
    let (camera, rect) = (r.view3d.camera.unwrap(), r.view3d.rect.unwrap());
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    let (snaps, mut times, mut found) = (r.effective_snaps(), Vec::new(), 0);
    for k in 0..401 {
        let at = [
            size[0] * (0.3 + 0.4 * f64::from(k % 20) / 19.0),
            size[1] * (0.3 + 0.4 * f64::from(k / 20) / 20.0),
        ];
        let from = std::time::Instant::now();
        let v = &r.view3d;
        let (s, _) = v.pick(
            &camera, size, &r.model, r.case, &snaps, &r.visible, at, 10.0,
        );
        // (The first makes what can be clicked.)
        if k > 0 {
            times.push(from.elapsed().as_secs_f64() * 1e3);
            found += usize::from(s != crate::selection::Selection::None);
        }
    }
    times.sort_by(f64::total_cmp);
    format!(
        "a pick                  {:.3} ms (max {:.3}), {found} of 400 found something",
        times[times.len() / 2],
        times[times.len() - 1]
    )
}

/// What the option costs on a line of thousands, the views still and flown
/// along, and what the bill takes (docs/development/performance.md).
///
/// ```bash
/// OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app foundations_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn foundations_benchmark() {
    use crate::bench::Look;
    if !crate::bench::gpu() {
        return;
    }
    for (n, spacing) in [(5000, 400.0), (5000, 50.0)] {
        let m = towers(n, spacing, true);
        let from = std::time::Instant::now();
        let all = Structures::new(&m, &m.line, &m.cases, 0, None);
        eprintln!("{n} every {spacing} m: listed in {:.2?}", from.elapsed());
        drop(all);
        let from = std::time::Instant::now();
        let b = bill(&m);
        assert_eq!(b.rows.len(), n as usize, "{:?}", b.missing());
        eprintln!("  the bill in {:.2?}: {}", from.elapsed(), b.in_all());
        drop(m);
        for round in 0..2 {
            for shown in [false, true] {
                let looks = [Look::Near3d(80.0), Look::Near3d(600.0), Look::Whole3d];
                for r in crate::bench::measure_with(towers(n, spacing, shown), &looks, 60, |_| {}) {
                    eprintln!(
                        "  {round} shown {shown:<5} {:<14} frame {:>6.2} ms (max {:>6.2}), {} triangles",
                        format!("{:?}", r.look),
                        r.frame_ms,
                        r.max_ms,
                        r.drawn[2],
                    );
                }
                eprintln!(
                    "  {round} shown {shown:<5} {}",
                    clicks(towers(n, spacing, shown))
                );
                let f = crate::bench::fly(towers(n, spacing, shown), 80.0, 10.0, 600);
                eprintln!(
                    "  {round} shown {shown:<5} flown along    frame {:>6.2} ms (max {:>6.2}), {} triangles",
                    f.median, f.max, f.drawn[2],
                );
            }
        }
    }
}

/// Pictures for the guide (`OHL_RENDER_PNG`, USER=tester, a GPU): an invented
/// tower on its footings with the ground hidden, and the bill.
#[test]
fn pictures_of_the_foundations() {
    let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| crate::bench::gpu()) else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let save = |image: &image::RgbaImage, name: &str| {
        let path = std::path::PathBuf::from(&dir).join(format!("{name}.png"));
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    };
    let app = |m: model::Model| {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1500.0, 1000.0))
            .with_max_steps(10_000)
            .wgpu()
            .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
        h.run_steps(4);
        h
    };
    let mut h = beside_t2("foundations-pictures");
    let r = h.state_mut().ready().unwrap();
    r.visible.retain(|l| *l != Layer::Ground);
    drawn_now(&mut h);
    save(&h.render().unwrap(), "foundations-in-3d");
    let mut m = project("foundations-pictures-bill");
    let mut line = m.line.clone();
    stand(&mut line, "T2", "pad-2.8-stub", Some("gravel"));
    m.line = line;
    let mut h = app(m);
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    r.parts.open(&r.model);
    r.parts.show = crate::parts_bill::Show::Foundations;
    r.parts.foundations.run(&r.model, &ctx);
    until(&mut h, |r| r.parts.foundations.job.generation == 1);
    let title = "Bill of materials: parts";
    let rect = crate::tests::tool_shots::window_rect(&h, title).unwrap();
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / 1500.0;
    save(
        &crate::tests::tool_shots::crop(&image, rect, ppp),
        "bom-foundations",
    );
}

/// The terrain round a structure is handed over in the structure's own
/// directions, above its place, with how far apart its points lie and where
/// farthest; nothing where it has a hole or ends.
#[test]
fn the_terrain_round_a_structure_looks_its_way() {
    use crate::stands_on::{round, see_terrain};
    let m = project("foundations-terrain");
    let mut s = m.line.structure("T2").unwrap().clone();
    let [x, y, z] = s.position;
    // A point every 2 m, 100 m to each side but for 60 m on to the north, none
    // in a pond 12 m wide; level, then down 1 in 2 from 10 m east on.
    let pond = |a: f64, b: f64| (a + 30.0).abs() < 6.0 && (b + 20.0).abs() < 6.0;
    let height = |a: f64| z + 0.5 - 0.5 * (a - 10.0).max(0.0);
    let grid = || {
        (-50..=50).flat_map(|i| (-50..=30).map(move |j| (2.0 * f64::from(i), 2.0 * f64::from(j))))
    };
    let points: Vec<[f64; 3]> = (grid().filter(|(a, b)| !pond(*a, *b)))
        .map(|(a, b)| [x + a, y + b, height(a)])
        .collect();
    let of = |edge| ohl_terrain::Terrain::from_xyz(&points, edge).unwrap();
    let (open, bridged) = (of(Some(4.0)), of(None));
    // Its right points 30° north of east.
    s.orientation_deg = 30.0;
    let net = round(&open, &s).unwrap();
    assert_eq!((net.step, net.half), (1.0, 80));
    let at = |net: &ohl_structure_loads::PlacedTerrain, right: i32, ahead: i32| {
        net.heights[usize::try_from((ahead + 80) * 161 + right + 80).unwrap()]
    };
    let (sin, cos) = 30f64.to_radians().sin_cos();
    for (right, ahead) in [(0, 0), (40, 0), (0, -50), (25, -30), (-20, 10)] {
        let [r, a] = [right, ahead].map(f64::from);
        let east = r * cos - a * sin;
        let got = f64::from(at(&net, right, ahead).unwrap()) / 100.0;
        // (Where it bends the triangles cut the corner a little.)
        assert!(
            (got - (height(east) - z)).abs() < 0.3,
            "{right} {ahead}: {got}"
        );
    }
    // The middle of the pond, 30 m west and 20 m south: right −36, ahead −2.3.
    assert_eq!(at(&net, -36, -2), None);
    // North of the terrain's end.
    assert_eq!(at(&net, 40, 60), None);
    // Triangles with sides of 2 m: 2.8 m is their longest.
    assert!((net.apart - 8f64.sqrt()).abs() < 1e-6 && net.bridged.as_ref().unwrap().is_empty());
    // Drawn straight across the pond: how wide and where is known.
    let across = round(&bridged, &s).unwrap();
    assert!(at(&across, -36, -2).is_some());
    let over = |right: i32, ahead: i32| {
        let [row, i] = [ahead + 80, right + 80].map(|k| u32::try_from(k).unwrap());
        (across.bridged.as_ref().unwrap().iter())
            .find(|b| b[0] == row && b[1] <= i && i <= b[2])
            .map(|b| f64::from(b[3]) / 10.0)
    };
    // (12 m from edge to edge, 17 m from corner to corner.)
    assert!(over(-36, -2).is_some_and(|m| (11.9..17.1).contains(&m)));
    assert_eq!([over(0, 0), over(-36, 10), over(-26, -2)], [None; 3]);
    // The triangles beside it stay counted once: half of the ground as before.
    assert!((across.apart - net.apart).abs() < 1e-6);
    // Off the terrain there is none, and neither a slope.
    s.position[1] += 90.0;
    let mut f = crate::stands_on::placed_one(&s, None);
    see_terrain(&mut f, &open, &s);
    assert!(f.terrain.is_none() && f.surface.is_none());
}

/// A structure open in OHL-Structure or OHL-Foundations gets the terrain round
/// it again once the ground is another one, the line the same; and nothing is
/// written while both stay as they are.
#[test]
fn another_ground_is_handed_over_again() {
    use crate::structure_app::{Placed, StructureApps};
    use ohl_line::solve::flexible::CalculationLevel;
    let mut m = project("foundations-another-ground");
    falls_ahead(&mut m);
    m.sources.load_cases = Some(root().join("examples/synthetic-line/load-cases.ohllc"));
    let line = m.line_version;
    let path = m
        .types
        .as_ref()
        .unwrap()
        .0
        .path("type-02")
        .unwrap()
        .to_owned();
    let placed = Placed::new(&path, "T2", "main", "type-02");
    let mut apps = StructureApps::default();
    apps.watch(&path, "type-02", None, Some(placed.clone()));
    // (A second for a line that settles, the rest for the solve.)
    let mut written = |m: &model::Model, done: &dyn Fn(f64) -> bool| {
        let until = std::time::Instant::now() + Duration::from_secs(60);
        loop {
            let level = CalculationLevel::Rigid;
            assert_eq!(apps.refresh_values(m, false, level), Vec::<String>::new());
            let read = ohl_structure_loads::PlacedValues::load(&placed.values);
            let net = read.ok().and_then(|v| v.foundation?.terrain);
            // (A net of 161 rows; 20 m to the right, east there.)
            let east = net.and_then(|t| t.heights[80 * 161 + 100]);
            if let Some(cm) = east.map(f64::from).filter(|cm| done(*cm)) {
                return cm;
            }
            assert!(std::time::Instant::now() < until, "not written");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let first = written(&m, &|_| true);
    // T2 looks some way; the slope of 1 in 10 is what the net has there.
    let s = m.line.structure("T2").unwrap();
    let east = 20.0 * s.orientation_deg.to_radians().cos();
    assert!((first + 10.0 * east).abs() <= 1.0, "{first} {east}");
    // Another surface, 3 m lower, as a page that makes one leaves it.
    let [x, y, z] = s.position;
    let corners = [(-90.0, -90.0), (90.0, -90.0), (90.0, 90.0), (-90.0, 90.0)]
        .map(|(a, b)| [x + a, y + b, z - 3.0]);
    m.ground = Some(Arc::new(
        ohl_terrain::Terrain::from_xyz(&corners, None).unwrap(),
    ));
    m.revisions.ground = crate::revision::fresh();
    assert_eq!(written(&m, &|cm| (cm - first).abs() > 50.0), -300.0);
    assert_eq!(m.line_version, line);
}
