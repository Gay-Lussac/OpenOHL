// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The check windows rendered as a user sees them (check pages'
//! guidelines §6): with `OHL_RENDER_PNG` naming a folder (and a GPU),
//! each window's Setup tab — scrolled a page at a time, then with its
//! *Model* opened — and its Results tab after a run, on the synthetic
//! line, written as PNGs to look at (nothing overlapping or clipped).
//! Without it, the test does nothing.

use super::*;
use crate::lidar_window_tests::run_settled;

/// After this long without a result a check hangs: its run is waited for, not
/// a time (many of these tests side by side make it slow).
const HANGS: std::time::Duration = std::time::Duration::from_secs(3600);

/// A check window: its title, how it is opened (and made ready to run),
/// whether it runs here, whether its run ended.
pub(super) struct Shot {
    pub(super) name: &'static str,
    pub(super) title: &'static str,
    pub(super) open: fn(&mut crate::app::Ready),
    pub(super) done: Option<fn(&mut crate::app::Ready) -> bool>,
}

/// The project a window is shown on: the loads need the project's load
/// cases; the others the example line as it is (its clearance rule file).
pub(super) fn model_of(name: &str) -> crate::model::Model {
    match name {
        "structure-loads" | "performed-checks" => synthetic_project(&format!("shots-{name}")),
        "lightning" => crate::tests::shielded(),
        // The typed example line: structures with a body.
        "internal-clearances" => crate::tests::typed_project("shots-internal-clearances"),
        "vertical-not-all-checked" => crate::tests::clearances::with_half_the_ground(),
        "vegetation" => {
            let (file, _) = crate::lidar_tests::project_with_cloud("shots-vegetation", 20);
            crate::lidar_tests::load(&file)
        }
        _ => synthetic(),
    }
}

