// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Foundation panel ([`crate::foundation_tab`]) driven as a user would,
//! with the tutorial's pylon, the example foundations and the example plugin
//! (`plugins/examples/foundation-check-example`: invented rules): files
//! picked, run, clicked through, out of date after a change, stopped; the
//! same numbers as the functions the command line calls; the load cases of a
//! design code. With `OHL_RENDER_PNG`, the user guide's pictures.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::app::StructureApp;
use crate::layout::Panel;
use crate::tool_window_tests::screen_shot;

const PLUGIN: &str = "foundation-check-example";
const APART: &str = "foundation-check-example/example-apart";

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let at = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &at);
        } else {
            std::fs::copy(e.path(), at).unwrap();
        }
    }
}

/// The tutorial's structures in a folder of their own, the example
/// foundations and grounds in `Foundations` beside them.
fn folder(tag: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-foundation-{tag}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    copy(&examples().join("tutorial-structures"), &dir);
    copy(&examples().join("foundations"), &dir.join("Foundations"));
    dir
}

/// The example plugin into `Plugins` beside the structure; false: not built.
fn with_plugin(dir: &Path) -> bool {
    let from = examples().join("../plugins/examples").join(PLUGIN);
    if !(ohl_plugins::Manifest::load(&from).unwrap())
        .entry_path()
        .is_file()
    {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "plugin not built: {PLUGIN}"
        );
        eprintln!("skipping: {PLUGIN} not built");
        return false;
    }
    std::fs::create_dir_all(dir.join("Plugins")).unwrap();
    ohl_plugins::install(&from, &dir.join("Plugins"), false).unwrap();
    true
}

fn open(file: &Path) -> Harness<'static, StructureApp> {
    let mut builder = Harness::builder()
        .with_size(egui::vec2(1500.0, 900.0))
        .with_max_steps(8);
    if ohl_render::headless_device().is_ok() {
        builder = builder.wgpu();
    }
    let file = file.to_path_buf();
    let mut h = builder.build_eframe(move |cc| {
        let mut app = StructureApp::new(cc.wgpu_render_state.clone());
        app.open(&file);
        app.focus(Panel::Foundation);
        app
    });
    h.run_steps(4);
    h
}

