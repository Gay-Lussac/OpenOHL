// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The windows of the help pages' loads, weather, sagging and settings
//! (help pages' pattern § 2, the help review of 2026-12-06), rendered as a
//! user sees them: with `OHL_RENDER_PNG` naming a folder (and a GPU), each
//! window opened on the synthetic line, saved as PNGs a page at a time
//! (`help-<name>-<k>.png`; `OHL_RENDER_ONLY` a comma list of names), and
//! beside them `help-<name>.txt`: the window's rectangle and every
//! accessibility node in it (role, label, value) page by page — the
//! controls counted from the window as rendered (the review's question 7).
//! Made as `USER=tester`. Without it, the test does nothing.

use std::fmt::Write as _;

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

/// A window: its name, title, how it is opened (and filled in) on the
/// synthetic line, and how many pages of it are saved.
struct Shot {
    name: &'static str,
    title: &'static str,
    open: fn(&mut Harness<'_, App>),
    pages: usize,
}

/// The test plugin `name` (`plugins/tests/<name>`) in use, when built.
fn plugin(h: &mut Harness<'_, App>, name: &str) -> bool {
    let dir = root().join("plugins/tests").join(name);
    let built = ohl_plugins::Manifest::load(&dir).is_ok_and(|m| m.entry_path().is_file());
    if !built {
        eprintln!("skipping: plugins/tests/{name} not built");
        return false;
    }
    let app = h.state_mut();
    app.plugins = crate::plugins::Plugins::load(None, None);
    app.plugins.folders = vec![dir];
    app.plugins.refresh();
    h.run();
    true
}

/// Runs `h` until `done` or 60 s.
fn until(h: &mut Harness<'_, App>, done: impl Fn(&mut crate::app::Ready) -> bool) {
    // A few frames first: the window starts its job (or takes the click)
    // in a frame of its own.
    h.run_steps(4);
    let started = std::time::Instant::now();
    while !done(h.state_mut().ready().unwrap()) && started.elapsed().as_secs() < 60 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(6);
}

const SHOTS: &[Shot] = &[
    Shot {
        name: "load-cases-per-group",
        title: "Load cases per group",
        open: |h| {
            h.state_mut().ready().unwrap().structure_groups.open = true;
            h.run();
            // A group made, its sections shown (one step of the line).
            h.get_by_label("New group").click();
            h.run();
        },
        pages: 4,
    },
    Shot {
        name: "load-case-library",
        title: "Load cases",
        open: |h| {
            h.state_mut().ready().unwrap().open_page = Some((
                crate::app::Tab::Library(crate::library::LibraryKind::LoadCases),
                None,
            ));
            h.run();
            h.run();
            // The case with wind: its every section shown.
            if let Some(n) = h.query_by_label("wind") {
                n.click();
            }
            h.run();
            // A rule of section 4 shown (the form only; nothing saved).
            if let Some(n) = h.query_by_label("Add a rule") {
                n.click();
            }
            h.run();
        },
        pages: 6,
    },
    Shot {
        name: "weather-case-groups",
        title: "Weather case groups",
        open: |h| {
            h.state_mut().ready().unwrap().case_groups.show();
            h.run();
            h.get_by_label("New group").click();
            h.run();
            h.get_by_label_contains("Cases (").click();
            h.run();
            for c in ["glaze ice", "rime ice + wind"] {
                if let Some(n) = h.query_by_label(c) {
                    n.click();
                    h.run();
                }
            }
        },
        pages: 1,
    },
    Shot {
        name: "merge-cases",
        title: "Merge duplicate weather cases",
        // A copy of the everyday case under another name (for the
        // picture only; nothing is merged).
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut copy = r.model.cases[0].clone();
            copy.case.name = "everyday (copy)".into();
            r.model.cases.push(copy);
            r.merge_cases.open = true;
        },
        pages: 1,
    },
    Shot {
        name: "display-weather-cases",
        title: "Display weather cases",
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let shown = r.model.shown(r.case);
            r.display_window = Some(crate::app::DisplayWindow {
                ticks: (0..r.model.cases.len())
                    .map(|k| shown.contains(&k))
                    .collect(),
                mode: r.model.cases_shown,
            });
        },
        pages: 1,
    },
    Shot {
        name: "creep-stretch",
        title: "Creep-Stretch",
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut cs = r.model.line.creep_stretch.clone();
            if cs.creep_case.is_none() {
                cs.creep_case = Some("everyday".into());
            }
            if cs.load_cases.is_empty() {
                cs.load_cases = vec!["glaze ice".into(), "high wind".into()];
            }
            // A time at high temperature (invented values).
            if cs.hot.is_empty() {
                cs.hot = vec![ohl_line::condition::HotStage {
                    temperature: 100.0,
                    hours: 500.0,
                }];
            }
            r.creep_stretch_window = Some(cs);
        },
        pages: 1,
    },
    Shot {
        name: "bimetallic",
        title: "Bimetallic conductor model",
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.bimetallic_window = Some(r.model.line.bimetallic);
        },
        pages: 1,
    },
    Shot {
        name: "calculation-options",
        title: "Calculation options",
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.solver_window = Some(r.model.line.solver);
            h.run();
            // Its folded part unfolded: scrolled into view, clicked, and
            // back to the top.
            let at = egui::pos2(300.0, 300.0);
            wheel(h, at, -5000.0);
            if let Some(n) = h.query_by_label("Wind at an angle on the wires") {
                n.click();
            }
            h.run_steps(6);
            wheel(h, at, 5000.0);
        },
        pages: 7,
    },
    Shot {
        name: "default-values",
        title: "Default values",
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.defaults_window = Some((r.model.line.defaults, None));
        },
        pages: 5,
    },
    Shot {
        name: "route-parameters",
        title: "Parameters per route",
        open: |h| {
            // The second route given its own set, its calculation options
            // otherwise than the line's (O17, C3).
            let r = h.state_mut().ready().unwrap();
            if let Some(id) = r.model.line.routes.get(1).map(|x| x.id.clone()) {
                let mut p = r.model.line.parameters();
                p.solver.blocks = ohl_line::InTheBlocks::EqualH;
                let command = r
                    .model
                    .editing
                    .as_ref()
                    .unwrap()
                    .session
                    .route_parameters_command(&id, Some(p))
                    .unwrap();
                r.perform(crate::edit::Action::Command {
                    what: "route parameters".into(),
                    command,
                });
            }
            r.route_parameters.open = true;
        },
        pages: 1,
    },
    Shot {
        name: "design-code",
        title: "Design code",
        open: |h| {
            plugin(h, "code-presets");
            let r = h.state_mut().ready().unwrap();
            r.design_code.open = true;
            r.design_code.plugin = Some(root().join("plugins/tests/code-presets"));
            r.design_code.file_name = "code-presets".into();
            r.design_code.params = Some(PathBuf::from("my-parameters.toml"));
        },
        pages: 1,
    },
    Shot {
        name: "presets",
        title: "Presets of code-presets",
        open: |h| {
            plugin(h, "code-presets");
            let r = h.state_mut().ready().unwrap();
            r.preset_editor.open_on(
                "code-presets",
                Some(root().join("plugins/tests/code-presets")),
            );
            until(h, |r| {
                !r.rule_editor.presets.busy() && !r.preset_editor.reading()
            });
        },
        pages: 1,
    },
    Shot {
        name: "wire-colours",
        title: "Wire colours from a plugin",
        open: |h| {
            if !plugin(h, "wire-colours") {
                return;
            }
            h.state_mut().ready().unwrap().wire_colours.show();
            h.run();
            h.get_by_label("Ask the plugin").click();
            until(h, |r| !r.wire_colours.asking());
        },
        pages: 1,
    },
];