pub(super) const SHOTS: &[Shot] = &[
    Shot {
        name: "wire-tensions",
        title: "Wire tensions",
        open: |r| {
            r.wire_tensions.show(&r.model);
            r.wire_tensions.rules = vec![ohl_clearance::tension::TensionRule {
                factor: 0.2,
                ..ohl_clearance::tension::TensionRule::blank("invented 0.2")
            }];
        },
        done: Some(|r| r.wire_tensions.job.result.is_some()),
    },
    Shot {
        name: "lightning",
        title: "Lightning shielding",
        open: |r| {
            r.lightning.show(&r.model);
            r.lightning.rules = ohl_clearance::rules::RuleSet::load(
                &crate::tests::root().join("examples/lightning/shielded-line.lightning-rules.ohlr"),
            )
            .unwrap()
            .lightning_rules;
        },
        done: Some(|r| r.lightning.job.result.is_some()),
    },
    Shot {
        name: "string-checks",
        title: "String checks",
        open: |r| r.string_checks.show(&r.model),
        done: Some(|r| r.string_checks.job.result.is_some()),
    },
    Shot {
        name: "internal-clearances",
        title: "Internal clearances",
        open: |r| {
            r.internal_clearances.show(&r.model);
            r.internal_clearances.rules = vec![ohl_clearance::internal::InternalRule {
                distance: ohl_clearance::rules::Requirement::Fixed(3.0),
                ..ohl_clearance::internal::InternalRule::blank("invented 3 m")
            }];
        },
        done: Some(|r| r.internal_clearances.job.result.is_some()),
    },
    Shot {
        name: "galloping",
        title: "Galloping ellipses",
        open: |r| r.galloping.show(&r.model, r.case),
        done: Some(|r| r.galloping.job.result.is_some()),
    },
    Shot {
        name: "line-parameters",
        title: "Line parameters",
        open: |r| r.line_parameters.show(r.case),
        done: Some(|r| r.line_parameters.job.result.is_some()),
    },
    Shot {
        name: "structure-loads",
        title: "Structure loads",
        open: |r| r.loads.open = true,
        done: Some(|r| r.loads.results.is_some() && !r.loads.running()),
    },
    Shot {
        name: "clearances",
        title: "Wire clearances",
        open: |r| r.clearances.open = true,
        done: Some(|r| r.clearances.report.is_some() && !r.clearances.running()),
    },
    Shot {
        name: "vertical-clearances",
        title: "Vertical clearances",
        // A rule to the ground of an invented distance (not a
        // regulation's value): its Results tab with findings.
        open: |r| {
            r.vertical_clearances.show(&r.model);
            r.vertical_clearances.rules = vec![invented_ground_rule()];
        },
        done: Some(|r| matches!(r.vertical_clearances.result(), (Some(_), false))),
    },
    // The same on a terrain that ends before the line does (below): the
    // spans it says it did not check.
    Shot {
        name: "vertical-not-all-checked",
        title: "Vertical clearances",
        open: |r| {
            r.vertical_clearances.show(&r.model);
            r.vertical_clearances.rules = vec![invented_ground_rule()];
        },
        done: Some(|r| matches!(r.vertical_clearances.result(), (Some(_), false))),
    },
    Shot {
        name: "radial-clearances",
        title: "Radial clearances",
        open: |r| {
            r.radial_clearances.show(&r.model);
            r.radial_clearances.rules = vec![invented_ground_rule()];
        },
        done: Some(|r| matches!(r.radial_clearances.result(), (Some(_), false))),
    },
    Shot {
        name: "safety-volumes",
        title: "Safety volumes",
        open: |r| {
            r.safety_volume.show(r.case);
            r.safety_volume.settings.distance = ohl_clearance::rules::Requirement::Fixed(3.0);
        },
        done: Some(|r| r.safety_volume.job.result.is_some()),
    },
    Shot {
        name: "distance-between-conductors",
        title: "Distance between conductors",
        open: |r| {
            r.phase_distance.show(&r.model);
            if r.phase_distance.cases.is_empty() {
                r.phase_distance.cases.insert(0);
            }
        },
        done: Some(|r| r.phase_distance.job.result.is_some()),
    },
    Shot {
        name: "unequal-wind",
        title: "Distance between conductors under unequal wind",
        open: |r| {
            r.unequal_wind.show(&r.model);
            r.unequal_wind.wind_step = 200.0;
        },
        done: Some(|r| r.unequal_wind.job.result.is_some()),
    },
    Shot {
        name: "vegetation",
        title: "Vegetation and danger trees",
        // A cloud around the first structure (below), a clearance that
        // finds some of it: its Results tab with findings.
        open: |r| {
            r.vegetation.show(0);
            r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(25.0);
        },
        done: Some(|r| matches!(r.vegetation.result(), (Some(_), false))),
    },
    Shot {
        name: "as-built-wires",
        title: "As-built wires",
        open: |r| r.wirefit.open = true,
        done: None,
    },
    Shot {
        name: "thermal",
        title: "Thermal rating",
        open: |r| r.thermal.show(&r.model),
        done: None,
    },
    // Its other pages (decided 2026-11-04): at a typed current.
    Shot {
        name: "thermal-temperature",
        title: "Thermal rating",
        open: |r| {
            r.thermal.show(&r.model);
            r.thermal.page = crate::thermal::Page::Temperature;
            r.thermal.current = Some(900.0);
        },
        done: None,
    },
    Shot {
        name: "thermal-step",
        title: "Thermal rating",
        open: |r| {
            r.thermal.show(&r.model);
            r.thermal.page = crate::thermal::Page::Step;
            r.thermal.current = Some(1200.0);
        },
        done: None,
    },
    Shot {
        name: "thermal-clearance",
        title: "Thermal rating",
        open: |r| {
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
    // The field windows (decided 2026-11-12: their review): the currents
    // given, one voltage given and the branch at its system's; the
    // electric field's ground the plane (quick).
    Shot {
        name: "magnetic-field",
        title: "Magnetic field",
        open: |r| {
            let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
            for (c, amps) in circuits.iter().zip([800.0, 400.0]) {
                r.magnetic_field.set_current(&c.label(), amps);
            }
            r.magnetic_field.show(r.case);
        },
        done: Some(|r| r.magnetic_field.common.job.result.is_some()),
    },
    Shot {
        name: "electric-field",
        title: "Electric field",
        open: |r| {
            let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
            r.electric_field.set_voltage(&circuits[0].label(), 400.0);
            r.electric_field.set_tiled(false);
            r.electric_field.show(r.case);
        },
        done: Some(|r| r.electric_field.common.job.result.is_some()),
    },
    Shot {
        name: "performed-checks",
        title: "Performed checks",
        open: |r| r.check_library.show(),
        done: None,
    },
];

/// The vertical and radial windows' rule in their shots: the ground at an
/// invented 12 m (not a regulation's value), enough to find spans below
/// it on the example line.
fn invented_ground_rule() -> ohl_clearance::zone::ZoneRule {
    ohl_clearance::zone::ZoneRule {
        name: "invented 12 m".into(),
        distance: ohl_clearance::rules::Requirement::Fixed(12.0),
        ..crate::clearance_zones::first_rule()
    }
}

/// A field window's Model fold: titled by what it holds, the topmost
/// node naming its first setting.
fn model_fold<'h>(harness: &'h Harness<'_, App>) -> Option<egui_kittest::Node<'h>> {
    harness
        .query_all_by_label_contains("Earth wires")
        .chain(harness.query_all_by_label_contains("Jumpers, "))
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
}

/// The field window `name`'s setup turned to `page`.
fn set_page(r: &mut crate::app::Ready, name: &str, page: crate::field_common::FieldPage) {
    if name == "magnetic-field" {
        r.magnetic_field.common.page = page;
    } else {
        r.electric_field.common.page = page;
    }
}

/// The public test plugin of the two distance checks
/// (`plugins/tests/check-distance`: an invented fixed distance, not a
/// design code) in use, when it is built: whether it is.
pub(super) fn check_distance_plugin(h: &mut Harness<'_, App>) -> bool {
    let dir = root().join("plugins/tests/check-distance");
    let built = ohl_plugins::Manifest::load(&dir).is_ok_and(|m| m.entry_path().is_file());
    assert!(
        built || ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugins/tests/check-distance is not built"
    );
    if !built {
        eprintln!("skipping: plugins/tests/check-distance not built");
        return false;
    }
    let app = h.state_mut();
    app.plugins = crate::plugins::Plugins::load(None, None);
    app.plugins.folders = vec![dir];
    app.plugins.refresh();
    h.run();
    true
}

/// The window in front, saved as `dir`/`name`.png.
fn save(harness: &mut Harness<'_, App>, dir: &Path, name: &str) {
    let image = harness.render().unwrap();
    let path = dir.join(format!("{name}.png"));
    crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
}

/// The window titled `title`: of the nodes so named (a heading may be
/// too), the largest.
pub(super) fn window_rect(harness: &Harness<'_, App>, title: &str) -> egui::Rect {
    harness
        .query_all_by_label(title)
        .map(|n| n.rect())
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("the window")
}

/// Turns the mouse wheel over the window's body, `dy` points.
pub(super) fn wheel(harness: &mut Harness<'_, App>, at: egui::Pos2, dy: f32) {
    harness.event(egui::Event::PointerMoved(at));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    });
    harness.run_steps(4);
}

