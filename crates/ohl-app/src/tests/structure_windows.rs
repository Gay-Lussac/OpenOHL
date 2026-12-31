// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structures', spotting and library windows against their help
//! (the help review's batch D3, decided 2026-12-06: "Unless it's very
//! critical go ahead with recommendations"): every window's **Title:
//! user guide ↗** opens its own page at a section that is a heading of
//! it; with `OHL_RENDER_PNG` naming a folder (and a GPU) each window is
//! rendered as a user sees it (`<name>.png`, the window alone; a page
//! docked in the layout: the whole screen) with the controls it shows,
//! read from its accessibility tree (`<name>-controls.txt`: role and
//! label), to count them against the page (`OHL_RENDER_ONLY` a comma
//! list of names). Made as `USER=tester`.

use super::*;

use egui_kittest::kittest::NodeT;

use crate::library::LibraryKind;
use crate::tools::Tool;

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
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// A point on the ground beside the line between structures `a` and
/// `b`, `side` metres off it.
fn ground_by(h: &mut Harness<'_, App>, a: &str, b: &str, side: f64) -> [f64; 3] {
    let r = h.state_mut().ready().unwrap();
    let pa = r.model.line.structure(a).unwrap().position;
    let pb = r.model.line.structure(b).unwrap().position;
    let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
    let n = dx.hypot(dy).max(1e-9);
    let (x, y) = (
        (pa[0] + pb[0]) / 2.0 - dy / n * side,
        (pa[1] + pb[1]) / 2.0 + dx / n * side,
    );
    let z = r.model.ground_at(x, y).unwrap_or(pa[2]);
    [x, y, z]
}

/// The Add structure window, then the structure picker over it.
fn open_picker(h: &mut Harness<'_, App>) {
    let p = ground_by(h, "T4", "T5", 40.0);
    use_tool(h, Tool::AddStructure, Selection::None, Some(p));
    h.run();
    h.state_mut().ready().unwrap().structure_picker = Some(crate::structure_picker::Picker::new(
        "Structure type — T9",
        Some("type-02"),
        None,
        true,
        true,
    ));
    h.run();
    h.run();
}

/// A jumper between S1 (L1) and S2 (L2) at T5, applied: the Join two
/// conductor paths window, its first step.
fn open_join(h: &mut Harness<'_, App>) {
    use_tool(h, Tool::AddJumper, string_at("T5", 1), None);
    use_tool(h, Tool::AddJumper, string_at("T5", 11), None);
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    h.run();
}

/// The Systems table's first colour cell clicked: the colour tool.
fn open_colour_tool(h: &mut Harness<'_, App>) {
    h.state_mut().ready().unwrap().open_page = Some((
        crate::app::Tab::Table(crate::tables::TableKind::Systems),
        None,
    ));
    h.run();
    h.run();
    h.query_all_by_label("colour tool")
        .next()
        .expect("a colour cell")
        .click();
    h.run();
}

/// The library page of `kind` in front.
fn open_library(h: &mut Harness<'_, App>, kind: LibraryKind) {
    h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::Library(kind), None));
    h.run();
    h.run();
}