/// A node's rectangle in points; none for a node without bounds.
pub(super) fn rect_of(h: &Harness<'_, App>, n: &egui_kittest::Node<'_>) -> Option<egui::Rect> {
    let b = n.accesskit_node().bounding_box()?;
    let ppp = h.ctx.pixels_per_point();
    Some(egui::Rect::from_min_max(
        egui::pos2(b.x0 as f32 / ppp, b.y0 as f32 / ppp),
        egui::pos2(b.x1 as f32 / ppp, b.y1 as f32 / ppp),
    ))
}

/// The window titled `title`: of the nodes so named, the largest; none
/// (a page of the dock): the whole screen.
pub(super) fn window_rect(h: &Harness<'_, App>, title: &str) -> egui::Rect {
    h.query_all_by_label(title)
        .filter_map(|n| rect_of(h, &n))
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .filter(|r| r.width() > 200.0)
        .unwrap_or(egui::Rect::EVERYTHING)
}

/// Every node whose centre is inside `within`, in the tree's order: role,
/// label, value.
pub(super) fn nodes(h: &Harness<'_, App>, within: egui::Rect) -> String {
    let mut out = String::new();
    for n in h.query_all(egui_kittest::kittest::By::new()) {
        let Some(r) = rect_of(h, &n) else {
            continue;
        };
        if !within.contains(r.center()) {
            continue;
        }
        let a = n.accesskit_node();
        let role = a.role();
        if matches!(
            role,
            Role::GenericContainer | Role::Window | Role::ScrollView
        ) {
            continue;
        }
        let label = a.label().unwrap_or_default();
        let value = a.value().unwrap_or_default();
        if label.is_empty() && value.is_empty() && role == Role::Label {
            continue;
        }
        let _ = writeln!(out, "{role:?}\t{label}\t{value}");
    }
    out
}