/// The checks whose windows are saved alone too, for the user guide (the
/// others': `analysis_windows`, `vegetation_tests` and
/// [`field_windows_rendered_for_the_user_guide`]).
const ALONE: &[&str] = &[
    "structure-loads",
    "clearances",
    "vertical-clearances",
    "vertical-not-all-checked",
    "distance-between-conductors",
    "unequal-wind",
    "radial-clearances",
    "internal-clearances",
    "safety-volumes",
];

/// The user guide's name of the picture `name` of a window alone.
fn alone_name(name: &str) -> String {
    match name.strip_prefix("clearances-") {
        Some(rest) => format!("wire-clearances-{rest}"),
        None => name.to_owned(),
    }
}

/// The window `title` alone, saved as `dir`/`name`.png.
fn save_alone(harness: &mut Harness<'_, App>, dir: &Path, name: &str, title: &str) {
    let image = harness.render().unwrap();
    let ppp = image.width() as f32 / harness.ctx.content_rect().width();
    let image = super::tool_shots::crop(&image, window_rect(harness, title), ppp);
    let path = dir.join(format!("{name}.png"));
    crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
}

/// Every check window's Setup (scrolled, then its Model opened) and
/// Results, as PNGs in `OHL_RENDER_PNG` (made as `USER=tester`): the
/// whole screen (`screen-<name>.png`) and, for those of [`ALONE`], the
/// window alone (`<name>.png`, the user guide's pictures).
#[test]
fn check_windows_rendered_for_review() {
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
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1300.0, 980.0))
            .wgpu()
            .build_eframe(|cc| App::with_model(model_of(shot.name), cc.wgpu_render_state.clone()));
        // (One frame asks for the streamed points, the vegetation's: waited
        // for, they keep the view repainting, 2027-01-01.)
        harness.run_steps(1);
        run_settled(&mut harness);
        // The two distance windows: the public test plugin's checks
        // (`plugins/tests/check-distance`, an invented distance).
        if matches!(shot.name, "distance-between-conductors" | "unequal-wind") {
            assert!(
                check_distance_plugin(&mut harness),
                "build plugins/tests/check-distance first"
            );
        }
        (shot.open)(harness.state_mut().ready().unwrap());
        harness.run_steps(1);
        run_settled(&mut harness);
        harness.run_steps(4);
        let save = |h: &mut Harness<'_, App>, name: &str| {
            save(h, &dir, &format!("screen-{name}"));
            if ALONE.contains(&shot.name) {
                save_alone(h, &dir, &alone_name(name), shot.title);
            }
        };
        let window = window_rect(&harness, shot.title);
        let body = egui::pos2(window.center().x, window.top() + 200.0);
        save(&mut harness, &format!("{}-setup-1", shot.name));
        // How it is computed opened: its drawings (closed again after).
        if let Some(h) = harness.query_by_label("How it is computed") {
            h.click();
            harness.run_steps(4);
            save(&mut harness, &format!("{}-how", shot.name));
            harness.get_by_label("How it is computed").click();
            harness.run_steps(4);
        }
        // The field windows: each of their three pages (decided
        // 2026-11-12), from its top, its Model opened at the end; then
        // back on the 2D profiles for the run.
        if shot.name.ends_with("-field") {
            for page in crate::field_common::FieldPage::ALL {
                set_page(harness.state_mut().ready().unwrap(), shot.name, page);
                harness.run_steps(4);
                wheel(&mut harness, body, 5000.0);
                let tag = page.guide();
                save(&mut harness, &format!("{}-{tag}-1", shot.name));
                for i in 2..=4 {
                    wheel(&mut harness, body, -550.0);
                    save(&mut harness, &format!("{}-{tag}-{i}", shot.name));
                }
                if let Some(m) = model_fold(&harness) {
                    m.click();
                    harness.run_steps(4);
                    wheel(&mut harness, body, -2000.0);
                    save(&mut harness, &format!("{}-{tag}-model", shot.name));
                    if let Some(m) = model_fold(&harness) {
                        m.click();
                        harness.run_steps(4);
                    }
                }
            }
            set_page(
                harness.state_mut().ready().unwrap(),
                shot.name,
                crate::field_common::FieldPage::Profiles,
            );
            wheel(&mut harness, body, 5000.0);
        }
        // The field windows' setup is longer: more pages.
        let pages = if shot.name.ends_with("-field") { 0 } else { 4 };
        for i in 2..=pages {
            wheel(&mut harness, body, -550.0);
            save(&mut harness, &format!("{}-setup-{i}", shot.name));
        }
        // The Model opened (where the window has one), at the bottom
        // (the field windows': per page, above).
        if let Some(m) = harness
            .query_by_label_contains("  Model")
            .filter(|_| !shot.name.ends_with("-field"))
        {
            m.click();
            harness.run_steps(4);
            wheel(&mut harness, body, -2000.0);
            save(&mut harness, &format!("{}-setup-model", shot.name));
        }
        let Some(done) = shot.done else {
            // The tab: the topmost "Results" (a heading may say it too).
            if let Some(tab) = harness
                .query_all_by_label_contains("Results")
                .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            {
                tab.click();
            }
            harness.run_steps(4);
            save(&mut harness, &format!("{}-results", shot.name));
            continue;
        };
        harness
            .query_all_by_label("Run")
            .filter(|n| window.contains_rect(n.rect()))
            .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
            .expect("Run in its footer")
            .click();
        let started = std::time::Instant::now();
        loop {
            harness.step();
            if done(harness.state_mut().ready().unwrap()) {
                break;
            }
            assert!(
                started.elapsed() < HANGS,
                "{}: no result, its run hangs",
                shot.name
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        harness.run_steps(6);
        save(&mut harness, &format!("{}-results", shot.name));
        // Every row too (Only violations unticked), for the help pages'
        // pictures of the columns.
        if let Some(c) = harness.query_by_label("Only violations") {
            c.click();
            harness.run_steps(4);
            save(&mut harness, &format!("{}-results-all", shot.name));
        }
        // Lightning shielding: the worst row's cross-section (its verdict
        // clicked).
        if shot.name == "lightning"
            && let Some(v) = harness.query_by_label_contains("✖ ")
        {
            v.click();
            harness.run_steps(4);
            wheel(&mut harness, body, -2000.0);
            save(&mut harness, &format!("{}-cut", shot.name));
        }
        // Structure loads: its usage view too.
        if let Some(u) = harness.query_by_label("Usage") {
            u.click();
            harness.run_steps(4);
            save(&mut harness, &format!("{}-usage", shot.name));
        }
    }
}

