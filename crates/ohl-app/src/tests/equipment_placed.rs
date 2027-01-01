// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The equipment fixed to the structures of a line: drawn in 3D, clicked,
//! named and in the bill of materials. The pieces are INVENTED.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::types_drawings::typed_project_edited;
use super::*;
use crate::app::App;
use crate::scene::{Detail, Prim, StructureMaker, Structures};
use crate::selection::{Selection, Snap};

/// An antenna beside the tower, its middle 3 m to the right at 12 m, and a
/// switch at 8 m with no box and no weight.
const PIECES: &str = r#"
[[equipment]]
label = "Antenna"
at = ["3 m", "0 m", "12 m"]
weight = "1.5 kN"
size = ["1 m", "2 m", "4 m"]

[[equipment]]
label = "Switch"
at = ["0 m", "2.5 m", "8 m"]
"#;

/// The file of a type with `more` at its end.
fn with_pieces(file: &std::path::Path, more: &str) {
    let text = std::fs::read_to_string(file).unwrap();
    let version = text.lines().find(|l| l.starts_with("version = ")).unwrap();
    let text = text.replacen(version, "version = 44", 1);
    std::fs::write(file, format!("{text}\n{more}")).unwrap();
}

/// The typed example as a project: T2 and T4 carry the pieces, T2 turned by
/// 30°, T4 on a type 3 m taller.
fn project(name: &str) -> model::Model {
    typed_project_edited(
        name,
        |structures| {
            for t in ["type-02", "ext-02"] {
                with_pieces(&structures.join(format!("{t}.ohls")), PIECES);
            }
        },
        |line| {
            for s in &mut line.structures {
                match s.id.as_str() {
                    "T2" => s.orientation_deg = 30.0,
                    "T4" => {
                        s.structure_type = Some("ext-02".into());
                        s.extension = Some("+3".into());
                    }
                    _ => {}
                }
            }
        },
    )
}

/// The heights written on the sheets and in the table placed on them count
/// the equipment, as the report of the structure heights does, by the types
/// of each branch: a rod without a size at 60 m on the line worked on, a box
/// up to 71 m on the branch drawn with it. What is not known is said on the
/// sheet.
#[test]
fn the_heights_on_the_sheets_count_it() {
    use crate::drawings::{DrawingsWindow, Input};
    let piece = |z: u32, size: &str| {
        format!("[[equipment]]\nlabel = \"Rod\"\nat = [\"0 m\", \"0 m\", \"{z} m\"]\n{size}")
    };
    let sized = piece(70, "size = [\"1 m\", \"1 m\", \"2 m\"]\n");
    let mut m = typed_project_edited(
        "equipment-heights",
        |structures| with_pieces(&structures.join("type-02.ohls"), &sized),
        |_| (),
    );
    let user = m.editing.as_ref().unwrap().user.clone();
    let session = &mut m.editing.as_mut().unwrap().session;
    session.create_line(&user, "before", "main").unwrap();
    // (The line worked on alone: the branch keeps the box.)
    let (name, text) = session
        .library_files("structures")
        .unwrap()
        .into_iter()
        .find(|(n, _)| n.contains("type-02.ohls"))
        .unwrap();
    let changed = text.replace(&sized, &piece(60, ""));
    assert_ne!(changed, text);
    session
        .put_library_file(&user, "structures", &name, &changed)
        .unwrap();
    // (As the library editor does: the file beside the project too.)
    std::fs::write(model::structures_dir(&m.sources).join(&name), &changed).unwrap();
    m.reload_libraries().unwrap();
    m.ensure_solved(0);
    let mut w = DrawingsWindow {
        route: Some(0),
        out: Some(std::env::temp_dir()),
        ..Default::default()
    };
    let plain = Input::new(&m, 0, &w).unwrap();
    assert_eq!(plain.options.not_all_checked, None, "no height written");
    w.elevations.place = ohl_drawing::ElevationPlace::Above;
    w.sheet.elevation_labels = vec!["height".into()];
    w.sheet.versions.push(crate::sheet_ui::VersionChoice {
        line: "before".into(),
        role: "existing".into(),
        label: "{name}".into(),
    });
    let input = Input::new(&m, 0, &w).unwrap();
    let said = input.options.not_all_checked.as_ref().unwrap();
    assert!(said.contains("higher than written"), "{said}");
    let d = input.drawing(&input.routes[0]).unwrap();
    let height = |marks: &[ohl_drawing::Mark]| {
        let t2 = marks.iter().find(|s| s.id == "T2").unwrap();
        (10.0 * t2.height()).round() / 10.0
    };
    assert_eq!(
        (height(&d.structures), height(&d.versions[0].structures)),
        (60.0, 71.0)
    );
    assert_eq!(d.height_notes.len(), 1, "{:?}", d.height_notes);
    assert!(d.height_notes[0].contains("T2 (Rod)"));
    // The table.
    let t = crate::drawings::sheet_tables(&m, &[], &["heights".into()]);
    let t = t["heights"].as_ref().unwrap();
    let row = t.table.rows.iter().find(|r| r.0[0] == "T2").unwrap();
    assert_eq!(row.0[4], "60.00");
    assert!(t.notes.is_some());
}

