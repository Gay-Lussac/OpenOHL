// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The electrical, thermal and analysis windows against their help (the
//! help review's batch D1, decided 2026-12-06: "Unless it's very critical
//! go ahead with recommendations"): the windows that had no help entry —
//! Buildings (fields), Line parameters, Thermal rating (each of its four
//! pages), Ice shedding, String checks, As-built wires, Performed checks
//! — open their own page of the manual with their **Title: user guide ↗**,
//! at a section that is a heading of it. With `OHL_RENDER_PNG` naming a
//! folder (and a GPU), every window of the batch is rendered as a user
//! sees it — the window alone: its Setup as it opens, *How it is
//! computed* opened, its Setup a page at a time with its *Model* opened,
//! its Results after a run — with the controls it shows, read from its
//! accessibility tree (`<name>-controls.txt`: role, label, value), to
//! count them against the page (the review's question 7;
//! `OHL_RENDER_ONLY` a comma list of names). Made as `USER=tester`.

use std::fmt::Write as _;

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

/// The anchors of the headings of the manual's page `page` (mdBook's:
/// lower case, spaces as `-`, punctuation dropped).
fn anchors_of(page: &str) -> Vec<String> {
    std::fs::read_to_string(root().join(format!("docs/{page}.md")))
        .unwrap_or_else(|e| panic!("docs/{page}.md: {e}"))
        .lines()
        .filter_map(|l| l.strip_prefix('#'))
        .map(|h| {
            h.trim_start_matches('#')
                .trim()
                .to_lowercase()
                .chars()
                .filter_map(|c| match c {
                    ' ' => Some('-'),
                    c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// Clicks **`title`: user guide ↗** in `h`: it opens page `guide.0` at
/// section `guide.1`, a heading of that page.
fn opens(h: &mut Harness<'_, App>, title: &str, guide: (&str, &str)) {
    let label = format!("{title}: user guide ↗");
    h.get_by_label(&label).scroll_to_me();
    h.run();
    h.get_by_label(&label).click();
    h.run();
    let said = crate::help::guide_outcome(&h.ctx, title)
        .expect("clicked")
        .unwrap_or_else(|e| panic!("{title}: {e}"));
    let name = guide.0.rsplit('/').next().unwrap();
    assert!(said.contains(name), "{title}: {said}");
    assert!(said.contains(guide.1), "{title}: {said}");
    let anchors = anchors_of(guide.0);
    assert!(
        anchors.iter().any(|a| a == guide.1),
        "{title}: #{} not a heading of {}: {anchors:?}",
        guide.1,
        guide.0
    );
}

fn harness(model: model::Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// Each window of the batch that had no help entry opens its own page
/// at its own section; the Thermal rating window the section of the
/// page shown.
#[test]
fn each_window_opens_its_own_page() {
    let mut h = harness(synthetic_project("help-d1-windows"));
    type Open = fn(&mut crate::app::Ready);
    type Close = fn(&mut crate::app::Ready);
    let windows: [(&str, Open, Close, (&str, &str)); 6] = [
        (
            "Buildings (fields)",
            |r| r.building_fields.show(r.case),
            |r| r.building_fields.open = false,
            crate::building_fields::HELP,
        ),
        (
            "Line parameters",
            |r| r.line_parameters.show(r.case),
            |r| r.line_parameters.open = false,
            crate::line_parameters::HELP,
        ),
        (
            "Ice shedding",
            |r| r.ice_shedding.show(&r.model),
            |r| r.ice_shedding.open = false,
            crate::ice_shedding::HELP,
        ),
        (
            "String checks",
            |r| r.string_checks.show(&r.model),
            |r| r.string_checks.open = false,
            crate::string_checks::HELP,
        ),
        (
            "As-built wires",
            |r| r.wirefit.open = true,
            |r| r.wirefit.open = false,
            crate::wirefit::HELP,
        ),
        (
            "Performed checks",
            |r| r.check_library.show(),
            |r| r.check_library.open = false,
            crate::check_library::HELP,
        ),
    ];
    for (title, open, close, guide) in windows {
        open(h.state_mut().ready().unwrap());
        h.run();
        h.run();
        opens(&mut h, title, guide);
        close(h.state_mut().ready().unwrap());
        h.run();
    }
    for page in crate::thermal::Page::ALL {
        {
            let r = h.state_mut().ready().unwrap();
            r.thermal.show(&r.model);
            r.thermal.page = page;
        }
        h.run();
        h.run();
        opens(&mut h, "Thermal rating", page.help());
    }
}

/// A window to render: its name, its title, the project, how it is
/// opened, when its run ended (`None`: no run, its Results tab as it
/// is).
pub(super) struct Shot {
    pub(super) name: &'static str,
    pub(super) title: &'static str,
    pub(super) project: fn(&str) -> model::Model,
    pub(super) open: fn(&mut Harness<'_, App>),
    pub(super) done: Option<fn(&mut crate::app::Ready) -> bool>,
}

fn synthetic_of(_: &str) -> model::Model {
    synthetic()
}

fn shielded_of(_: &str) -> model::Model {
    crate::tests::shielded()
}

fn cloud_of(name: &str) -> model::Model {
    let (file, _) = crate::lidar_tests::project_with_cloud(name, 20);
    crate::lidar_tests::load(&file)
}

/// The synthetic line with the example's LiDAR tile (its wires, ground
/// and vegetation) as the project's point cloud.
pub(super) fn example_cloud(name: &str) -> model::Model {
    let first = crate::tests::synthetic_project(name);
    let file = first.sources.file.clone();
    drop(first);
    let tile = root().join("examples/synthetic-line/synthetic-lidar.las");
    let budget = ohl_core::budget::Budget::new();
    let mut points = Vec::new();
    ohl_lidar::for_each_record(&[tile], None, &budget, |p| points.push(*p)).unwrap();
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, points, &budget)
        .unwrap();
    crate::lidar_tests::load(&file)
}

/// The double circuit of the electrical examples (copied to a folder of
/// its own: a field plan may be written beside it).
fn double_circuit(name: &str) -> model::Model {
    let dir = crate::tests::place(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ex = root().join("examples/electrical");
    for f in ["double-circuit.ohl.json", "wires.ohlw"] {
        std::fs::copy(ex.join(f), dir.join(f)).unwrap();
    }
    solved_all(
        model::load(
            Sources {
                file: dir.join("double-circuit.ohl.json"),
                library: Some(dir.join("wires.ohlw")),
                user: Some("tester".into()),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap(),
    )
}

/// The test plugin `name` (`plugins/tests/<name>`) in use; false when it
/// is not built.
fn test_plugin(h: &mut Harness<'_, App>, name: &str) -> bool {
    let dir = root().join("plugins").join(name);
    let built = ohl_plugins::Manifest::load(&dir).is_ok_and(|m| m.entry_path().is_file());
    if !built {
        eprintln!("skipping: plugins/{name} not built");
        return false;
    }
    let app = h.state_mut();
    app.plugins = crate::plugins::Plugins::load(None, None);
    app.plugins.folders = vec![dir];
    app.plugins.refresh();
    h.run();
    true
}

/// Frames until nothing asks for another one at once, 60 s at most. A project
/// with a point cloud draws again as long as nodes are being read, and on a
/// busy computer that is more frames than `Harness::run` allows (2026-12-27);
/// a window that never stops asking still fails, with what asked.
pub(super) fn settle(h: &mut Harness<'_, App>) {
    let started = std::time::Instant::now();
    while let Err(e) = h.try_run() {
        assert!(started.elapsed().as_secs() < 60, "no rest in 60 s: {e}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Runs `h` until `done` (180 s at most).
pub(super) fn until(h: &mut Harness<'_, App>, done: impl Fn(&mut crate::app::Ready) -> bool) {
    h.run_steps(4);
    let started = std::time::Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(started.elapsed().as_secs() < 180, "no result in 180 s");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(6);
}

/// The example line's ice shedding rules (invented factors).
fn ice_rules() -> Vec<ohl_clearance::ice_shedding::IceSheddingRule> {
    ohl_clearance::rules::RuleSet::load(
        &root().join("examples/synthetic-line/ice-shedding-rules.ohlr"),
    )
    .unwrap()
    .ice_shedding_rules
}

pub(super) const SHOTS: &[Shot] = &[
    Shot {
        name: "building-fields",
        title: "Buildings (fields)",
        project: cloud_of,
        open: |h| {
            if !test_plugin(h, "tests/field-presets") {
                return;
            }
            let r = h.state_mut().ready().unwrap();
            r.building_fields.show(r.case);
        },
        done: Some(|r| r.building_fields.job.result.is_some()),
    },
    Shot {
        name: "line-parameters",
        title: "Line parameters",
        project: double_circuit,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.line_parameters.show(r.case);
        },
        done: Some(|r| r.line_parameters.job.result.is_some()),
    },
    Shot {
        name: "lightning-shielding",
        title: "Lightning shielding",
        project: shielded_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.lightning.show(&r.model);
            r.lightning.rules = ohl_clearance::rules::RuleSet::load(
                &root().join("examples/lightning/shielded-line.lightning-rules.ohlr"),
            )
            .unwrap()
            .lightning_rules;
        },
        done: Some(|r| r.lightning.job.result.is_some()),
    },
    Shot {
        name: "thermal-ampacity",
        title: "Thermal rating",
        project: synthetic_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.thermal.show(&r.model);
        },
        done: None,
    },
    Shot {
        name: "thermal-temperature",
        title: "Thermal rating",
        project: synthetic_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.thermal.show(&r.model);
            r.thermal.page = crate::thermal::Page::Temperature;
            r.thermal.current = Some(900.0);
        },
        done: None,
    },
    Shot {
        name: "thermal-step",
        title: "Thermal rating",
        project: synthetic_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.thermal.show(&r.model);
            r.thermal.page = crate::thermal::Page::Step;
            r.thermal.current = Some(1200.0);
        },
        done: None,
    },
    Shot {
        name: "thermal-clearance",
        title: "Thermal rating",
        project: synthetic_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.thermal.show(&r.model);
            r.thermal.page = crate::thermal::Page::Clearance;
            r.thermal.mode = crate::thermal::ClearanceMode::AtCurrent;
            r.thermal.current = Some(900.0);
        },
        done: Some(|r| {
            r.thermal.poll();
            !r.thermal.running() && r.thermal.checks.is_some()
        }),
    },
    Shot {
        name: "galloping",
        title: "Galloping ellipses",
        project: synthetic_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.galloping.show(&r.model, r.case);
        },
        done: Some(|r| r.galloping.job.result.is_some()),
    },
    Shot {
        name: "ice-shedding",
        title: "Ice shedding",
        project: synthetic_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.ice_shedding.show(&r.model);
            r.ice_shedding.rules = ice_rules();
        },
        done: Some(|r| r.ice_shedding.job.result.is_some()),
    },
    Shot {
        name: "wire-tensions",
        title: "Wire tensions",
        project: synthetic_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.wire_tensions.show(&r.model);
            r.wire_tensions.rules = vec![ohl_clearance::tension::TensionRule {
                factor: 0.2,
                ..ohl_clearance::tension::TensionRule::blank("invented 0.2")
            }];
        },
        done: Some(|r| r.wire_tensions.job.result.is_some()),
    },
    Shot {
        name: "string-checks",
        title: "String checks",
        project: synthetic_of,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.string_checks.show(&r.model);
        },
        done: Some(|r| r.string_checks.job.result.is_some()),
    },
    Shot {
        name: "vegetation",
        title: "Vegetation and danger trees",
        project: example_cloud,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.vegetation.show(0);
            r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(8.0);
        },
        done: Some(|r| matches!(r.vegetation.result(), (Some(_), false))),
    },
    Shot {
        name: "as-built-wires",
        title: "As-built wires",
        project: example_cloud,
        open: |h| h.state_mut().ready().unwrap().wirefit.open = true,
        done: Some(|r| matches!(r.wirefit.result(), (Some(_), false))),
    },
    Shot {
        name: "performed-checks",
        title: "Performed checks",
        project: synthetic_project,
        // An ice shedding run saved on the line (the example's invented
        // rules), then the library.
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.ice_shedding.show(&r.model);
                r.ice_shedding.rules = ice_rules();
            }
            h.run();
            crate::tests::run_in(h, "Ice shedding").click_accesskit();
            until(h, |r| r.ice_shedding.job.result.is_some());
            h.get_by_label("Save in Performed checks").scroll_to_me();
            h.run();
            // The name: the text field on the Save row.
            let row = h
                .get_by_label("Save in the library of performed checks as")
                .rect();
            h.query_all_by_role(Role::TextInput)
                .find(|n| (n.rect().center().y - row.center().y).abs() < 8.0)
                .expect("the name field on the Save row")
                .focus();
            h.run();
            h.event(egui::Event::Text("Ice shedding, every span".into()));
            h.run();
            h.get_by_label("Save in Performed checks").click();
            h.run_steps(4);
            let r = h.state_mut().ready().unwrap();
            let id = r.model.session().unwrap().reports()[0].id.clone();
            r.ice_shedding.open = false;
            r.check_library.show();
            r.check_library.select(&id);
        },
        done: None,
    },
];