/// The field windows as their user guide pages show them
/// (`docs/images/fields/`): each window alone (cut out of the screen),
/// every page's Setup from its top and at its bottom (the 2D profiles'
/// with 4 Model opened), then the Results of a run of the 2D profiles
/// with a limit given, at their top and with a profile's plot shown. On
/// the synthetic line, the electric field on its default ground (the
/// tiled floor); a cut at the first span's middle and a volume over it
/// asked. With `OHL_SHOTS` naming a folder (made as `USER=tester`);
/// without it (or a GPU), nothing.
#[test]
fn field_windows_rendered_for_the_user_guide() {
    use crate::field_common::FieldPage;
    let Some(dir) =
        ohl_core::env::var_os("OHL_SHOTS").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let size = egui::vec2(1300.0, 1000.0);
    for (name, title) in [
        ("magnetic-field", "Magnetic field"),
        ("electric-field", "Electric field"),
    ] {
        let mut h = Harness::builder()
            .with_size(size)
            .wgpu()
            .build_eframe(|cc| App::with_model(synthetic(), cc.wgpu_render_state.clone()));
        h.run();
        {
            let r = h.state_mut().ready().unwrap();
            let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
            let first = circuits[0].label();
            // Every circuit loaded: a circuit left at 0 A would show the
            // branch's spans with the other's field only.
            let amps = [800.0, 400.0];
            assert_eq!(circuits.len(), amps.len());
            // A cut at the first span's middle and its volume ticked.
            fn ask<A>(
                common: &mut crate::field_common::FieldShared<A>,
                model: &crate::model::Model,
            ) {
                common.add_cut(model, 0, crate::span_pick::CutAt::Mid);
                let spans = common.spans(model);
                common.span_pick.volume.insert(spans[0].clone());
            }
            if name == "magnetic-field" {
                for (c, a) in circuits.iter().zip(amps) {
                    r.magnetic_field.set_current(&c.label(), a);
                }
                r.magnetic_field.set_limit(Some(1.0));
                r.magnetic_field.show(r.case);
                ask(&mut r.magnetic_field.common, &r.model);
            } else {
                r.electric_field.set_voltage(&first, 400.0);
                r.electric_field.set_limit(Some(5.0));
                r.electric_field.show(r.case);
                ask(&mut r.electric_field.common, &r.model);
            }
        }
        h.run();
        h.run_steps(4);
        let shot = |h: &mut Harness<'_, App>, tag: &str| {
            h.input_mut().events.push(egui::Event::PointerGone);
            h.run_steps(2);
            let image = h.render().unwrap();
            let ppp = image.width() as f32 / size.x;
            let image = match super::tool_shots::window_rect(h, title) {
                Some(rect) => super::tool_shots::crop(&image, rect, ppp),
                None => image,
            };
            image.save(dir.join(format!("{name}-{tag}.png"))).unwrap();
        };
        let window = window_rect(&h, title);
        let body = egui::pos2(window.center().x, window.top() + 200.0);
        for page in FieldPage::ALL {
            set_page(h.state_mut().ready().unwrap(), name, page);
            h.run_steps(4);
            wheel(&mut h, body, 5000.0);
            let tag = page.guide();
            shot(&mut h, &format!("{tag}-setup"));
            wheel(&mut h, body, -5000.0);
            // 4 Model opened once it is in view (a click off the view is
            // lost); it stays open on the pages after.
            if page == FieldPage::Profiles
                && let Some(m) = model_fold(&h)
            {
                m.click();
                h.run_steps(6);
                wheel(&mut h, body, -5000.0);
            }
            shot(&mut h, &format!("{tag}-bottom"));
        }
        set_page(h.state_mut().ready().unwrap(), name, FieldPage::Profiles);
        h.run_steps(4);
        wheel(&mut h, body, 5000.0);
        h.query_all_by_label("Run")
            .filter(|n| window.contains_rect(n.rect()))
            .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
            .expect("Run in its footer")
            .click();
        let started = std::time::Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            let done = if name == "magnetic-field" {
                r.magnetic_field.common.job.result.is_some()
            } else {
                r.electric_field.common.job.result.is_some()
            };
            if done {
                break;
            }
            assert!(
                started.elapsed().as_secs() < 300,
                "{name}: no result in 300 s"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run_steps(6);
        shot(&mut h, "results");
        if let Some(b) = h
            .query_all_by_label("Show plot")
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        {
            b.click();
            h.run_steps(6);
        }
        shot(&mut h, "results-plot");
    }
}