/// What is drawn of structure `id`, and what its solids lie within.
fn drawn(m: &model::Model, id: &str, detail: Detail) -> (Vec<Prim>, Option<ohl_render::Bounds>) {
    let all = Structures::new(m, &m.line, &m.cases, 0, None);
    let k = m.line.structures.iter().position(|s| s.id == id).unwrap();
    let maker = StructureMaker::new(m, &m.line, &m.cases, None, &all);
    let mut out = Vec::new();
    maker.make(&mut out, &all.items[k], detail);
    (out, all.items[k].near)
}

/// The colour of the faces.
const COLOUR: [u8; 4] = ohl_structure_edit::geometry::EquipmentDrawn::COLOUR;

/// By hand: the antenna's box where the structure stands, turned with it and
/// raised with its extension, its faces within the solids distance; the
/// switch the edges of a cube of 0.4 m only.
#[test]
fn drawn_where_it_is_fixed() {
    let m = project("equipment-drawn");
    for (id, turned, up) in [("T2", 30f64, 0.0), ("T4", f64::NAN, 3.0)] {
        let s = m.line.structure(id).unwrap();
        let turned = if turned.is_nan() {
            s.orientation_deg
        } else {
            turned
        };
        assert_eq!(s.orientation_deg, turned);
        let [x, y, z] = s.position;
        let (sin, cos) = turned.to_radians().sin_cos();
        let place =
            |a: f64, b: f64, c: f64| [x + a * cos - b * sin, y + a * sin + b * cos, z + c + up];
        let (near, reach) = drawn(&m, id, Detail::Near);
        let faces: Vec<&Prim> = near.iter().filter(|p| p.color == COLOUR).collect();
        assert_eq!(faces.len(), 1, "{id}");
        assert!(faces[0].filled && faces[0].near && faces[0].levels == (0, 0));
        assert_eq!(faces[0].points.len(), 12 * 3);
        // Every corner of the box is a corner of its faces, nothing else is.
        let mut corners = Vec::new();
        for a in [2.5, 3.5] {
            for b in [-1.0, 1.0] {
                for c in [10.0, 14.0] {
                    corners.push(place(a, b, c));
                }
            }
        }
        let same = |p: &[f64; 3], q: &[f64; 3]| (0..3).all(|i| (p[i] - q[i]).abs() < 1e-6);
        for c in &corners {
            assert!(faces[0].points.iter().any(|p| same(p, c)), "{id} {c:?}");
        }
        assert!((faces[0].points.iter()).all(|p| corners.iter().any(|c| same(p, c))));
        // Seen from outside: every face's normal points away from the middle.
        let middle = place(3.0, 0.0, 12.0);
        for t in faces[0].points.chunks(3) {
            let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let (e, f, out) = (less(t[1], t[0]), less(t[2], t[0]), less(t[0], middle));
            let n = [
                e[1] * f[2] - e[2] * f[1],
                e[2] * f[0] - e[0] * f[2],
                e[0] * f[1] - e[1] * f[0],
            ];
            assert!(n[0] * out[0] + n[1] * out[1] + n[2] * out[2] > 0.0);
        }
        // What the solids lie within holds the box.
        let reach = reach.unwrap();
        for c in &corners {
            assert!((0..3).all(|i| reach.min[i] - 1e-6 <= c[i] && c[i] <= reach.max[i] + 1e-6));
        }
        // From farther: the edges of both, no face; from afar nothing.
        for (level, boxes) in [(0, 2), (1, 2), (2, 0)] {
            let (lines, _) = drawn(&m, id, Detail::Level(level));
            let edges = lines.iter().filter(|p| p.points.len() == 16).count();
            assert_eq!(edges, boxes, "{id} at level {level}");
            assert!(lines.iter().all(|p| p.color != COLOUR || !p.filled));
        }
        let (lines, _) = drawn(&m, id, Detail::Level(0));
        let switch = (lines.iter()).find(|p| p.points.len() == 16 && p.color == COLOUR);
        let switch = switch.expect("the piece without a box in its full colour");
        let low = switch.points.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
        assert!((low - (z + up + 7.8)).abs() < 1e-6);
    }
    // A structure whose type has none, and the copy a thread draws from.
    assert!((drawn(&m, "T1", Detail::All).0.iter()).all(|p| p.color != COLOUR));
    let (a, b) = (
        drawn(&m, "T2", Detail::All).0,
        drawn(&m.shared_copy(), "T2", Detail::All).0,
    );
    assert_eq!(a, b);
}