/// Spot structures, Angles around structures, New structure from a
/// template, the structure screen, the String builder, the structure
/// picker, the Bill of materials: wires, Join two conductor paths and
/// the colour tool each open their own page of the manual, at their own
/// section.
#[test]
fn each_window_opens_its_own_page() {
    let mut h = harness(typed_project("help-d3-windows"));
    {
        let r = h.state_mut().ready().unwrap();
        r.spot.open(&r.model);
    }
    h.run();
    opens(&mut h, "Spot structures", crate::spot::HELP);
    {
        let r = h.state_mut().ready().unwrap();
        r.spot.open = false;
        r.angles_window = Some(0.0);
    }
    h.run();
    opens(&mut h, "Angles around structures", crate::app::ANGLES_HELP);
    {
        let r = h.state_mut().ready().unwrap();
        r.angles_window = None;
        r.pylon_builder = Some(crate::pylon_builder::PylonBuilder::new(&r.model));
    }
    h.run();
    opens(
        &mut h,
        "New structure from a template",
        crate::pylon_builder::HELP,
    );
    {
        let r = h.state_mut().ready().unwrap();
        r.pylon_builder = None;
        r.string_builder.open_on("");
    }
    h.run();
    h.run();
    opens(&mut h, "String builder", crate::string_builder::HELP);
    h.state_mut().ready().unwrap().string_builder.open = false;
    h.run();
    open_picker(&mut h);
    opens(&mut h, "Structure picker", crate::structure_picker::HELP);

    let mut h = harness(synthetic_project("help-d3-untyped"));
    use_tool(&mut h, Tool::Edit, Selection::Structure("T2".into()), None);
    h.run();
    h.run();
    opens(&mut h, "Structure screen", crate::type_workspace::HELP);
    {
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.bom.open(&r.model, &ctx);
    }
    let t0 = std::time::Instant::now();
    while h.state_mut().ready().unwrap().bom.running() {
        assert!(t0.elapsed().as_secs() < 120, "no bill in 120 s");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(4);
    opens(&mut h, "Bill of materials", crate::bom::HELP);
    h.state_mut().ready().unwrap().bom.open = false;
    h.run();
    open_colour_tool(&mut h);
    opens(&mut h, "Colour tool", crate::color_tool::HELP);

    let mut h = harness(synthetic_project("help-d3-join"));
    open_join(&mut h);
    opens(
        &mut h,
        "Join two conductor paths",
        crate::circuit_join::HELP,
    );
    h.get_by_label("Continue").click();
    h.run();
    opens(
        &mut h,
        "Join two conductor paths",
        crate::circuit_join::HELP,
    );
}

/// Each library page (Wires, Insulators, Structure library, Weather
/// cases, Load cases) opens its own section of the library editors'
/// page.
#[test]
fn each_library_page_opens_its_section() {
    let mut h = harness(typed_project("help-d3-libraries"));
    for kind in LibraryKind::ALL {
        open_library(&mut h, kind);
        opens(&mut h, &kind.library_name(), kind.help());
    }
}

/// A window to render: its name, the window's title (or its start;
/// `None`: a page, the whole screen), the project and how it is opened.
/// The typed example read from its folder with the survey under it and
/// the cost file next to it (for Spot structures and the bill of
/// materials; nothing is written there).
fn surveyed_example(_name: &str) -> model::Model {
    let ex = root().join("examples/synthetic-line");
    model::load(
        Sources {
            file: ex.join("synthetic-line-typed.ohl.json"),
            library: Some(root().join("libraries/cables")),
            structures: Some(ex.join("Structures")),
            terrain: Some(ex.join("synthetic-survey.csv")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 1000,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap()
}

/// [`surveyed_example`] with the example's class scheme: the survey's
/// coded road a target of the obstacle rules next to the line.
fn coded_example(_name: &str) -> model::Model {
    let ex = root().join("examples/synthetic-line");
    model::load(
        Sources {
            file: ex.join("synthetic-line-typed.ohl.json"),
            library: Some(root().join("libraries/cables")),
            structures: Some(ex.join("Structures")),
            terrain: Some(ex.join("synthetic-survey.csv")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            class_scheme: Some(ex.join("survey-codes.ohlc")),
            point_budget: 1000,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap()
}

struct Shot {
    name: &'static str,
    title: Option<&'static str>,
    project: fn(&str) -> model::Model,
    open: fn(&mut Harness<'_, App>),
}

const SHOTS: &[Shot] = &[
    Shot {
        name: "spot-structures",
        title: Some("Spot structures"),
        project: surveyed_example,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.spot.open(&r.model);
            r.spot.estimates = true;
            // The time said before Run (roadmap O33 part 2).
            let t0 = std::time::Instant::now();
            while h.state_mut().ready().unwrap().spot.estimating() {
                assert!(t0.elapsed().as_secs() < 60, "no estimate in 60 s");
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let r = h.state_mut().ready().unwrap();
            let words = r.spot.plan_text(&r.model).unwrap_or_default();
            assert!(words.contains("(from a sample)"), "{words}");
        },
    },
    Shot {
        name: "spot-structures-running",
        title: Some("Spot structures"),
        project: surveyed_example,
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.spot.open(&r.model);
                // A 2 m step: a run of some seconds, caught under way.
                r.spot.step = 2.0;
                let ctx = h.ctx.clone();
                let r = h.state_mut().ready().unwrap();
                r.spot.start(&r.model, &ctx);
            }
            let t0 = std::time::Instant::now();
            // A quarter of the round done (its states: 594 860).
            while h.state_mut().ready().unwrap().spot.states_done() < 150_000 {
                assert!(t0.elapsed().as_secs() < 60, "not a quarter done in 60 s");
                assert!(h.state_mut().ready().unwrap().spot.running(), "ended");
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        },
    },
    Shot {
        name: "spot-structures-results",
        title: Some("Spot structures"),
        project: surveyed_example,
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.spot.open(&r.model);
                let ctx = h.ctx.clone();
                let r = h.state_mut().ready().unwrap();
                r.spot.start(&r.model, &ctx);
            }
            let t0 = std::time::Instant::now();
            while h.state_mut().ready().unwrap().spot.running() {
                assert!(t0.elapsed().as_secs() < 300, "no proposal in 300 s");
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        },
    },
    Shot {
        name: "spot-structures-cases",
        title: Some("Spot structures"),
        project: surveyed_example,
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.spot.open(&r.model);
                r.spot.cases = ["glaze ice", "rime ice + wind", "everyday"]
                    .map(String::from)
                    .to_vec();
                let ctx = h.ctx.clone();
                let r = h.state_mut().ready().unwrap();
                r.spot.start(&r.model, &ctx);
            }
            let t0 = std::time::Instant::now();
            while h.state_mut().ready().unwrap().spot.running() {
                assert!(t0.elapsed().as_secs() < 300, "no proposal in 300 s");
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let r = h.state_mut().ready().unwrap();
            assert!(
                matches!(&r.spot.result, Some(Ok((_, run, _))) if run.kept),
                "{:?}",
                r.spot.result.as_ref().map(|x| x.as_ref().err())
            );
        },
    },
    Shot {
        name: "spot-structures-obstacles",
        title: Some("Spot structures"),
        project: coded_example,
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.spot.open(&r.model);
                r.spot.rules_path =
                    Some(root().join("examples/synthetic-line/spotting/obstacle-rules.ohlr"));
                let ctx = h.ctx.clone();
                let r = h.state_mut().ready().unwrap();
                r.spot.start(&r.model, &ctx);
            }
            let t0 = std::time::Instant::now();
            while h.state_mut().ready().unwrap().spot.running() {
                assert!(t0.elapsed().as_secs() < 300, "no proposal in 300 s");
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let r = h.state_mut().ready().unwrap();
            assert!(
                matches!(&r.spot.result, Some(Ok((rp, _, _)))
                    if !rp.problem.obstacles.targets.is_empty()),
                "{:?}",
                r.spot.result.as_ref().map(|x| x.as_ref().err())
            );
        },
    },
    Shot {
        name: "spot-structures-pinned",
        title: Some("Spot structures"),
        project: surveyed_example,
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.spot.open(&r.model);
                r.spot.pins = vec![(200.0, Some("type-03".into()))];
                let ctx = h.ctx.clone();
                let r = h.state_mut().ready().unwrap();
                r.spot.start(&r.model, &ctx);
            }
            let t0 = std::time::Instant::now();
            while h.state_mut().ready().unwrap().spot.running() {
                assert!(t0.elapsed().as_secs() < 300, "no proposal in 300 s");
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let r = h.state_mut().ready().unwrap();
            assert!(
                matches!(&r.spot.result, Some(Ok((_, run, _)))
                    if run.result.structures.iter().any(|s| (s.station - 200.0).abs() < 1e-6)),
                "{:?}",
                r.spot.result.as_ref().map(|x| x.as_ref().err())
            );
        },
    },
    Shot {
        name: "angles-around-structures",
        title: Some("Angles around structures"),
        project: typed_project,
        open: |h| h.state_mut().ready().unwrap().angles_window = Some(0.0),
    },
    Shot {
        name: "new-structure-from-a-template",
        title: Some("New structure from a template"),
        project: typed_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.pylon_builder = Some(crate::pylon_builder::PylonBuilder::new(&r.model));
        },
    },
    Shot {
        name: "structure-editor",
        title: None,
        project: synthetic_project,
        open: |h| use_tool(h, Tool::Edit, Selection::Structure("T2".into()), None),
    },
    Shot {
        name: "structure-screen-type",
        title: None,
        project: typed_project,
        open: |h| {
            open_library(h, LibraryKind::StructureTypes);
            let r = h.state_mut().ready().unwrap();
            let page = r.libraries.get_mut(&LibraryKind::StructureTypes).unwrap();
            page.workspace.on = true;
        },
    },
    Shot {
        name: "string-builder",
        title: Some("String builder"),
        project: super::string_builder::project_with_assemblies,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.string_builder.open_on("invented-ii-volumes");
        },
    },
    Shot {
        name: "string-builder-preset",
        title: Some("String builder"),
        project: super::string_builder::project_with_assemblies,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.string_builder.open_on("invented-i-volumes");
            h.run();
            h.get_by_label("I string").click();
        },
    },
    Shot {
        name: "structure-picker",
        title: Some("Structure type — T9"),
        project: typed_project,
        open: open_picker,
    },
    Shot {
        name: "library-wires",
        title: None,
        project: typed_project,
        open: |h| open_library(h, LibraryKind::Cables),
    },
    Shot {
        name: "library-insulators",
        title: None,
        project: super::string_builder::project_with_assemblies,
        open: |h| open_library(h, LibraryKind::Insulators),
    },
    Shot {
        name: "library-insulators-search",
        title: None,
        project: super::string_builder::project_with_assemblies,
        open: |h| {
            open_library(h, LibraryKind::Insulators);
            let r = h.state_mut().ready().unwrap();
            let page = r.libraries.get_mut(&LibraryKind::Insulators).unwrap();
            page.search_files = "invented".into();
            h.run();
            // The file picker (showing the file open).
            h.query_all_by_role(egui::accesskit::Role::ComboBox)
                .find(|n| {
                    n.accesskit_node()
                        .value()
                        .is_some_and(|v| v.starts_with("invented-i-volumes —"))
                })
                .unwrap()
                .click();
            h.run();
            h.run();
        },
    },
    Shot {
        name: "library-structures",
        title: None,
        project: typed_project,
        open: |h| open_library(h, LibraryKind::StructureTypes),
    },
    Shot {
        name: "library-weather-cases",
        title: None,
        project: typed_project,
        open: |h| open_library(h, LibraryKind::WeatherCases),
    },
    Shot {
        name: "bom-wires",
        title: Some("Bill of materials: wires"),
        project: surveyed_example,
        open: |h| {
            let ctx = h.ctx.clone();
            let r = h.state_mut().ready().unwrap();
            r.bom.open(&r.model, &ctx);
            let t0 = std::time::Instant::now();
            while h.state_mut().ready().unwrap().bom.running() {
                assert!(t0.elapsed().as_secs() < 120, "no bill in 120 s");
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        },
    },
    Shot {
        name: "bom-parts",
        title: Some("Bill of materials: parts"),
        project: super::parts_window::project_with_parts,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.parts.open(&r.model);
        },
    },
    Shot {
        name: "bom-parts-compared",
        title: Some("Bill of materials: parts"),
        project: super::parts_window::project_with_status,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.parts.against = Some("main".into());
            r.parts.open(&r.model);
        },
    },
    Shot {
        name: "bom-parts-statuses",
        title: Some("Bill of materials: parts"),
        project: super::parts_window::project_with_status,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.parts.against = Some("main".into());
            r.parts.per_structure = true;
            r.parts.open(&r.model);
        },
    },
    Shot {
        name: "library-parts",
        title: None,
        project: super::parts_window::project_with_parts,
        open: |h| {
            open_library(h, LibraryKind::Parts);
            h.get_by_label("Assemblies").click();
            h.run();
            h.get_by_label_contains("EX-STRUCTURE-KIT").click();
            h.run();
        },
    },
    Shot {
        name: "join-conductor-paths",
        title: Some("Different conductor paths"),
        project: synthetic_project,
        open: open_join,
    },
    Shot {
        name: "join-conductor-paths-choose",
        title: Some("Join two conductor paths"),
        project: synthetic_project,
        open: |h| {
            open_join(h);
            h.get_by_label("Continue").click();
        },
    },
    Shot {
        name: "colour-tool",
        title: Some("Colour — "),
        project: synthetic_project,
        open: open_colour_tool,
    },
    Shot {
        name: "put-strings-in-a-library",
        title: Some("Put the project's strings in a library"),
        project: typed_project,
        open: |h| h.state_mut().ready().unwrap().open_string_library(),
    },
];