/// O17, C3's question 16: the wire library page with routes pinned to a
/// release of their own (the user guide's *Library sets per route*):
/// `library-route-sets.png` — the entry two routes' sets hold alike on one
/// line naming both. With `OHL_SHOTS` naming a folder (made as
/// `USER=tester`); without it (or a GPU), nothing.
#[test]
fn library_route_sets_rendered_for_the_user_guide() {
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    let Some(dir) =
        ohl_core::env::var_os("OHL_SHOTS").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let mut model = super::session_edits::synthetic_project("library-route-sets");
    let routes: Vec<String> = model.line.routes.iter().map(|r| r.id.clone()).collect();
    let cable = model.line.sections[0].cable.clone();
    let entry = |q: &str| -> std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, String>,
    > {
        [(
            "cables".to_owned(),
            [(cable.clone(), format!("{cable}__{q}"))].into(),
        )]
        .into()
    };
    // Two sets (routes pinned to two releases) holding the same wire at
    // one version: one line naming both routes.
    let mut sets = vec![RouteLibrary {
        routes: vec![routes[0].clone()],
        entries: entry("3f2a9c1b2d4e"),
        words: String::new(),
    }];
    if let Some(r) = routes.get(1) {
        let mut second = entry("3f2a9c1b2d4e");
        second
            .get_mut("cables")
            .unwrap()
            .insert("spare-wire".into(), "spare-wire__81d0c4e5a7b2".into());
        sets.push(RouteLibrary {
            routes: vec![r.clone()],
            entries: second,
            words: String::new(),
        });
    }
    model.line.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets,
        ..RouteLibraries::default()
    });
    let size = egui::vec2(1300.0, 760.0);
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    h.run();
    h.state_mut().ready().unwrap().open_page = Some((
        crate::app::Tab::Library(crate::library::LibraryKind::Cables),
        None,
    ));
    h.run_steps(6);
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(2);
    save(&mut h, &dir, "library-route-sets");
}