/// The index asks no type while drawing: the equipment is known with every
/// type let go, and a type without any has none.
#[test]
fn known_without_reading_a_type() {
    let mut m = project("equipment-light");
    let types = &mut m.types.as_mut().unwrap().0;
    *types = types.light();
    let versions = m.type_versions();
    let of = |id: &str| {
        let s = m.line.structure(id).unwrap();
        let e = m.type_index.placed(&versions, s);
        e.map_or(0, |e| e.pieces().count())
    };
    assert_eq!((of("T1"), of("T2"), of("T4")), (0, 2, 2));
    assert!(m.type_index.has_equipment());
    let none = typed_project_edited("equipment-none", |_| {}, |_| {});
    assert!(!none.type_index.has_equipment());
}

/// A click on a corner or in the middle of the box takes its structure; the
/// name of a piece is written with the point names, in 3D only.
#[test]
fn clicked_and_named() {
    use crate::annotations::View;
    let mut m = project("equipment-clicked");
    let s = m.line.structure("T2").unwrap().clone();
    let place = |p: [f64; 3]| ohl_structures::structures::to_global(s.position, 30.0, p);
    let snaps = crate::selection::Snaps([Snap::Structure].into());
    for at in [[3.5, 1.0, 14.0], [3.0, 0.0, 12.0], [3.0, -1.0, 10.0]] {
        let p = place(at);
        let hit = crate::selection::candidates(&m, 0, &snaps)
            .into_iter()
            .filter(|c| c.0 == Selection::Structure("T2".into()))
            .any(|(_, a, b)| {
                let d = [0, 1, 2].map(|i| b[i] - a[i]);
                let l2: f64 = d.iter().map(|v| v * v).sum();
                let along: f64 = (0..3).map(|i| (p[i] - a[i]) * d[i]).sum();
                let t = if l2 > 0.0 {
                    (along / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (0..3).all(|i| (a[i] + t * d[i] - p[i]).abs() < 1e-6)
            });
        assert!(hit, "{at:?}");
    }
    let named = |m: &model::Model, v: View| {
        let all = crate::annotations::object_notes(m, 0, v, None);
        all.iter().filter(|n| n.text == "Antenna").count()
    };
    for v in View::ALL {
        m.section_display.point_label[v as usize] = false;
        assert_eq!(named(&m, v), 0);
        m.section_display.point_label[v as usize] = true;
        assert_eq!(named(&m, v), if v == View::ThreeD { 2 } else { 0 });
    }
}

/// The internal clearances of `m`, required 0.5 m in its first case.
fn internal(m: &model::Model) -> ohl_clearance::internal::InternalReport {
    let rule = ohl_clearance::internal::InternalRule {
        cases: vec![m.cases[0].case.name.clone()],
        distance: ohl_clearance::rules::Requirement::Fixed(0.5),
        ..ohl_clearance::internal::InternalRule::blank("invented")
    };
    let mut w: crate::internal_clearances::InternalClearancesWindow =
        crate::check_ui::with_rules(vec![rule]);
    w.start(m, &egui::Context::default());
    super::worked_fields::wait(&mut w.job);
    w.job.result.take().unwrap().unwrap().report
}

/// The notes of `r` on equipment.
fn on_equipment(r: &ohl_clearance::internal::InternalReport) -> Vec<&String> {
    r.notes.iter().filter(|n| n.contains("equipment")).collect()
}

/// The internal clearances take the equipment and say, once and by type, what
/// is not known of it; without equipment nothing is said of it.
#[test]
fn the_internal_clearances_take_it() {
    let r = internal(&project("equipment-internal"));
    let said = on_equipment(&r);
    let types = "type ext-02 (Antenna, Switch) on T4; type type-02 (Antenna, Switch) on T2. Left";
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains(types), "{said:?}");
    assert!(
        said[1].contains("without a size on 2 structure(s): type ext-02 (Switch) on T4;"),
        "{said:?}"
    );
    let r = internal(&typed_project_edited(
        "equipment-internal-none",
        |_| {},
        |_| {},
    ));
    assert!(on_equipment(&r).is_empty());
    assert!(r.rows.iter().all(|x| !x.equipment));
}

/// A structure on a route that reads a version of its own of the structure
/// type: that version's equipment is measured to and named, not the model's.
#[test]
fn the_internal_clearances_take_the_routes_own_version() {
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    const VERSION: &str = "type-02__aaaabbbbcccc";
    // 1 m below a wire point at 26.5 m, 6 m to the right.
    let piece = |label: &str| {
        format!(
            "[[equipment]]\nlabel = \"{label}\"\nat = [\"6 m\", \"3 m\", \"25 m\"]\n\
             size = [\"1 m\", \"2 m\", \"1 m\"]\n"
        )
    };
    let mut m = typed_project_edited(
        "equipment-internal-version",
        |structures| {
            let plain = std::fs::read_to_string(structures.join("type-02.ohls")).unwrap();
            let of_route = structures.join(format!("{VERSION}.ohls"));
            let renamed = plain.replacen("id = \"type-02\"", &format!("id = \"{VERSION}\""), 1);
            assert_ne!(plain, renamed);
            std::fs::write(&of_route, renamed).unwrap();
            with_pieces(&of_route, &piece("Of the route"));
            with_pieces(&structures.join("type-02.ohls"), &piece("Of the model"));
        },
        |_| {},
    );
    let measured = |m: &model::Model| {
        let r = internal(m);
        let mut to: Vec<String> = (r.rows.iter().filter(|x| x.equipment))
            .map(|x| format!("{} {}", x.structure, x.against()))
            .collect();
        to.sort();
        to.dedup();
        (
            to,
            on_equipment(&r).into_iter().cloned().collect::<Vec<_>>(),
        )
    };
    let (to, said) = measured(&m);
    assert_eq!(
        to,
        ["T2 equipment Of the model", "T4 equipment Of the model"]
    );
    assert!(
        said[0].contains("type type-02 (Of the model) on T2, T4. "),
        "{said:?}"
    );
    let every: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    m.line.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: every,
            entries: [(
                "structures".to_owned(),
                [("type-02".to_owned(), VERSION.to_owned())].into(),
            )]
            .into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    });
    let (to, said) = measured(&m);
    assert_eq!(
        to,
        ["T2 equipment Of the route", "T4 equipment Of the route"]
    );
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains(&format!("type {VERSION} (Of the route) on T2, T4. ")),
        "{said:?}"
    );
}