/// The roles of the controls a user works.
const CONTROLS: [Role; 9] = [
    Role::Button,
    Role::CheckBox,
    Role::RadioButton,
    Role::ComboBox,
    Role::TextInput,
    Role::SpinButton,
    Role::Slider,
    Role::Tab,
    Role::Link,
];

/// The controls whose centre is in `rect`, top to bottom, as `role:
/// label = value` lines; those in `seen` left out (and added).
fn controls(h: &Harness<'_, App>, title: &str, rect: egui::Rect, seen: &mut Vec<String>) -> String {
    let mut found: Vec<(f32, f32, String)> = Vec::new();
    for role in CONTROLS {
        for n in h.query_all_by_role(role) {
            let r = n.rect();
            if !rect.contains(r.center()) {
                continue;
            }
            let a = n.accesskit_node();
            // The window's own controls, not those of a panel behind it.
            let mut up = a.parent();
            let mut inside = false;
            while let Some(p) = up {
                if p.label().is_some_and(|l| l == title) {
                    inside = true;
                    break;
                }
                up = p.parent();
            }
            if !inside {
                continue;
            }
            let label = a.label().unwrap_or_default();
            let value = a.value().map(|v| format!(" = {v}")).unwrap_or_default();
            found.push((r.top(), r.left(), format!("{role:?}: {label}{value}")));
        }
    }
    found.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
    let mut out = String::new();
    for (_, _, line) in found {
        if !seen.contains(&line) {
            out.push_str(&line);
            out.push('\n');
            seen.push(line);
        }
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

/// The window `title` alone, saved as `dir`/`name`.png.
fn save(h: &mut Harness<'_, App>, dir: &Path, name: &str, title: &str) -> egui::Rect {
    h.event(egui::Event::PointerGone);
    h.run_steps(2);
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / h.ctx.content_rect().width();
    let rect = super::tool_shots::window_rect(h, title)
        .filter(|r| r.area() > 20_000.0)
        .unwrap_or(h.ctx.content_rect());
    let image = super::tool_shots::crop(&image, rect, ppp);
    crate::write_png(
        &dir.join(format!("{name}.png")),
        image.width(),
        image.height(),
        image.as_raw(),
    )
    .unwrap();
    rect
}

/// Opens a heading of the notes in the window `title` (of those not on the safe
/// side what the first are about, where that is shown) and its first line;
/// whether there was one.
pub(super) fn open_a_note(h: &mut Harness<'_, App>, title: &str) -> bool {
    open_rows(h, title, &[true, false])
}

/// Opens a heading of the notes in the window `title`, chosen as by
/// [`open_a_note`]: its lines are shown, each still closed.
pub(super) fn open_a_heading(h: &mut Harness<'_, App>, title: &str) -> bool {
    open_rows(h, title, &[true])
}

/// Opens, one after the other, the first closed row of the notes in the
/// window `title`: a heading (`true`), a line under one (`false`).
fn open_rows(h: &mut Harness<'_, App>, title: &str, rows: &[bool]) -> bool {
    let window = super::tool_shots::window_rect(h, title).unwrap();
    // "Jumpers (4)"
    let counts = |l: &str| {
        (l.strip_suffix(')').and_then(|l| l.rsplit_once(" (")))
            .is_some_and(|(_, n)| n.parse::<usize>().is_ok())
    };
    let mut from = window.top();
    for &heading in rows {
        let lines: Vec<(String, egui::Rect)> = (h.query_all_by_label_contains("⏵ "))
            .chain(h.query_all_by_label_contains("⏷ "))
            .filter(|n| window.contains_rect(n.rect()))
            .filter_map(|n| {
                let rect = n.rect();
                let n = n.accesskit_node();
                Some((n.label().or(n.value())?, rect))
            })
            .collect();
        if let Some((_, r)) =
            (lines.iter()).find(|(l, _)| heading && l.starts_with("⏷ Not on the safe side ("))
        {
            from = r.bottom();
        }
        let next = (lines.iter())
            .filter(|(l, r)| l.starts_with('⏵') && counts(l) == heading && r.top() >= from)
            .min_by(|a, b| a.1.top().total_cmp(&b.1.top()));
        let Some((_, r)) = next else {
            if heading {
                continue;
            }
            return false;
        };
        from = r.top();
        let at = r.left_center() + egui::vec2(20.0, 0.0);
        h.hover_at(at);
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.step();
        }
        h.run_steps(4);
    }
    true
}

/// Every window of the batch as PNGs and its controls in
/// `OHL_RENDER_PNG` (made as `USER=tester`).
#[test]
fn analysis_windows_rendered_for_review() {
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
        let model = (shot.project)(&format!("d1-shots-{}", shot.name));
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 1000.0))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        settle(&mut h);
        (shot.open)(&mut h);
        h.run_steps(8);
        if super::tool_shots::window_rect(&h, shot.title).is_none() {
            eprintln!("{}: not opened", shot.name);
            continue;
        }
        // (The vegetation check's pictures of the user guide are those of
        // `vegetation_tests`: a cloud with trees.)
        let file = match shot.name {
            "vegetation" => "vegetation-check",
            name => name,
        };
        let mut seen = Vec::new();
        let mut text = format!("{}\n--- setup\n", shot.title);
        let rect = save(&mut h, &dir, &format!("{file}-setup"), shot.title);
        text.push_str(&controls(&h, shot.title, rect, &mut seen));
        let body = egui::pos2(rect.center().x, rect.top() + 200.0);
        // How it is computed opened: its drawings (closed again after).
        if let Some(n) = h.query_by_label("How it is computed") {
            n.click();
            h.run_steps(4);
            save(&mut h, &dir, &format!("{file}-how"), shot.title);
            h.get_by_label("How it is computed").click();
            h.run_steps(4);
        }
        // The Model opened, then the setup a page at a time.
        if let Some(m) = h.query_by_label_contains("  Model") {
            m.click();
            h.run_steps(4);
        }
        for k in 2..=6 {
            wheel(&mut h, body, -500.0);
            let rect = save(&mut h, &dir, &format!("{file}-setup-{k}"), shot.title);
            let _ = writeln!(text, "--- setup page {k}");
            text.push_str(&controls(&h, shot.title, rect, &mut seen));
        }
        wheel(&mut h, body, 5000.0);
        match shot.done {
            Some(done) => {
                let window = super::tool_shots::window_rect(&h, shot.title).unwrap();
                h.query_all_by_label("Run")
                    .filter(|n| window.contains_rect(n.rect()))
                    .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
                    .expect("Run in its footer")
                    .click();
                until(&mut h, done);
            }
            None => {
                if let Some(tab) = h
                    .query_all_by_label_contains("Results")
                    .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
                {
                    tab.click();
                }
                h.run_steps(4);
            }
        }
        let rect = save(&mut h, &dir, &format!("{file}-results"), shot.title);
        text.push_str("--- results\n");
        text.push_str(&controls(&h, shot.title, rect, &mut seen));
        // Every row too (Only violations unticked).
        if let Some(c) = h.query_by_label("Only violations") {
            c.click();
            h.run_steps(4);
            save(&mut h, &dir, &format!("{file}-results-all"), shot.title);
        }
        // A note opened: its long text under its short line.
        if open_a_note(&mut h, shot.title) {
            let name = format!("{file}-results-note");
            save(&mut h, &dir, &name, shot.title);
        }
        std::fs::write(dir.join(format!("{file}-controls.txt")), text).unwrap();
    }
}

