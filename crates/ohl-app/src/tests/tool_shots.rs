// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The windows the tools open, rendered as a user sees them (the tool
//! pages of the user guide and their review, decided 2026-11-14): with
//! `OHL_RENDER_PNG` naming a folder (and a GPU), each tool used on the
//! synthetic line as a click would, its window saved as a PNG
//! (`tool-<name>.png`; `OHL_RENDER_ONLY` a comma list of names), and
//! beside it `tool-<name>.txt`, every accessibility node in the window
//! (its controls as rendered). Made as `USER=tester`. Without it, the
//! test does nothing.

use super::*;

use crate::tools::Tool;

/// A tool window: its name and how it is opened on the synthetic line.
struct Shot {
    name: &'static str,
    /// The window's title (or its start).
    title: &'static str,
    open: fn(&mut Harness<'_, App>),
}

/// The position of structure `id`.
fn at(h: &mut Harness<'_, App>, id: &str) -> [f64; 3] {
    let r = h.state_mut().ready().unwrap();
    r.model.line.structure(id).unwrap().position
}

/// A point on the ground beside the line, between `a` and `b` and
/// `side` metres off it.
fn ground_by(h: &mut Harness<'_, App>, a: &str, b: &str, side: f64) -> [f64; 3] {
    let (pa, pb) = (at(h, a), at(h, b));
    let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
    let n = dx.hypot(dy).max(1e-9);
    let (x, y) = (
        (pa[0] + pb[0]) / 2.0 - dy / n * side,
        (pa[1] + pb[1]) / 2.0 + dx / n * side,
    );
    let r = h.state_mut().ready().unwrap();
    let z = r.model.ground_at(x, y).unwrap_or(pa[2]);
    [x, y, z]
}

const SHOTS: &[Shot] = &[
    Shot {
        name: "goto",
        title: "Go to structure",
        open: |h| use_tool(h, Tool::GoTo, Selection::Structure("T3".into()), None),
    },
    Shot {
        name: "station",
        title: "Place by station",
        open: |h| {
            // A suspension type into the span T1–T2: its wires clamped in.
            let at = ground_by(h, "T1", "T2", 1.0);
            use_tool(h, Tool::Station, Selection::None, Some(at));
            let r = h.state_mut().ready().unwrap();
            r.station.as_mut().unwrap().structure_type = Some("type-02".into());
        },
    },
    Shot {
        name: "station-split",
        title: "Place by station",
        open: |h| {
            // A dead-end type (both sets on strain strings) into the
            // span T1–T2: S1 and S2 split there.
            let at = ground_by(h, "T1", "T2", 1.0);
            use_tool(h, Tool::Station, Selection::None, Some(at));
            let r = h.state_mut().ready().unwrap();
            r.station.as_mut().unwrap().structure_type = Some("type-04".into());
        },
    },
    Shot {
        name: "station-move",
        title: "Move T3 by station",
        open: |h| {
            use_tool(h, Tool::Station, Selection::Structure("T3".into()), None);
            let r = h.state_mut().ready().unwrap();
            r.station.as_mut().unwrap().station = 700.0;
        },
    },
    Shot {
        name: "station-copies",
        title: "Copies of T2",
        open: |h| {
            use_tool(h, Tool::Station, Selection::Structure("T2".into()), None);
            let r = h.state_mut().ready().unwrap();
            let w = r.station.as_mut().unwrap();
            w.mode = crate::station_place::Mode::Copy;
            w.copies = crate::station_place::Copies::Every;
            w.from = 340.0;
            w.to = 1200.0;
            w.every = 100.0;
        },
    },
    Shot {
        name: "move",
        title: "Move structure T3",
        open: |h| use_tool(h, Tool::Move, Selection::Structure("T3".into()), None),
    },
    Shot {
        name: "delete",
        title: "Delete ",
        open: |h| use_tool(h, Tool::Delete, Selection::Structure("T3".into()), None),
    },
    Shot {
        name: "edit-structure",
        title: "Structure T2",
        open: |h| use_tool(h, Tool::Edit, Selection::Structure("T2".into()), None),
    },
    Shot {
        name: "edit-string",
        title: "Strings of set 1 of T2",
        open: |h| use_tool(h, Tool::Edit, string_at("T2", 1), None),
    },
    Shot {
        name: "edit-section",
        title: "Section S1",
        open: |h| {
            let span = Selection::Span {
                section: "S1".into(),
                span: 0,
            };
            use_tool(h, Tool::Edit, span, None);
        },
    },
    Shot {
        name: "edit-jumper",
        title: "Jumper J-T3-branch",
        open: |h| use_tool(h, Tool::Edit, Selection::Jumper("J-T3-branch".into()), None),
    },
    Shot {
        name: "edit-alignment-point",
        title: "Alignment point P2",
        open: |h| {
            let p = Selection::AlignmentPoint { id: "P2".into() };
            use_tool(h, Tool::Edit, p, None);
        },
    },
    Shot {
        name: "add-structure",
        title: "Add structure",
        open: |h| {
            let p = ground_by(h, "T4", "T5", 40.0);
            use_tool(h, Tool::AddStructure, Selection::None, Some(p));
        },
    },
    Shot {
        name: "add-string",
        title: "Add strings to T7",
        open: |h| use_tool(h, Tool::AddString, Selection::Structure("T7".into()), None),
    },
    Shot {
        name: "add-post",
        title: "Add post insulator to T7",
        open: |h| use_tool(h, Tool::AddPost, Selection::Structure("T7".into()), None),
    },
    Shot {
        name: "add-post-support",
        title: "Add post support",
        open: |h| {
            let p = ground_by(h, "T4", "T5", 40.0);
            use_tool(h, Tool::AddPost, Selection::None, Some(p));
        },
    },
    Shot {
        name: "add-alignment-point",
        title: "New alignment point",
        open: |h| {
            let p = ground_by(h, "T4", "T5", 40.0);
            use_tool(h, Tool::AddAlignment, Selection::None, Some(p));
        },
    },
    Shot {
        name: "new-alignment",
        title: "New alignment: its route",
        open: |h| {
            for side in [40.0, 80.0] {
                let p = ground_by(h, "T4", "T5", side);
                use_tool(h, Tool::NewAlignment, Selection::None, Some(p));
                h.get_by_label("Add the point").click();
                h.run();
            }
            press(h, egui::Key::Enter, egui::Modifiers::NONE);
        },
    },
    Shot {
        name: "new-alignment-point",
        title: "Point coordinates",
        open: |h| {
            let p = ground_by(h, "T4", "T5", 40.0);
            use_tool(h, Tool::NewAlignment, Selection::None, Some(p));
        },
    },
    Shot {
        name: "on-span",
        title: "On span 2 of S1",
        open: |h| {
            let (a, b) = (at(h, "T2"), at(h, "T3"));
            let mid = [
                (a[0] + b[0]) / 2.0,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
            ];
            let span = Selection::Span {
                section: "S1".into(),
                span: 1,
            };
            use_tool(h, Tool::OnSpan, span, Some(mid));
        },
    },
    Shot {
        name: "replace",
        title: "Replace structure T3 by type-02",
        // The type chosen in the picker first (as its test does): the
        // window that maps the wire points.
        open: |h| {
            crate::structure_picker::Picker::set_filter(&h.ctx, "type-02");
            use_tool(h, Tool::Replace, Selection::Structure("T3".into()), None);
            h.get_by_label("type-02").click();
            h.run();
            h.get_by_label("Choose").click();
            h.run();
        },
    },
    Shot {
        name: "measure-distance",
        title: "Measurements",
        open: |h| {
            for id in ["T2", "T3"] {
                let p = at(h, id);
                use_tool(
                    h,
                    Tool::MeasureDistance,
                    Selection::Structure(id.into()),
                    Some(p),
                );
            }
        },
    },
    Shot {
        name: "note",
        title: "Note",
        open: |h| {
            let p = at(h, "T2");
            use_tool(h, Tool::Note, Selection::Structure("T2".into()), Some(p));
        },
    },
    Shot {
        name: "follow",
        title: "Follow and snap",
        open: |h| {
            let p = at(h, "T2");
            use_tool(h, Tool::Follow, Selection::Structure("T2".into()), Some(p));
        },
    },
    Shot {
        name: "cross-section",
        title: "Cross-section",
        open: |h| {
            h.state_mut().ready().unwrap().open_cut_dialog();
            h.run();
        },
    },
    Shot {
        name: "inventory",
        title: "Inventory — tools",
        open: |h| {
            h.state_mut().ready().unwrap().inventory = true;
            h.run();
        },
    },
    // The help review's batch D4 (2026-12-06): the windows without a
    // picture yet.
    Shot {
        name: "link-point",
        title: "Link A1 of T2 to joint L10B",
        // L10B made an attach joint (as the link tests do), 4 m and more
        // from A1: the window asks how.
        open: |h| {
            use_tool(h, Tool::Link, attachment("T2", "A1"), None);
            h.state_mut().ready().unwrap().link_to_joint("L10B");
            h.run();
        },
    },
    Shot {
        name: "move-point",
        title: "Move A1 of T2 to joint A2",
        open: |h| {
            use_tool(h, Tool::MovePoint, attachment("T2", "A1"), None);
            h.state_mut().ready().unwrap().link_to_joint("A2");
            h.run();
        },
    },
    Shot {
        name: "edit-span-point",
        title: "Point L1 of S1",
        open: |h| {
            let p = Selection::SpanPoint {
                section: "S1".into(),
                label: "L1".into(),
            };
            use_tool(h, Tool::Edit, p, None);
            // Its advanced part open: every field, the forces across and
            // along too (roadmap O22 item 7).
            if let Some(crate::editors::Form::Span(f)) = &mut h.state_mut().ready().unwrap().editor
            {
                f.advanced = true;
            }
            h.run();
        },
    },
    Shot {
        name: "edit-measurement",
        title: "Distance tester",
        // A distance measured and kept, its window opened by Edit (the
        // Measurements panel closed).
        open: |h| {
            for id in ["T2", "T3"] {
                let p = at(h, id);
                use_tool(
                    h,
                    Tool::MeasureDistance,
                    Selection::Structure(id.into()),
                    Some(p),
                );
            }
            h.get_by_label("Keep").click();
            h.run_steps(6);
            let r = h.state_mut().ready().unwrap();
            r.measuring.open = false;
            let id = r.measuring.kept.first().expect("kept").ann.id.clone();
            r.measuring.edit(&id);
            h.run();
        },
    },
    Shot {
        name: "edit-lidar-points",
        title: "Edit LiDAR points",
        open: |h| {
            // The tool taken (the camera where it was), an area of four
            // corners clicked round the cloud's west half, Enter: the
            // window open with it; class 5, the preview counted.
            h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
            h.run();
            let o = h.state_mut().ready().unwrap().model.origin;
            for c in [[-40.0, -40.0], [-0.5, -40.0], [-0.5, 40.0], [-40.0, 40.0]] {
                use_tool(
                    h,
                    Tool::LidarEdit,
                    Selection::None,
                    Some([o[0] + c[0], o[1] + c[1], o[2]]),
                );
            }
            crate::tests::press(h, egui::Key::Enter, egui::Modifiers::NONE);
            let r = h.state_mut().ready().unwrap();
            let w = r.lidar_window.as_mut().unwrap();
            assert!(w.open, "Enter opens the window");
            w.selection.steps[0].filter.classes = Some(vec![5]);
            w.start(&r.model, true).unwrap();
            let t = std::time::Instant::now();
            while h
                .state_mut()
                .ready()
                .unwrap()
                .lidar_window
                .as_ref()
                .is_some_and(|w| w.job.is_some())
            {
                assert!(t.elapsed() < std::time::Duration::from_secs(60));
                std::thread::sleep(std::time::Duration::from_millis(20));
                h.run_steps(1);
            }
        },
    },
    Shot {
        name: "edit-lidar-points-clean",
        title: "Edit LiDAR points",
        open: |h| {
            // The tool taken, an area of three corners and Enter: the
            // window open; duplicates planted in the cloud found by the
            // Clean section.
            h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
            h.run();
            let o = h.state_mut().ready().unwrap().model.origin;
            for c in [[-40.0, -40.0], [40.0, -40.0], [40.0, 40.0]] {
                use_tool(
                    h,
                    Tool::LidarEdit,
                    Selection::None,
                    Some([o[0] + c[0], o[1] + c[1], o[2]]),
                );
            }
            crate::tests::press(h, egui::Key::Enter, egui::Modifiers::NONE);
            let r = h.state_mut().ready().unwrap();
            let w = r.lidar_window.as_mut().unwrap();
            assert!(w.open, "Enter opens the window");
            w.clean.start(&r.model).unwrap();
            let t = std::time::Instant::now();
            while h
                .state_mut()
                .ready()
                .unwrap()
                .lidar_window
                .as_ref()
                .is_some_and(|w| w.clean.search.is_some())
            {
                assert!(t.elapsed() < std::time::Duration::from_secs(60));
                std::thread::sleep(std::time::Duration::from_millis(20));
                h.run_steps(1);
            }
        },
    },
];

/// Attachment point `label` of structure `structure`.
fn attachment(structure: &str, label: &str) -> Selection {
    Selection::Point {
        structure: structure.into(),
        label: label.into(),
    }
}

/// The window whose title holds `title`: of the nodes so named,
/// the largest (the window, not its title bar).
pub(crate) fn window_rect(h: &Harness<'_, App>, title: &str) -> Option<egui::Rect> {
    h.query_all_by_label_contains(title)
        .map(|n| n.rect())
        .max_by(|a, b| a.area().total_cmp(&b.area()))
}

/// `image` (RGBA, `ppp` pixels per point) cut to `rect` and a margin.
pub(crate) fn crop(image: &image::RgbaImage, rect: egui::Rect, ppp: f32) -> image::RgbaImage {
    let m = 6.0;
    let x0 = ((rect.left() - m) * ppp).max(0.0) as u32;
    let y0 = ((rect.top() - m) * ppp).max(0.0) as u32;
    let x1 = (((rect.right() + m) * ppp) as u32).min(image.width());
    let y1 = (((rect.bottom() + m) * ppp) as u32).min(image.height());
    image::imageops::crop_imm(image, x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
        .to_image()
}

/// Every tool window as a PNG in `OHL_RENDER_PNG` (made as
/// `USER=tester`): the window alone (`tool-<name>.png`, the user guide's
/// pictures) and the whole screen (`screen-tool-<name>.png`, where it
/// opens).
#[test]
fn tool_windows_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    for shot in SHOTS {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|x| x == shot.name))
        {
            continue;
        }
        // Edit on a typed structure opens its type in the Structure
        // library: the Structure editor of an untyped one is shown.
        let name = format!("tool-shots-{}", shot.name);
        let model = match shot.name {
            "edit-structure" | "edit-span-point" | "edit-measurement" => synthetic_project(&name),
            // A cloud of 60 × 60 points around the line's origin.
            "edit-lidar-points" => {
                let (file, _) = crate::lidar_tests::project_with_cloud(&name, 60);
                crate::lidar_tests::load(&file)
            }
            // The same with duplicates planted.
            "edit-lidar-points-clean" => {
                let (file, _) = crate::lidar_tests::project_with_cloud(&name, 60);
                crate::lidar_window_tests::plant_duplicates(&file);
                crate::lidar_tests::load(&file)
            }
            // Joint L10B of type-02 an attach joint (only attach joints
            // take a link), as the link tests make it.
            "link-point" => typed_project_with(&name, |dir| {
                let p = dir.join("type-02.ohls");
                let text = std::fs::read_to_string(&p).unwrap().replacen(
                    "id = \"L10B\"\n",
                    "id = \"L10B\"\nkind = \"attach\"\n",
                    1,
                );
                std::fs::write(&p, text).unwrap();
            }),
            // On a ground: the height offered.
            "add-alignment-point" | "new-alignment" | "new-alignment-point" => {
                let mut model = typed_project(&name);
                let grid = |k: i32| f64::from(k) * 200.0 - 1000.0;
                let points: Vec<[f64; 3]> = (0..21 * 21)
                    .map(|k| [grid(k % 21), grid(k / 21), 500.0])
                    .collect();
                let ground = ohl_terrain::Terrain::from_xyz(&points, None).unwrap();
                model.ground = Some(ground.into());
                model.ground_tiles = None;
                model
            }
            _ => typed_project(&name),
        };
        // A post's window is taller than the others: its buttons in the
        // picture too.
        let height = if shot.name == "add-post" {
            1100.0
        } else {
            900.0
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1300.0, height))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        harness.run();
        (shot.open)(&mut harness);
        harness.run_steps(6);
        let image = harness.render().unwrap();
        let save = |name: String, image: &image::RgbaImage| {
            let path = dir.join(name);
            crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        };
        save(format!("screen-tool-{}.png", shot.name), &image);
        let ppp = image.width() as f32 / 1300.0;
        // The window alone; a page docked in the layout (the Structure
        // editor): the whole screen.
        let rect = window_rect(&harness, shot.title).filter(|r| r.area() > 20_000.0);
        match rect {
            Some(rect) => save(format!("tool-{}.png", shot.name), &crop(&image, rect, ppp)),
            None => save(format!("tool-{}.png", shot.name), &image),
        }
        // Beside it, every accessibility node in the window (role, label,
        // value): its controls counted from the window as rendered (the
        // help review's question 7).
        let nodes = super::help_shots::nodes(&harness, rect.unwrap_or(egui::Rect::EVERYTHING));
        std::fs::write(
            dir.join(format!("tool-{}.txt", shot.name)),
            format!("{}\n{nodes}", shot.title),
        )
        .unwrap();
    }
}