/// The structure window, the structure picker and the placing at a station
/// offer a type as the structure's route holds it: the extensions of that
/// version, its feet and its drawing, under the type's own id; the versions
/// themselves are no types to choose.
#[test]
fn the_structure_window_offers_the_routes_own_version() {
    use crate::editors::{Form, StructureForm};
    use crate::structure_picker::Picker;
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    const VERSION: &str = "type-02__aaaabbbbcccc";
    let mut m = typed_project_edited(
        "form-route-version",
        |structures| {
            let plain = std::fs::read_to_string(structures.join("type-02.ohls")).unwrap();
            let renamed = plain.replacen("id = \"type-02\"", &format!("id = \"{VERSION}\""), 1);
            assert_ne!(plain, renamed);
            let taller = "\n[[extension]]\nname = \"+9\"\ndz = \"9 m\"\n";
            std::fs::write(structures.join(format!("{VERSION}.ohls")), renamed + taller).unwrap();
        },
        |line| {
            for (id, on) in [("T2", "main"), ("T4", "branch")] {
                let s = line.structures.iter_mut().find(|s| s.id == id).unwrap();
                s.routes = vec![on.to_owned()];
            }
        },
    );
    let sets = |own: usize| {
        std::sync::Arc::new(RouteLibraries {
            sets: vec![RouteLibrary {
                routes: vec!["branch".into()],
                entries: [(
                    "structures".to_owned(),
                    [("type-02".to_owned(), VERSION.to_owned())].into(),
                )]
                .into(),
                words: String::new(),
            }],
            own,
            ..RouteLibraries::default()
        })
    };
    m.line.route_libraries = sets(0);
    let extensions = |m: &model::Model, id: &str| {
        let rows = m
            .type_index
            .in_set(&m.line.route_libraries, m.library_set(id, &[]));
        assert!(rows.get(VERSION).is_none(), "a version is no type");
        rows.get("type-02").unwrap().extensions.len()
    };
    assert_eq!((extensions(&m, "T2"), extensions(&m, "T4")), (0, 1));
    // A structure not there yet: as its route, else as the line's own set (a
    // branch on a release of its own).
    assert_eq!(m.library_set("T99", &[]), 0);
    assert_eq!(m.library_set("T99", &["branch".into()]), 1);
    m.line.route_libraries = sets(1);
    assert_eq!(m.library_set("T99", &[]), 1);
    m.line.route_libraries = sets(0);
    let mut ids = Picker::new("t", Some("type-02"), None, true, true);
    assert!(!ids.shown_ids(&m, "").contains(&VERSION.to_owned()));
    let forms = ["T2", "T4"].map(|id| StructureForm::of(&m, id).unwrap());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    for (f, version) in forms.into_iter().zip([false, true]) {
        let r = h.state_mut().ready().unwrap();
        r.editor = Some(Form::Structure(f));
        h.run_steps(4);
        assert_eq!(h.query_by_label("extension").is_some(), version);
        let words = format!("taken as {VERSION}");
        assert_eq!(h.query_by_label_contains(&words).is_some(), version);
    }
}