/// Turns the mouse wheel over `at`, `dy` points.
fn wheel(h: &mut Harness<'_, App>, at: egui::Pos2, dy: f32) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    });
    h.run_steps(4);
}

/// The help pages' windows as PNGs in `OHL_RENDER_PNG`, with their nodes.
#[test]
fn help_windows_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    for shot in SHOTS {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|x| x == shot.name))
        {
            continue;
        }
        let mut h = Harness::builder()
            .with_size(egui::vec2(1300.0, 980.0))
            .wgpu()
            .build_eframe(|cc| {
                App::with_model(
                    synthetic_project(&format!("help-shots-{}", shot.name)),
                    cc.wgpu_render_state.clone(),
                )
            });
        h.run();
        (shot.open)(&mut h);
        h.run_steps(8);
        let rect = window_rect(&h, shot.title);
        let ppp = h.ctx.pixels_per_point();
        let mut text = format!(
            "{}\nwindow {:.0} {:.0} {:.0} {:.0} (points; pixels per point {ppp})\n",
            shot.title,
            rect.left(),
            rect.top(),
            rect.right(),
            rect.bottom()
        );
        let body = if rect == egui::Rect::EVERYTHING {
            egui::pos2(900.0, 500.0)
        } else {
            egui::pos2(rect.center().x, rect.top() + 200.0)
        };
        for k in 1..=shot.pages {
            if k > 1 {
                // The library's form is long: smaller steps.
                let step = if shot.name == "load-case-library" {
                    -280.0
                } else {
                    -500.0
                };
                wheel(&mut h, body, step);
            }
            // The pointer out of the picture.
            h.event(egui::Event::PointerGone);
            h.run_steps(2);
            let image = h.render().unwrap();
            let path = dir.join(format!("help-{}-{k}.png", shot.name));
            crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
            let rect = window_rect(&h, shot.title);
            let _ = writeln!(text, "--- page {k}");
            text.push_str(&nodes(&h, rect));
        }
        std::fs::write(dir.join(format!("help-{}.txt", shot.name)), text).unwrap();
    }
}

/// The section window's Sagging panel, its table calculated, as
/// `help-sagging.png` (and its nodes).
#[test]
fn sagging_panel_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    if only
        .as_deref()
        .is_some_and(|o| !o.split(',').any(|x| x == "sagging"))
    {
        return;
    }
    let dir = PathBuf::from(dir);
    let model = synthetic_project("help-shots-sagging");
    let id = model.line.sections[0].id.clone();
    let t = model.line.sections[0].stringing.temperature();
    let mut h = Harness::builder()
        .with_size(egui::vec2(980.0, 620.0))
        .wgpu()
        .build_ui_state(
            move |ui, m: &mut model::Model| {
                egui::ScrollArea::both().show(ui, |ui| {
                    crate::sagging_panel::ui(ui, m, &id, t);
                });
            },
            model,
        );
    h.run();
    h.get_by_label("Sagging").click();
    h.run();
    h.get_by_label("transit at the back support,").click();
    h.run();
    h.get_by_label("Calculate").click();
    h.run();
    h.event(egui::Event::PointerGone);
    h.run_steps(4);
    let image = h.render().unwrap();
    crate::write_png(
        &dir.join("help-sagging.png"),
        image.width(),
        image.height(),
        image.as_raw(),
    )
    .unwrap();
    let mut text = String::from("Sagging\n");
    for n in h.query_all(egui_kittest::kittest::By::new()) {
        let a = n.accesskit_node();
        let _ = writeln!(
            text,
            "{:?}\t{}\t{}",
            a.role(),
            a.label().unwrap_or_default(),
            a.value().unwrap_or_default()
        );
    }
    std::fs::write(dir.join("help-sagging.txt"), text).unwrap();
}