/// Distance between conductors with every pair below z shown at once
/// (**Show all not met**, 2026-12-11) and the worst pair clicked: the
/// whole window with the 3D view, as `distance-between-conductors-not-met`
/// in `OHL_RENDER_PNG` (made as `USER=tester`; the test plugin's invented
/// distance set to `OHL_RENDER_Z` m, 12 by default).
#[test]
fn distance_not_met_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    let z: f64 = ohl_core::env::var("OHL_RENDER_Z")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12.0);
    let dir = PathBuf::from(dir);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(2400.0, 1100.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(synthetic(), cc.wgpu_render_state.clone()));
    harness.run();
    assert!(
        check_distance_plugin(&mut harness),
        "build plugins/tests/check-distance first"
    );
    harness.state_mut().show_tab(crate::app::Tab::View3d);
    {
        let r = harness.state_mut().ready().unwrap();
        r.phase_distance.show(&r.model);
        let w = &mut r.phase_distance;
        if w.cases.is_empty() {
            w.cases.insert(0);
        }
        w.values = Some(("invented.toml".into(), format!("distance = {z}\n")));
    }
    harness.run();
    harness.get_by_label("Run").click();
    let started = std::time::Instant::now();
    loop {
        harness.step();
        if let (Some(_), false) = harness.state_mut().ready().unwrap().phase_distance.report() {
            break;
        }
        assert!(started.elapsed().as_secs() < 180, "no result in 180 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run_steps(4);
    // The verdict clicked: the worst pair.
    harness.get_by_label_contains("below z — worst").click();
    harness.run_steps(4);
    // Far enough to see the spans of the pairs.
    if let Some(c) = harness.state_mut().ready().unwrap().view3d.camera.as_mut() {
        c.distance = 450.0;
    }
    for _ in 0..40 {
        harness.step();
    }
    save(&mut harness, &dir, "distance-between-conductors-not-met");
}