/// A structure on routes of two versions of its type: an extension one of them
/// does not have is offered, and a red line under it names that version. The
/// line with it is refused, as the line says; with the routes on one version
/// neither.
#[test]
fn an_extension_one_version_lacks_is_offered_and_said() {
    use crate::editors::{Form, StructureForm};
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    const VERSION: &str = "type-02__aaaabbbbcccc";
    let mut m = typed_project_edited(
        "form-extension-lacking",
        |structures| {
            let plain = std::fs::read_to_string(structures.join("type-02.ohls")).unwrap();
            let renamed = plain.replacen("id = \"type-02\"", &format!("id = \"{VERSION}\""), 1);
            assert_ne!(plain, renamed);
            let taller = "\n[[extension]]\nname = \"+9\"\ndz = \"9 m\"\n";
            std::fs::write(structures.join(format!("{VERSION}.ohls")), renamed + taller).unwrap();
        },
        |line| {
            for (id, on) in [("T2", &["branch"][..]), ("T4", &["main", "branch"])] {
                let s = line.structures.iter_mut().find(|s| s.id == id).unwrap();
                s.routes = on.iter().map(|r| (*r).to_owned()).collect();
            }
        },
    );
    m.line.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: vec!["branch".into()],
            entries: [(
                "structures".to_owned(),
                [("type-02".to_owned(), VERSION.to_owned())].into(),
            )]
            .into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    });
    // The line with the extension, T4 on `routes`, as an edit resolves it.
    let with = |m: &model::Model, routes: &[&str]| {
        let mut line = m.line.clone();
        let s = line.structures.iter_mut().find(|s| s.id == "T4").unwrap();
        s.extension = Some("+9".into());
        s.routes = routes.iter().map(|r| (*r).to_owned()).collect();
        let (types, insulators) = m.types.as_ref().unwrap();
        (line.resolve(types, insulators).map(|_| ())).map_err(|e| e.to_string())
    };
    assert_eq!(with(&m, &["branch"]), Ok(()));
    let refused = with(&m, &["main", "branch"]).unwrap_err();
    assert!(refused.contains("no extension \"+9\""), "{refused}");

    let forms = ["T2", "T4"].map(|id| StructureForm::of(&m, id).unwrap());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    const SAID: &str = "no +9 in type-02 (the model's library)";
    for (f, lacking) in forms.into_iter().zip([false, true]) {
        h.state_mut().ready().unwrap().editor = Some(Form::Structure(f));
        h.run_steps(4);
        // Offered, whatever the other version has; nothing said of the base.
        assert!(h.query_by_label("extension").is_some());
        assert!(h.query_by_label_contains(SAID).is_none());
        match &mut h.state_mut().ready().unwrap().editor {
            Some(Form::Structure(f)) => f.extension = Some("+9".into()),
            _ => panic!("the structure window"),
        }
        h.run_steps(4);
        assert_eq!(h.query_by_label_contains(SAID).is_some(), lacking);
    }
    h.get_by_label_contains(SAID).click();
    h.run_steps(4);
    assert!(
        h.query_by_label_contains("Pin the routes meeting there")
            .is_some()
    );
}