/// Every window of the batch as a PNG and its controls in
/// `OHL_RENDER_PNG` (made as `USER=tester`).
#[test]
fn structure_windows_rendered_for_review() {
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
        let name = format!("d3-shots-{}", shot.name);
        let model = (shot.project)(&name);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 950.0))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        harness.run();
        (shot.open)(&mut harness);
        harness.run_steps(8);
        let image = harness.render().unwrap();
        let ppp = image.width() as f32 / 1400.0;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 950.0));
        let rect = shot
            .title
            .and_then(|t| super::tool_shots::window_rect(&harness, t))
            .filter(|r| r.area() > 20_000.0);
        let (image, rect) = match rect {
            Some(r) => (super::tool_shots::crop(&image, r, ppp), r),
            None => (image, screen),
        };
        let path = dir.join(format!("{}.png", shot.name));
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        std::fs::write(
            dir.join(format!("{}-controls.txt", shot.name)),
            controls(&harness, rect),
        )
        .unwrap();
    }
}

/// New structure from a template: the string weights take 0 to 10⁶ N
/// (decided 2026-12-06, the help review) — a negative one comes back to
/// 0, a larger one to 10⁶ N — and the window says the range.
#[test]
fn the_template_window_s_string_weights_keep_their_range() {
    let mut h = harness(typed_project("template-weights"));
    {
        let r = h.state_mut().ready().unwrap();
        let mut b = crate::pylon_builder::PylonBuilder::new(&r.model);
        // A template with earth wires (the shipped Barrel has them).
        let k = (0..8)
            .find(|&k| {
                b.choose(&r.model, k);
                b.current().is_some_and(|t| !t.earths.is_empty())
            })
            .expect("a template with earth wires");
        b.choose(&r.model, k);
        b.values.string_weight = -500.0;
        b.values.earth_weight = 2e9;
        r.pylon_builder = Some(b);
    }
    h.run();
    h.run();
    let b = h
        .state_mut()
        .ready()
        .unwrap()
        .pylon_builder
        .as_ref()
        .unwrap();
    assert_eq!(b.values.string_weight, 0.0);
    assert_eq!(
        b.values.earth_weight,
        crate::pylon_builder::STRING_WEIGHT_MAX
    );
    h.get_by_label("each string; 0 to 1 000 kN");
    h.get_by_label("each; 0 to 1 000 kN");
}