fn has(h: &Harness<'static, StructureApp>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// Frames until `done`, 60 s at most.
fn until(
    h: &mut Harness<'static, StructureApp>,
    what: &str,
    done: impl Fn(&Harness<'static, StructureApp>) -> bool,
) {
    let start = Instant::now();
    while !done(h) {
        assert!(start.elapsed() < Duration::from_secs(60), "{what}");
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    h.run_steps(4);
}

/// Opens the box that shows `now` and takes `entry`.
fn pick(h: &mut Harness<'static, StructureApp>, now: &str, entry: &str) {
    use egui_kittest::kittest::NodeT;
    let shown = |n: &egui_kittest::Node| n.accesskit_node().value().is_some_and(|v| v == now);
    h.query_all_by_role(egui::accesskit::Role::ComboBox)
        .find(shown)
        .unwrap_or_else(|| panic!("no box shows {now:?}"))
        .click();
    h.run_steps(3);
    h.get_by_label(entry).click();
    h.run_steps(3);
}

/// The 3D view close to the foundation: `half` m to all sides of the feet.
fn look_at_the_feet(h: &mut Harness<'static, StructureApp>, half: f64) {
    let feet = h.state_mut().foundation_feet();
    let around = |sign: f64| {
        std::array::from_fn(|i| {
            let all = feet.iter().map(|f| f[i] + sign * half);
            all.map(|v| sign * v).fold(f64::MIN, f64::max) * sign
        })
    };
    h.state_mut().view.zoom_on(around(-1.0), around(1.0));
    h.run_steps(30);
}

fn run(h: &mut Harness<'static, StructureApp>) {
    // (The plugins may still be asked: greyed until they are.)
    until(h, "ready to run", |h| !is_disabled(h, "Run"));
    h.get_by_label("Run").click();
    h.run_steps(1);
    until(h, "the run", |h| {
        !h.state().foundation.running() && h.state().foundation.loads().is_some()
    });
}

fn is_disabled(h: &Harness<'static, StructureApp>, label: &str) -> bool {
    use egui_kittest::kittest::NodeT;
    h.get_by_label(label).accesskit_node().is_disabled()
}

const PICK: &str = "Pick one\u{2026}";

#[test]
fn picked_run_and_out_of_date_after_a_change() {
    let dir = folder("flow");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    assert!(has(&h, "Pick a foundation first") && is_disabled(&h, "Run"));
    pick(&mut h, PICK, "pad-footing");
    assert!(has(&h, "Pick a ground first"));
    // Drawn before anything is calculated.
    assert!(h.state_mut().foundation_drawn().is_some());
    pick(&mut h, PICK, "gravel");
    screen_shot(&mut h, "foundation-picked");
    assert!(!h.state().foundation.running(), "Run never by itself");
    run(&mut h);
    assert!(has(&h, "Calculated, not checked: no design code asked"));
    assert!(!has(&h, "Verdict"), "no verdict without a design code");
    assert!(
        has(&h, "Not calculated: "),
        "what is not calculated is counted"
    );
    assert!(!is_disabled(&h, "Report\u{2026}"));
    // The place clicked is marked in 3D.
    let before = h.state_mut().foundation_drawn();
    h.get_by_label("foot body-L0-1").click();
    h.run_steps(3);
    assert_ne!(h.state_mut().foundation_drawn(), before);
    // The foundation's file written again: the result is of before.
    let file = dir.join("Foundations/pad-footing.ohlfo");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        text.replace("depth = \"2.5 m\"", "depth = \"1.5 m\""),
    )
    .unwrap();
    until(&mut h, "seen as out of date", |h| has(h, "Out of date"));
    assert!(!has(&h, "Calculated, not checked"));
    assert!(is_disabled(&h, "Report\u{2026}"));
    // One that does not read: said, no run.
    std::fs::write(&file, "id = 3").unwrap();
    until(&mut h, "said", |h| has(h, "A file picked does not read"));
    assert!(is_disabled(&h, "Run"));
    std::fs::write(&file, text).unwrap();
    // As it was: the result is of it again.
    until(&mut h, "as before", |h| has(h, "Calculated, not checked"));
    // The structure changes.
    (h.state_mut().file.as_mut().unwrap()).edit("its name", |doc, _| {
        doc["name"] = toml_edit::value("another name");
    });
    h.run_steps(3);
    assert!(has(&h, "Out of date"));
}

#[test]
fn judged_by_a_plugin_as_the_command_line_judges() {
    let dir = folder("judged");
    if !with_plugin(&dir) {
        return;
    }
    let file = dir.join("tutorial-pylon.ohls");
    let mut h = open(&file);
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    until(&mut h, "the plugin found", |h| {
        h.state().foundation.checks().contains(&APART)
    });
    h.state_mut().foundation.pick_norm(Some(APART.into()));
    h.run_steps(2);
    run(&mut h);
    h.get_by_label("foot body-L0-1").click();
    h.run_steps(3);
    look_at_the_feet(&mut h, 4.0);
    screen_shot(&mut h, "foundation-judged");
    // The outcome, what is open and what is NOT ON THE SAFE SIDE stand above
    // the table, in view.
    let bottom = |h: &Harness<'static, StructureApp>, text: &str| {
        h.get_all_by_label_contains(text)
            .next()
            .unwrap()
            .rect()
            .bottom()
    };
    let table = h.get_by_label("Verdict").rect().top();
    for text in ["Not judged: ", "NOT ON THE SAFE SIDE: "] {
        assert!(bottom(&h, text) < table, "{text}");
    }
    let shown = h.state().foundation.outcome().unwrap().to_owned();

    // The same by the functions the command line calls.
    use ohl_foundation_link::check::{Norm, check};
    let read = |f: &str| std::fs::read_to_string(dir.join("Foundations").join(f)).unwrap();
    let foundation =
        ohl_foundation_model::foundation::FoundationType::parse(&read("pad-footing.ohlfo"))
            .unwrap();
    let ground = ohl_foundation_model::ground::GroundProfile::parse(&read("gravel.ohlgr")).unwrap();
    let sections = h.state().loads.sections.clone();
    let text = std::fs::read_to_string(&file).unwrap();
    let structure = ohl_foundation_link::Structure {
        ask: ohl_foundation_link::Ask {
            text: &text,
            dir: Some(&dir),
            sections: &sections,
            table: None,
            behind: None,
            made: None,
            extension: None,
            case: None,
            options: Default::default(),
            software: "test",
        },
        budget: ohl_foundation_link::default_budget(),
    };
    let loads = ohl_foundation_link::support_loads(&structure.ask, &structure.budget).unwrap();
    let input = ohl_foundation_calc::Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let results = ohl_foundation_calc::calculate(&input).unwrap();
    let norm = Norm::find(APART, &dir).unwrap();
    let c = check(&norm, &input, &results, Some(&structure));
    let usage = |v: &ohl_foundation_link::check::Judged| {
        (
            v.place.clone(),
            v.clause.clone(),
            v.title.clone(),
            v.usage,
            v.kept,
        )
    };
    let theirs: Vec<_> = c.verdicts.iter().map(usage).collect();
    let checked = h.state().foundation.checked().unwrap();
    let ours: Vec<_> = checked.verdicts.iter().map(usage).collect();
    assert_eq!(ours, theirs);
    assert!(!ours.is_empty());
    assert_eq!(checked.not_judged, c.not_judged);
    assert!(
        shown.starts_with(ohl_foundation_link::check_report::outcome(c.outcome)),
        "{shown}"
    );
    // The plugin's parameters written: another check.
    std::fs::write(
        dir.join("Plugins").join(format!("{PLUGIN}.toml")),
        "# one\n",
    )
    .unwrap();
    until(&mut h, "out of date", |h| has(h, "Out of date"));
    assert!(!has(&h, &shown), "no outcome of before");
}

#[test]
fn stopped_a_run_leaves_nothing() {
    let dir = folder("stopped");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-tie-beams");
    pick(&mut h, PICK, "gravel");
    h.get_by_label("Run").click();
    h.run_steps(1);
    h.state_mut().foundation.stop();
    until(&mut h, "it to stop", |h| !h.state().foundation.running());
    assert!(has(&h, "stopped: nothing was calculated"));
    assert!(h.state().foundation.outcome().is_none());
    // And once more to the end.
    run(&mut h);
    assert!(h.state().foundation.outcome().is_some());
    screen_shot(&mut h, "foundation-tied");
}

/// What was picked comes back for its structure, not for another one.
#[test]
fn picks_belong_to_the_structure() {
    let dir = folder("picks");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "clay");
    h.state_mut().open(&dir.join("tutorial-pole.ohls"));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    assert!(has(&h, "Pick a foundation first"));
    pick(&mut h, PICK, "pole-in-ground");
    pick(&mut h, PICK, "clay-over-gravel");
    run(&mut h);
    look_at_the_feet(&mut h, 2.5);
    screen_shot(&mut h, "foundation-pole");
    h.state_mut().open(&dir.join("tutorial-pylon.ohls"));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    assert!(!has(&h, "Pick a foundation first") && !has(&h, "Pick a ground first"));
    assert!(
        h.state().foundation.outcome().is_none(),
        "none of the pole's"
    );
}