/// The report Structure heights counts it: a mast above the tower, on the
/// turned tower and on the one of an extension 3 m taller.
#[test]
fn the_heights_count_it() {
    let mast = "[[equipment]]\nlabel = \"Mast\"\nat = [\"0 m\", \"0 m\", \"60 m\"]\n\
                size = [\"0.2 m\", \"0.2 m\", \"4 m\"]\n";
    let rows = |name: &str, more: &str| {
        let m = typed_project_edited(
            name,
            |structures| {
                if !more.is_empty() {
                    with_pieces(&structures.join("type-02.ohls"), more);
                }
            },
            |line| {
                let s = line.structures.iter_mut().find(|s| s.id == "T2");
                s.unwrap().orientation_deg = 30.0;
            },
        );
        let mut w = crate::reports::ReportsWindow::default();
        w.show(&m, 0);
        (w.kind, w.no_wires) = (crate::reports::Kind::Heights, true);
        w.start(&m, &egui::Context::default(), &Default::default());
        super::worked_fields::wait(&mut w.job);
        let made = w.job.result.take().unwrap().unwrap();
        let of = |id: &str| {
            made.table
                .rows
                .iter()
                .find(|r| r.0[0] == id)
                .unwrap()
                .0
                .clone()
        };
        (
            m.line.structure("T2").unwrap().position[2],
            of("T1"),
            of("T2"),
        )
    };
    let (_, t1, bare) = rows("equipment-heights-none", "");
    let (base, same, with) = rows("equipment-heights", mast);
    assert_eq!((bare.len(), with.len()), (10, 11));
    assert_eq!(
        (with[7].as_str(), with[8].as_str()),
        (&*format!("{:.2}", base + 62.0), "equipment Mast")
    );
    assert_eq!((same[8].as_str(), &same[7]), ("structure", &t1[7]));
}

/// The electric field with the structures' steel says that the equipment is
/// not in it: with a structure that has some on the floor, not without.
#[test]
fn the_electric_field_leaves_it_out_and_says_so() {
    let said = |model: model::Model, steel: bool| {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.electric_field.tick_only(&r.model, 0);
        r.electric_field.set_steel(steel);
        r.electric_field.show(r.case);
        r.electric_field.start(&r.model, &ctx);
        let started = std::time::Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            if let Some(res) = &r.electric_field.job.result {
                let notes = &res.as_ref().expect("a field").field.notes;
                return (notes.iter().filter(|n| n.contains("equipment")).cloned())
                    .collect::<Vec<_>>();
            }
            assert!(started.elapsed().as_secs() < 300, "no field in 300 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let with = said(project("equipment-field"), true);
    assert_eq!(with.len(), 1, "{with:?}");
    assert!(
        with[0].starts_with("NOT ON THE SAFE SIDE: the equipment on 1 structure(s)"),
        "{with:?}"
    );
    assert!(with[0].contains(": T2. Left out"), "{with:?}");
    assert!(ohl_document::is_warning(&with[0]));
    assert!(said(project("equipment-field-no-steel"), false).is_empty());
    let none = typed_project_edited("equipment-field-none", |_| {}, |_| {});
    assert!(said(none, true).is_empty());
}

/// The window's *Show: Equipment*: at once, per item and per structure, of a
/// route, and again after an edit of the line.
#[test]
fn the_window_lists_it() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(project("equipment-bill"), None));
    h.run_steps(4);
    let r = h.state_mut().ready().unwrap();
    r.parts.open(&r.model);
    h.run_steps(3);
    h.get_by_label("Equipment").click();
    h.run_steps(3);
    let has = |h: &Harness<'static, App>, text: &str| {
        h.query_all_by_label_contains(text).next().is_some()
    };
    assert!(has(&h, "4 pieces, 3 kN together without those"));
    assert!(has(&h, "equipment without a weight") && has(&h, "Antenna"));
    let r = h.state_mut().ready().unwrap();
    let (rows, _) = r.parts.equipment.counted(&r.model, None, false);
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].count, rows[0].structures.len()), (2, 2));
    let (rows, _) = r.parts.equipment.counted(&r.model, None, true);
    assert_eq!(rows.len(), 4);
    let on: Vec<&str> = rows.iter().map(|c| c.structures[0].as_str()).collect();
    assert_eq!(on, ["T2", "T2", "T4", "T4"]);
    // (T2 and T4 stand on the main route only.)
    let (rows, _) = r.parts.equipment.counted(&r.model, Some("main"), false);
    assert_eq!(rows.len(), 2);
    let (rows, said) = r.parts.equipment.counted(&r.model, Some("branch"), false);
    assert!(rows.is_empty() && said.is_empty());
    // Another type on T4: counted again, nothing to run.
    let mut form = crate::editors::StructureForm::of(&r.model, "T4").unwrap();
    form.structure_type = Some("type-01".into());
    form.extension = None;
    let (what, command) = form.command(r.model.stored_line()).unwrap();
    assert!(r.perform(crate::edit::Action::Command { what, command }));
    let (rows, _) = r.parts.equipment.counted(&r.model, None, false);
    assert_eq!(rows[0].structures, ["T2"]);
}