/// Stop ends the calculation of every check window that has one longer than
/// a moment: a run stopped as it starts gives no result (code review
/// 2026-12-24: these ten ran on unseen to their end, whatever Stop said).
#[test]
fn stop_reaches_the_calculation_of_every_window() {
    type Open = fn(&mut crate::app::Ready);
    type Said = fn(&mut crate::app::Ready) -> Option<Result<(), String>>;
    /// The answer of a window's job, without what it holds.
    macro_rules! said {
        ($($window:ident).+) => {
            |r| {
                let answer = r.$($window).+.job.result.as_ref()?;
                Some(answer.as_ref().map(|_| ()).map_err(Clone::clone))
            }
        };
    }
    type Window = (&'static str, fn(&str) -> model::Model, Open, Said);
    let windows: [Window; 10] = [
        (
            "Wire tensions",
            synthetic_of,
            |r| {
                r.wire_tensions.show(&r.model);
                r.wire_tensions.rules = vec![ohl_clearance::tension::TensionRule {
                    factor: 0.2,
                    ..ohl_clearance::tension::TensionRule::blank("invented 0.2")
                }];
            },
            said!(wire_tensions),
        ),
        (
            "String checks",
            synthetic_of,
            |r| r.string_checks.show(&r.model),
            said!(string_checks),
        ),
        (
            "Internal clearances",
            crate::tests::typed_project,
            |r| {
                r.internal_clearances.show(&r.model);
                r.internal_clearances.rules = vec![ohl_clearance::internal::InternalRule {
                    distance: ohl_clearance::rules::Requirement::Fixed(3.0),
                    ..ohl_clearance::internal::InternalRule::blank("invented 3 m")
                }];
            },
            said!(internal_clearances),
        ),
        (
            "Galloping ellipses",
            synthetic_of,
            |r| r.galloping.show(&r.model, r.case),
            said!(galloping),
        ),
        (
            "Ice shedding",
            synthetic_project,
            |r| {
                r.ice_shedding.show(&r.model);
                r.ice_shedding.rules = ice_rules();
            },
            said!(ice_shedding),
        ),
        (
            "Safety volumes",
            synthetic_of,
            |r| {
                r.safety_volume.show(r.case);
                r.safety_volume.settings.distance = ohl_clearance::rules::Requirement::Fixed(3.0);
            },
            said!(safety_volume),
        ),
        (
            "Distance between conductors",
            synthetic_of,
            |r| {
                r.phase_distance.show(&r.model);
                r.phase_distance.cases.insert(0);
            },
            said!(phase_distance),
        ),
        (
            "Distance between conductors under unequal wind",
            synthetic_of,
            |r| {
                r.unequal_wind.show(&r.model);
                r.unequal_wind.wind_step = 200.0;
            },
            said!(unequal_wind),
        ),
        (
            "As-built wires",
            example_cloud,
            |r| r.wirefit.open = true,
            said!(wirefit),
        ),
        (
            "Buildings (fields)",
            cloud_of,
            |r| r.building_fields.show(r.case),
            said!(building_fields),
        ),
    ];
    crate::job::STOP_AT_ONCE.set(true);
    let mut ran_on = Vec::new();
    for (title, project, open, said) in windows {
        let name = title.to_lowercase().replace([' ', '(', ')'], "-");
        let mut h = harness(project(&format!("stopped-{name}")));
        let plugin = match title {
            "Buildings (fields)" => Some("tests/field-presets"),
            t if t.starts_with("Distance between") => Some("tests/check-distance"),
            _ => None,
        };
        if plugin.is_some_and(|p| !test_plugin(&mut h, p)) {
            continue;
        }
        open(h.state_mut().ready().unwrap());
        h.run_steps(8);
        crate::tests::run_in(&h, title).click_accesskit();
        let started = std::time::Instant::now();
        while said(h.state_mut().ready().unwrap()).is_none() && started.elapsed().as_secs() < 60 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        match said(h.state_mut().ready().unwrap()) {
            Some(Err(e)) if e.contains("cancelled") => {}
            other => ran_on.push(format!("{title}: {other:?}")),
        }
    }
    crate::job::STOP_AT_ONCE.set(false);
    assert!(ran_on.is_empty(), "{ran_on:#?}");
}