/// What the tools draw in the 3D view while they are used, as PNGs in
/// `OHL_RENDER_PNG` (made as `USER=tester`; `OHL_RENDER_ONLY` as above):
/// `add-jumper-drawn.png`, a jumper's two ends picked, drawn as String
/// wire's points while its window is open; `on-span-drawn.png`, the On
/// span window's place drawn on the wire, a line down to the ground
/// (decided 2026-12-11). The 3D view cut out around what is drawn, the
/// window beside it.
#[test]
fn tools_drawn_in_3d_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    type Open = fn(&mut Harness<'_, App>) -> (Vec<[f64; 3]>, f64, &'static str);
    let shots: [(&str, Open); 4] = [
        ("add-jumper-drawn", |h| {
            use_tool(h, Tool::AddJumper, string_at("T5", 1), None);
            use_tool(h, Tool::AddJumper, string_at("T5", 11), None);
            let r = h.state_mut().ready().unwrap();
            (r.view3d.draft.clone(), 26.0, "New jumper")
        }),
        ("on-span-drawn", |h| {
            let points = {
                let r = h.state_mut().ready().unwrap();
                r.model.shape("S1", r.case).unwrap().spans[1].points.clone()
            };
            let on = crate::scene::at_fraction(&points, 0.35).unwrap();
            let r = h.state_mut().ready().unwrap();
            r.hotbar.hold(Tool::OnSpan);
            r.use_tool(crate::selection::Use {
                target: Selection::Span {
                    section: "S1".into(),
                    span: 1,
                },
                at: Some(on),
                on: Some(on),
            });
            h.run();
            let r = h.state_mut().ready().unwrap();
            let g = &r.view3d.ghost;
            let mut around = g.points.clone();
            around.extend(g.drops.iter().map(|d| d[1]));
            (around, 45.0, "On span")
        }),
        ("station-drawn", |h| {
            // The cursor between T1 and T2, 1 m off the line (snapped onto
            // it); a click there opens the window.
            let at = ground_by(h, "T1", "T2", 1.0);
            let r = h.state_mut().ready().unwrap();
            r.hotbar.hold(Tool::Station);
            r.use_tool(crate::selection::Use {
                target: Selection::None,
                at: Some(at),
                on: None,
            });
            h.run();
            let r = h.state_mut().ready().unwrap();
            let mut around = r.view3d.ghost.points.clone();
            around.extend(r.view3d.ghost.lines.iter().flatten().copied());
            (around, 120.0, "Place by station")
        }),
        ("station-copies-drawn", |h| {
            // Copies of T2 every 100 m from 100 m after it: four drawn
            // before they are placed.
            use_tool(h, Tool::Station, Selection::Structure("T2".into()), None);
            let r = h.state_mut().ready().unwrap();
            let w = r.station.as_mut().unwrap();
            w.mode = crate::station_place::Mode::Copy;
            w.every = 100.0;
            w.pick(&r.model, "T2");
            w.copies = crate::station_place::Copies::Every;
            w.to = w.from + 300.0;
            h.run();
            let r = h.state_mut().ready().unwrap();
            let mut around = r.view3d.ghost.points.clone();
            around.push(r.model.line.structure("T2").unwrap().position);
            (around, 520.0, "Copies of T2")
        }),
    ];
    for (name, open) in shots {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|x| x == name))
        {
            continue;
        }
        // On the survey: the ground under the wires (Place by station:
        // the typed line, its types' outlines drawn).
        let model = if name.starts_with("station-") {
            typed_project(&format!("tool-shots-{name}"))
        } else {
            synthetic_project_on_ground(&format!("tool-shots-{name}"))
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1300.0, 900.0))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        harness.run();
        harness.state_mut().show_tab(crate::app::Tab::View3d);
        harness.run();
        let (around, distance, title) = open(&mut harness);
        assert!(!around.is_empty(), "{name}: nothing drawn");
        {
            let r = harness.state_mut().ready().unwrap();
            let n = around.len() as f64;
            let centre = [0, 1, 2].map(|k| around.iter().map(|p| p[k]).sum::<f64>() / n);
            // Looking across the line (at right angles to its first span).
            let (a, b) = (
                r.model.line.structures[0].position,
                r.model.line.structures[1].position,
            );
            let along = (b[1] - a[1]).atan2(b[0] - a[0]);
            let cam = r.view3d.camera.as_mut().expect("a camera");
            cam.distance = distance;
            cam.yaw = along - std::f64::consts::FRAC_PI_2;
            cam.pitch = 0.25;
            // What is drawn a quarter of the view left of its middle: the
            // window opens over the right half.
            let rect = r.view3d.rect.expect("the 3D view drawn");
            let wide = 2.0 * distance * (cam.fov_y / 2.0).tan() * f64::from(rect.aspect_ratio());
            let right = [-cam.yaw.sin(), cam.yaw.cos()];
            cam.target = [
                centre[0] + 0.25 * wide * right[0],
                centre[1] + 0.25 * wide * right[1],
                centre[2],
            ];
        }
        for _ in 0..30 {
            harness.step();
        }
        // Place by station: the pointer on the place, the cursor snapped
        // there with its station.
        if name == "station-drawn" {
            // (No ground in the typed line: the pointer meets the plane
            // through the camera's target, put at the base's height.)
            let r = harness.state_mut().ready().unwrap();
            let p = r.view3d.ghost.points[0];
            r.view3d.camera.as_mut().unwrap().target[2] = p[2];
            harness.step();
            let r = harness.state_mut().ready().unwrap();
            let (rect, cam) = (r.view3d.rect.unwrap(), r.view3d.camera.unwrap());
            let size = [f64::from(rect.width()), f64::from(rect.height())];
            let (q, _) = cam.project(p, size).unwrap();
            harness.event(egui::Event::PointerMoved(
                rect.min + egui::vec2(q[0] as f32 + 3.0, q[1] as f32 - 2.0),
            ));
            for _ in 0..10 {
                harness.step();
            }
        }
        harness.run_steps(6);
        let image = harness.render().unwrap();
        let ppp = image.width() as f32 / 1300.0;
        let view = harness
            .state_mut()
            .ready()
            .unwrap()
            .view3d
            .rect
            .expect("the 3D view drawn");
        // The view and the window over it.
        let rect = window_rect(&harness, title).map_or(view, |w| view.union(w));
        let path = dir.join(format!("{name}.png"));
        let cut = crop(&image, rect, ppp);
        crate::write_png(&path, cut.width(), cut.height(), cut.as_raw()).unwrap();
    }
}