/// `n` lattice towers `spacing` m apart, with a piece of equipment each
/// (`some`) or none.
fn towers(n: u32, spacing: f64, some: bool) -> model::Model {
    let dir = crate::member_tests::scratch(&format!("equipment-{n}-{spacing}-{some}"));
    let mut m = crate::member_tests::tower_line(&dir, n, spacing);
    if some {
        // (The towers' type is the example's, with the pieces.)
        m.type_index = project("equipment-pieces").type_index.clone();
        assert!(m.type_index.has_equipment());
    }
    m
}

/// What it costs on a long line: the structures listed (every time the layer
/// is made), and the frame, with no type equipped and with one.
///
/// ```text
/// OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app equipment_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn equipment_benchmark() {
    use crate::bench::Look;
    let (n, spacing) = (20_000, 300.0);
    for round in 0..3 {
        for some in [false, true] {
            let m = towers(n, spacing, some);
            let mut took: Vec<std::time::Duration> = (0..15)
                .map(|_| {
                    let from = std::time::Instant::now();
                    std::hint::black_box(Structures::new(&m, &m.line, &m.cases, 0, None));
                    from.elapsed()
                })
                .collect();
            took.sort();
            eprintln!(
                "{round} equipment {some:<5} {n} structures listed: median {:.2?}, least {:.2?}",
                took[7], took[0]
            );
            if !crate::bench::gpu() {
                continue;
            }
            let looks = [Look::Near3d(80.0), Look::Near3d(600.0), Look::Whole3d];
            for r in crate::bench::measure_with(m, &looks, 60, |_| {}) {
                eprintln!(
                    "{round} equipment {some:<5} {:<14} frame {:>6.2} ms (max {:>6.2}), {} triangles",
                    format!("{:?}", r.look),
                    r.frame_ms,
                    r.max_ms,
                    r.drawn[2],
                );
            }
        }
    }
}

/// Pictures for the guide (`OHL_RENDER_PNG`, USER=tester, a GPU): the example
/// tower with its two pieces, and the bill.
#[test]
fn pictures_of_the_equipment() {
    let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| crate::bench::gpu()) else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let save = |image: &image::RgbaImage, name: &str| {
        let path = std::path::PathBuf::from(&dir).join(format!("{name}.png"));
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    };
    let mut m = project("equipment-pictures");
    m.section_display.point_label[crate::annotations::View::ThreeD as usize] = true;
    let at = m.line.structure("T2").unwrap().position;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.run_steps(4);
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.state_mut().ready().unwrap().view3d.camera = Some(ohl_render::Camera {
        target: [at[0], at[1], at[2] + 11.0],
        distance: 32.0,
        yaw: -0.6,
        pitch: 12f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    });
    for _ in 0..200 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(h.state_mut().ready().unwrap().view3d.pending(), 0);
    save(&h.render().unwrap(), "equipment-in-3d");
    let r = h.state_mut().ready().unwrap();
    r.parts.open(&r.model);
    r.parts.show = crate::parts_bill::Show::Equipment;
    h.run_steps(4);
    let title = "Bill of materials: parts";
    let rect = crate::tests::tool_shots::window_rect(&h, title).unwrap();
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / 1500.0;
    save(
        &crate::tests::tool_shots::crop(&image, rect, ppp),
        "bom-equipment",
    );
}