/// Spot structures: each number its own range (decided 2026-12-06, the
/// help review) — the design tension and the step above 0, the ground
/// clearance and the longest span 0 and more; values outside come back
/// to the range's ends.
/// Spot structures says the time of a run before Run (roadmap O33 part 2,
/// question d): the stations and states of a round and their time sampled,
/// then, after a run, that time corrected by it and the run's own time.
#[test]
fn spot_structures_say_the_time_before_run() {
    let mut h = harness(surveyed_example("spot-time"));
    {
        let r = h.state_mut().ready().unwrap();
        r.spot.open(&r.model);
        r.spot.estimates = true;
    }
    let wait = |h: &mut Harness<'_, App>, busy: fn(&crate::spot::SpotWindow) -> bool| {
        let t0 = std::time::Instant::now();
        while busy(&h.state_mut().ready().unwrap().spot) {
            assert!(t0.elapsed().as_secs() < 120, "still busy after 120 s");
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    h.step();
    wait(&mut h, |s| s.estimating());
    let r = h.state_mut().ready().unwrap();
    let before = r.spot.plan_text(&r.model).unwrap();
    assert!(
        before.contains("stations,")
            && before.contains("states — ")
            && before.ends_with("(from a sample)"),
        "{before}"
    );
    // After a run: corrected by it, its time said.
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    r.spot.start(&r.model, &ctx);
    wait(&mut h, |s| s.running());
    let r = h.state_mut().ready().unwrap();
    assert!(matches!(r.spot.result, Some(Ok(_))));
    let after = r.spot.plan_text(&r.model).unwrap();
    assert!(
        after.contains("(from a sample and the last run) · last run "),
        "{after}"
    );
}

/// A route on versions of its own of a wire and of a structure type: the
/// structures are spotted along it on those, as on a line whose library holds
/// them; along the other route on the line's (2026-12-31; before, always on
/// the line's, without a word).
#[test]
fn spot_structures_reads_the_routes_own_versions() {
    let ex = root().join("examples/synthetic-line");
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap();
    let wires = read(&root().join("libraries/cables/acsr-examples.ohlw"));
    let kind = read(&ex.join("Structures/type-02.ohls"));
    // (25 % heavier, the arms 2 m lower: INVENTED.)
    let heavy = wires.replace("\"1.094 lbm/ft\"", "\"1.3675 lbm/ft\"");
    let low = kind.replace("\"0 m\", \"30 m\"]", "\"0 m\", \"28 m\"]");
    assert!(heavy != wires && low != kind);
    // The proposal along `route`, a structure of the type pinned, on a project
    // of these files, `own` holding the other versions.
    let spotted = |name: &str, wires: &str, kind: &str, own: Option<&str>, route: &str| {
        let m = typed_project(name);
        let mut sources = m.sources.clone();
        drop(m);
        sources.terrain = Some(ex.join("synthetic-survey.csv"));
        let mut s = ohl_session::Session::open(&sources.file).unwrap();
        s.put_library_file("tester", "cables", "acsr-examples.ohlw", wires)
            .unwrap();
        s.put_library_file("tester", "structures", "type-02.ohls", kind)
            .unwrap();
        if let Some(on) = own {
            let entry = |kind: &str, file: &str, id: &str, text: &str| {
                let entry = ohl_session::country::RouteEntry {
                    kind: kind.into(),
                    file: file.into(),
                    entry: id.into(),
                    version: "0123456789abcdef".into(),
                    text: text.into(),
                    routes: vec![on.into()],
                };
                (entry.id(), Some(entry))
            };
            let entries = [
                entry("cables", "acsr-examples.ohlw", "acsr-drake-26-7", &heavy),
                entry("structures", "type-02.ohls", "type-02", &low),
            ];
            s.library_pins_update_with("tester", &[], &entries, &Default::default(), "pinned")
                .unwrap()
                .unwrap();
        }
        drop(s);
        let mut h = harness(model::load(sources, &|_| {}).unwrap());
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.spot.open(&r.model);
        r.spot.route = route.into();
        r.spot.cost_path = Some(ex.join("unit-costs.ohlcost"));
        r.spot.pins = vec![(310.0, Some("type-02".into()))];
        r.spot.start(&r.model, &ctx);
        let t0 = std::time::Instant::now();
        while h.state_mut().ready().unwrap().spot.running() {
            assert!(t0.elapsed().as_secs() < 300, "no proposal in 300 s");
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let r = h.state_mut().ready().unwrap();
        let (rp, run, _) = match &r.spot.result {
            Some(Ok(x)) => x,
            other => panic!("{name}: {:?}", other.as_ref().map(|x| x.as_ref().err())),
        };
        let said = rp
            .notes
            .iter()
            .any(|n| n.contains("the library set of route"));
        assert_eq!(said, own == Some(route), "{name}: {:?}", rp.notes);
        (
            format!("{:?}", run.result.structures),
            format!("{:?}", run.result.spans),
        )
    };
    let model = spotted("spot-model", &wires, &kind, None, "main");
    let heavy_wire = spotted("spot-heavy", &heavy, &kind, None, "main");
    let both = spotted("spot-both", &heavy, &low, None, "main");
    assert!(model != heavy_wire && heavy_wire != both);
    assert_eq!(
        spotted("spot-own", &wires, &kind, Some("main"), "main"),
        both
    );
    assert_eq!(
        spotted("spot-other", &wires, &kind, Some("branch"), "main"),
        model
    );
}

#[test]
fn spot_structures_numbers_keep_their_ranges() {
    let mut h = harness(typed_project("spot-ranges"));
    {
        let r = h.state_mut().ready().unwrap();
        r.spot.open(&r.model);
        r.spot.tension_kn = -5.0;
        r.spot.clearance = -1.0;
        r.spot.step = 0.0;
        r.spot.max_span = 1e9;
    }
    h.run();
    h.run();
    let s = &h.state_mut().ready().unwrap().spot;
    assert_eq!(s.tension_kn, *crate::spot::TENSION_RANGE.start());
    assert!(s.tension_kn > 0.0);
    assert_eq!(s.clearance, 0.0);
    assert_eq!(s.step, *crate::spot::STEP_RANGE.start());
    assert!(s.step > 0.0);
    assert_eq!(s.max_span, *crate::spot::MAX_SPAN_RANGE.end());
}