/// Opened from the line with load cases a design code made: those load the
/// foundation, and that the others do not is said; made for another state of
/// the line, nothing is run.
#[test]
fn the_made_load_cases_load_it() {
    use crate::made_ui_tests as made;
    let Some(plugin) = made::example() else {
        return;
    };
    let (path, user) = made::folder("foundation", Some(&plugin));
    let dir = path.parent().unwrap();
    copy(&examples().join("foundations"), &dir.join("Foundations"));
    let values = ohl_structure_loads::line_values_path(&path, "T2");
    made::write(&values, 20_000.0, &["calm", "storm"]);
    let mut h = made::open(&path, &user, Some(values.clone()));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    assert!(has(&h, "type-02 at T2"));
    assert!(has(&h, "load cases of its load table"));
    // The button leads to where they are made.
    h.get_by_label("Load cases\u{2026}").click();
    h.run_steps(3);
    until(&mut h, "the plugin's answer", |h| {
        has(h, "Create 12 load cases")
    });
    h.get_by_label("Create 12 load cases").click();
    h.run_steps(3);
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    assert!(has(&h, "12 load cases by "));
    assert!(has(&h, "Only the made load cases load the foundation: "));
    run(&mut h);
    let a = h.state().foundation.loads().expect("calculated");
    let names: std::collections::BTreeSet<_> = a.cases.iter().map(|c| &c.case).collect();
    assert_eq!(names.len(), 12, "{names:?}");
    assert!(a.cases.iter().all(|c| c.own_factor.is_some()));
    // The feet drawn before a run are those it loads.
    let mut drawn = h.state_mut().foundation_feet();
    let mut loaded: Vec<_> = (a_feet(&h)).collect();
    let by = |a: &[f64; 3], b: &[f64; 3]| a.partial_cmp(b).unwrap();
    drawn.sort_by(by);
    loaded.sort_by(by);
    assert_eq!(drawn.len(), loaded.len());
    for (a, b) in drawn.iter().zip(&loaded) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-6), "{a:?} {b:?}");
    }
    // The line loses its load cases: the made ones are not its of now.
    made::write(&values, 25_000.0, &[]);
    made::touched(&mut h, &values, 10);
    until(&mut h, "not the line's of now", |h| {
        h.state().loads.made_problem.is_some()
    });
    assert!(is_disabled(&h, "Run"));
    assert!(has(&h, "Out of date"));
}

fn a_feet(h: &Harness<'static, StructureApp>) -> impl Iterator<Item = [f64; 3]> {
    let loads = h.state().foundation.loads().unwrap();
    loads.feet.iter().map(|f| f.position)
}
