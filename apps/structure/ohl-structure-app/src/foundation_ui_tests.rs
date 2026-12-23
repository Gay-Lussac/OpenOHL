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

/// The one named `label` drawn last: the panel's own, below the buttons of
/// the window's head.
fn last<'t>(h: &'t Harness<'static, StructureApp>, label: &'t str) -> egui_kittest::Node<'t> {
    (h.query_all_by_label(label).last()).unwrap_or_else(|| panic!("no {label:?}"))
}

fn is_disabled(h: &Harness<'static, StructureApp>, label: &str) -> bool {
    use egui_kittest::kittest::NodeT;
    last(h, label).accesskit_node().is_disabled()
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

/// The `nth` box named `label`.
fn typed(h: &mut Harness<'static, StructureApp>, label: &str, nth: usize, text: &str) {
    use egui::accesskit::Role;
    let all = |h: &Harness<'static, StructureApp>| {
        h.query_all_by_role_and_label(Role::TextInput, label)
            .count()
    };
    assert!(all(h) > nth, "no field {label:?} ({nth})");
    let find = |h: &Harness<'static, StructureApp>, f: &dyn Fn(egui_kittest::Node)| {
        f(h.query_all_by_role_and_label(Role::TextInput, label)
            .nth(nth)
            .unwrap());
    };
    find(h, &|n| n.scroll_to_me());
    h.run_steps(3);
    find(h, &|n| n.focus());
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    if text.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        find(h, &|n| n.type_text(text));
    }
    h.run_steps(3);
}

/// What the `nth` box named `label` says.
fn says(h: &Harness<'static, StructureApp>, label: &str, nth: usize) -> String {
    use egui::accesskit::Role;
    h.query_all_by_role_and_label(Role::TextInput, label)
        .nth(nth)
        .and_then(|n| n.value())
        .unwrap_or_else(|| panic!("no field {label:?} ({nth})"))
}

/// Takes `entry` in the box named `label`.
fn choose(h: &mut Harness<'static, StructureApp>, label: &str, entry: &str) {
    use egui::accesskit::Role;
    h.get_by_role_and_label(Role::ComboBox, label)
        .scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::ComboBox, label).click();
    h.run_steps(3);
    // (The one opened last is drawn last.)
    h.query_all_by_label(entry).last().unwrap().click();
    h.run_steps(3);
}

fn click(h: &mut Harness<'static, StructureApp>, label: &str) {
    last(h, label).click();
    h.run_steps(4);
}

/// The button "New…" of the foundation (0) or the ground (1).
fn new(h: &mut Harness<'static, StructureApp>, nth: usize) {
    h.query_all_by_label("New\u{2026}")
        .nth(nth)
        .unwrap()
        .click();
    h.run_steps(4);
}

/// The button "Edit" of the foundation (0) or the ground (1).
fn edit(h: &mut Harness<'static, StructureApp>, nth: usize) {
    use egui::accesskit::Role;
    // (The menu Edit stands above.)
    h.query_all_by_role_and_label(Role::Button, "Edit")
        .nth(nth + 1)
        .unwrap()
        .click();
    h.run_steps(4);
}

/// Both made from nothing: what is needed is named, nothing is assumed, and
/// a run before saving says so in its answer and its report.
#[test]
fn made_from_nothing_and_run_before_it_is_saved() {
    let dir = folder("new");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    new(&mut h, 0);
    click(&mut h, "Pad under each leg");
    assert!(has(&h, "in no file yet"));
    assert!(has(&h, "Still needed: Id, "));
    for f in ["Pad along the line", "Depth", "Its side", "Density"] {
        assert_eq!(says(&h, f, 0), "", "{f}: nothing assumed");
    }
    assert!(
        h.state_mut().foundation_drawn().is_none(),
        "nothing to draw"
    );
    screen_shot(&mut h, "foundation-new");
    for (label, nth, text) in [
        ("Id", 0, "my-pad"),
        ("Pad along the line", 0, "2.4"),
        ("Pad across the line", 0, "2400 mm"),
        ("Height of the pad", 0, "0.5"),
        ("Its side", 0, "0.6"),
        ("Depth", 0, "2.2"),
        ("Above ground", 0, "0.3"),
        ("Weight", 0, "18"),
        ("Angle of friction", 0, "30"),
        ("Density", 0, "2400"),
    ] {
        typed(&mut h, label, nth, text);
    }
    assert!(has(&h, "Still needed: Values from"));
    choose(&mut h, "Values from", "assumed");
    assert!(!has(&h, "Still needed: "));
    assert!(has(&h, "to be confirmed"));
    assert!(h.state_mut().foundation_drawn().is_some(), "drawn as typed");
    look_at_the_feet(&mut h, 2.5);
    screen_shot(&mut h, "foundation-edit");

    click(&mut h, "Calculation");
    new(&mut h, 1);
    typed(&mut h, "Id", 0, "my-ground");
    choose(&mut h, "Values from", "ground report");
    typed(&mut h, "Slope of the surface", 0, "0");
    typed(&mut h, "Name", 1, "Silt");
    typed(&mut h, "Weight", 0, "18");
    typed(&mut h, "Angle of friction", 0, "28");
    choose(&mut h, "Angle of friction, origin", "typical value");
    assert!(!has(&h, "Still needed: "));
    assert!(has(&h, "28 deg (typical value)"));
    click(&mut h, "Calculation");
    assert!(has(&h, "is in no file yet"), "said beside Run");
    run(&mut h);
    assert!(has(&h, "The foundation my-pad is in no file yet"));
    assert!(has(&h, "The ground my-ground is in no file yet"));
    assert!(has(&h, "Typical, assumed or not given"));
    screen_shot(&mut h, "foundation-not-saved");
    let report = h.state().foundation.report().unwrap();
    assert!(report.contains("The foundation my-pad is in no file yet"));

    // Saved, the answer stays and says it no more.
    click(&mut h, "* Measures");
    let to = dir.join("Foundations/my-pad.ohlfo");
    h.state_mut().foundation.save_page_as(to.clone());
    h.run_steps(4);
    assert!(has(&h, "Saved: "));
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(
        text.contains("length = \"2.4 m\"\nwidth = \"2400 mm\""),
        "{text}"
    );
    ohl_foundation_model::foundation::FoundationType::parse(&text).unwrap();
    assert!(h.state().foundation.outcome().is_some());
    let report = h.state().foundation.report().unwrap();
    assert!(!report.contains("my-pad is in no file yet"));
}

const PAD: &str = "Foundations/pad-footing.ohlfo";
const CLAY: &str = "Foundations/clay-over-gravel.ohlgr";

fn save_key(h: &mut Harness<'static, StructureApp>) {
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    h.run_steps(4);
}

/// Read and saved unchanged: the same byte for byte. One value changed: one
/// line of the file changed, its comment kept. Undo, redo and save by the
/// keys, on the page worked on.
#[test]
fn saved_it_keeps_all_that_was_not_changed() {
    let dir = folder("bytes");
    // Windows line ends, a comment and a key of a newer program.
    let clay = std::fs::read_to_string(dir.join(CLAY)).unwrap();
    let clay = format!("\u{feff}{clay}\n# the end").replace('\n', "\r\n");
    std::fs::write(dir.join(CLAY), &clay).unwrap();
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "clay-over-gravel");
    edit(&mut h, 1);
    let copy = dir.join("Grounds/copy.ohlgr");
    std::fs::create_dir_all(dir.join("Grounds")).unwrap();
    h.state_mut().foundation.save_page_as(copy.clone());
    h.run_steps(4);
    assert_eq!(std::fs::read(&copy).unwrap(), clay.as_bytes());

    click(&mut h, "Calculation");
    edit(&mut h, 0);
    let before = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert!(is_disabled(&h, "Save") && is_disabled(&h, "Undo"));
    typed(&mut h, "Depth", 0, "2.7");
    typed(&mut h, "Weight", 0, "19");
    assert!(has(&h, "* not saved") && has(&h, "* Measures"));
    // Undo by the keys, one step a field.
    h.state_mut().undo();
    h.run_steps(3);
    assert_eq!(says(&h, "Weight", 0), "18 kN/m3");
    assert_eq!(says(&h, "Depth", 0), "2.7 m");
    h.state_mut().redo();
    h.run_steps(3);
    assert_eq!(says(&h, "Weight", 0), "19 kN/m3");
    click(&mut h, "Undo");
    save_key(&mut h);
    let after = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert_eq!(
        after,
        before.replace("depth = \"2.5 m\"", "depth = \"2.7 m\"")
    );
    assert!(!h.state().dirty() && h.state().foundation.unsaved().is_empty());
    // Undone after saving: the file's own text again, to be saved.
    click(&mut h, "Undo");
    assert!(has(&h, "* not saved"));
    click(&mut h, "Save");
    assert_eq!(std::fs::read_to_string(dir.join(PAD)).unwrap(), before);
}

/// What cannot be is said at its field, not only at Run; what does not read
/// is never saved, and the last that did is drawn on.
#[test]
fn what_cannot_be_is_said_at_its_field() {
    let dir = folder("wrong");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "clay-over-gravel");
    edit(&mut h, 0);
    typed(&mut h, "Depth", 0, "2.5 kN");
    assert!(is_disabled(&h, "Save"));
    assert!(h.state_mut().foundation_drawn().is_some());
    save_key(&mut h);
    assert!(has(&h, "Not saved: \"2.5 kN\" does not read"));
    click(&mut h, "Undo");
    assert_eq!(says(&h, "Depth", 0), "2.5 m");
    // Not as deep as the pad is high.
    typed(&mut h, "Depth", 0, "0.2");
    let words = h.query_all_by_label_contains("pad").count();
    assert!(has(&h, "Cannot be: ") && words > 1);
    screen_shot(&mut h, "foundation-wrong");
    click(&mut h, "Calculation");
    assert!(is_disabled(&h, "Run"));
    h.get_by_label("* Measures").click();
    h.run_steps(3);
    click(&mut h, "Undo");
    click(&mut h, "Ground layers");
    typed(&mut h, "Down to", 0, "-1");
    assert!(has(&h, "Cannot be: "));
    screen_shot(&mut h, "foundation-wrong-ground");
}

/// Left with changes not saved: asked, for another file, another structure,
/// at the end; another structure keeps them.
#[test]
fn changes_are_never_lost_unasked() {
    let dir = folder("leave");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "clay-over-gravel");
    edit(&mut h, 0);
    typed(&mut h, "Depth", 0, "2.7");
    click(&mut h, "Calculation");
    let now = "* pad-2.8";
    let now = if has(&h, now) { now } else { "* pad-footing" };
    pick(&mut h, now, "pad-with-tie-beams");
    assert!(has(&h, "changes that are not saved. Save them first?"));
    screen_shot(&mut h, "foundation-leave");
    // Escape: nothing is done.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().foundation.asking());
    assert_eq!(h.state().foundation.unsaved(), ["pad-footing.ohlfo"]);
    pick(&mut h, now, "pad-with-tie-beams");
    click(&mut h, "Don't save");
    assert!(h.state().foundation.unsaved().is_empty());
    let text = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert!(text.contains("2.5 m"));

    // The structure is not closed over them.
    edit(&mut h, 1);
    typed(&mut h, "Down to", 0, "5");
    h.state_mut().close_file();
    assert!(
        h.state()
            .message
            .as_ref()
            .unwrap()
            .0
            .contains("the foundation")
    );
    // One put before it all the same keeps them for its place.
    h.state_mut().open(&dir.join("tutorial-pole.ohls"));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    assert_eq!(h.state().foundation.unsaved(), ["clay-over-gravel.ohlgr"]);
    h.state_mut().open(&dir.join("tutorial-pylon.ohls"));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    click(&mut h, "* Ground layers");
    assert_eq!(says(&h, "Down to", 0), "5 m");
}

/// Written by another program meanwhile: never over it unasked. Used by
/// other structures: said before it is saved.
#[test]
fn another_ones_file_is_not_written_over_unasked() {
    let dir = folder("shared");
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    pick(&mut h, PICK, "pole-in-ground");
    pick(&mut h, PICK, "clay-over-gravel");
    h.state_mut().open(&dir.join("tutorial-pylon.ohls"));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "clay-over-gravel");
    edit(&mut h, 1);
    until(&mut h, "said", |h| {
        has(h, "Also picked for another structure")
    });
    assert!(has(&h, "tutorial-pole.ohls"));
    typed(&mut h, "Down to", 0, "5");
    click(&mut h, "Save");
    assert!(has(&h, "is picked for tutorial-pole.ohls too"));
    screen_shot(&mut h, "foundation-shared");
    let read = || std::fs::read_to_string(dir.join(CLAY)).unwrap();
    assert!(read().contains("to = \"6 m\""), "not before the answer");
    click(&mut h, "Save for all");
    assert!(read().contains("to = \"5 m\""));

    // Someone else writes it while it is edited here.
    typed(&mut h, "Down to", 0, "4");
    let theirs = read().replace("1.2 m", "0.9 m");
    std::fs::write(dir.join(CLAY), &theirs).unwrap();
    until(&mut h, "seen", |h| has(h, "written by another program"));
    screen_shot(&mut h, "foundation-changed");
    click(&mut h, "Save");
    click(&mut h, "Save for all");
    assert!(has(&h, "Overwriting it loses what was written there"));
    assert_eq!(read(), theirs);
    // Theirs taken, mine back by undo, then written over theirs.
    click(&mut h, "Take the file's");
    assert_eq!(says(&h, "Its depth", 0), "0.9 m");
    assert_eq!(says(&h, "Down to", 0), "5 m");
    click(&mut h, "Undo");
    assert_eq!(says(&h, "Down to", 0), "4 m");
    let theirs = read().replace("0.9 m", "1.1 m");
    std::fs::write(dir.join(CLAY), &theirs).unwrap();
    until(&mut h, "seen", |h| has(h, "written by another program"));
    click(&mut h, "Save");
    click(&mut h, "Save for all");
    assert_eq!(read(), theirs);
    click(&mut h, "Overwrite");
    assert!(read().contains("to = \"4 m\"") && read().contains("1.2 m"));
    // Gone: said, and written anew only when asked.
    typed(&mut h, "Down to", 0, "3");
    std::fs::remove_file(dir.join(CLAY)).unwrap();
    until(&mut h, "seen", |h| has(h, "is not there any more"));
    click(&mut h, "Save");
    click(&mut h, "Save for all");
    assert!(!dir.join(CLAY).exists());
    click(&mut h, "Write it anew");
    assert!(read().contains("to = \"3 m\""));
}

/// Layers added, moved and removed, each one step to undo; a layer without
/// a value lacks it, and nothing is put in its place.
#[test]
fn layers_come_and_go() {
    let dir = folder("layers");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "clay-over-gravel");
    edit(&mut h, 1);
    let ground = |h: &mut Harness<'static, StructureApp>| {
        let to = dir.join("copy.ohlgr");
        h.state_mut().foundation.save_page_as(to.clone());
        h.run_steps(3);
        std::fs::read_to_string(to).unwrap()
    };
    let before = ground(&mut h);
    click(&mut h, "Add a layer");
    assert!(has(&h, "Layer 2 of 3") && has(&h, "Still needed: "));
    assert_eq!(says(&h, "Weight", 0), "");
    typed(&mut h, "Name", 1, "Peat");
    typed(&mut h, "Down to", 0, "7");
    assert!(!has(&h, "Still needed: "));
    click(&mut h, "Up");
    assert!(has(&h, "Layer 1 of 3") && has(&h, "Cannot be: "));
    click(&mut h, "Remove the layer");
    assert!(has(&h, "Layer 1 of 2"));
    assert_eq!(ground(&mut h), before);
    for _ in 0..5 {
        click(&mut h, "Undo");
    }
    assert!(is_disabled(&h, "Undo") && is_disabled(&h, "Save"));
}

/// Beams between four feet under a pole: said before Run.
#[test]
fn what_does_not_go_under_it_is_said_before_run() {
    let dir = folder("refused");
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    pick(&mut h, PICK, "pad-with-tie-beams");
    pick(&mut h, PICK, "gravel");
    assert!(is_disabled(&h, "Run"));
    assert!(has(&h, "cannot take the two as they are"));
    assert!(has(&h, "a frame ties four feet") && !has(&h, "open here"));
    screen_shot(&mut h, "foundation-refused");
}

/// The cut follows what is typed, and its tab opens with the 3D view.
#[test]
fn the_section_follows() {
    let dir = folder("section");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-on-micropiles");
    pick(&mut h, PICK, "clay-over-gravel");
    click(&mut h, "Section");
    assert!(has(&h, "Across the line") && h.state().is_open(Panel::FoundationSection));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(3);
    edit(&mut h, 1);
    typed(&mut h, "Not counted down to", 0, "0.8");
    for said in [
        "not counted down to 0.8 m (ground report)",
        "water at 1.2 m (ground report)",
        "Bond on a micropile 170 kPa (assumed, to be confirmed)",
    ] {
        assert!(has(&h, said), "{said}");
    }
    screen_shot(&mut h, "foundation-section");
    h.get_by_label("Along the line").click();
    h.get_by_label("All feet in the cut").click();
    screen_shot(&mut h, "foundation-section-all");
    h.set_size(egui::vec2(1000.0, 700.0));
    screen_shot(&mut h, "foundation-section-small");
}

/// A pole in the ground, and beams from foot to foot, in the cut; one of the
/// two files alone is drawn too.
#[test]
fn sections_of_other_shapes() {
    let dir = folder("sections");
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    click(&mut h, "Section");
    assert!(has(&h, "Nothing to draw"));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(3);
    pick(&mut h, PICK, "pole-in-ground");
    assert!(has(&h, "No ground that reads is picked"));
    screen_shot(&mut h, "foundation-section-no-ground");
    pick(&mut h, PICK, "clay");
    screen_shot(&mut h, "foundation-section-pole");
    h.state_mut().open(&dir.join("tutorial-pylon.ohls"));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    pick(&mut h, PICK, "pad-with-tie-beams");
    pick(&mut h, PICK, "gravel");
    screen_shot(&mut h, "foundation-section-beams");
}

/// The window closed with changes not saved: asked, and saved together.
#[test]
fn closing_asks_for_them_too() {
    let dir = folder("closing");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    edit(&mut h, 0);
    typed(&mut h, "Depth", 0, "2.7");
    let close = egui::ViewportEvent::Close;
    let root = egui::ViewportId::ROOT;
    (h.input_mut().viewports.entry(root).or_default().events).push(close);
    h.run_steps(3);
    assert!(has(&h, "Changes not saved: pad-footing.ohlfo"));
    click(&mut h, "Save and close");
    let text = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert!(text.contains("depth = \"2.7 m\""));
}

/// What the line says T2 stands on, written to its values as OHL-Design
/// does.
fn line_says(h: Option<&mut Harness<'static, StructureApp>>, values: &Path, f: Option<[&str; 2]>) {
    use crate::made_ui_tests as made;
    static AHEAD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(10);
    let mut v = made::values(20_000.0, &["calm"]);
    v.foundation = f.map(
        |[foundation, ground]| ohl_structure_loads::PlacedFoundation {
            foundation_type: Some(foundation.into()),
            ground: Some(ground.into()),
            confirmed: false,
            at: [2_600_030.0, 1_200_040.0, 480.0],
            crs: Some("EPSG:2056".into()),
        },
    );
    v.at_needed_version().save(values).unwrap();
    if let Some(h) = h {
        let ahead = AHEAD.fetch_add(10, std::sync::atomic::Ordering::Relaxed);
        made::touched(h, values, ahead);
    }
}

/// Opened from the line: what it says the structure stands on is picked by
/// itself, found by the ids in the files. The line's word followed when it
/// changes, a pick of the user's kept and said; an id no file or two files
/// say picks nothing.
#[test]
fn what_the_line_says_is_picked() {
    use crate::made_ui_tests as made;
    let (path, user) = made::folder("of-line", None);
    let dir = path.parent().unwrap();
    let foundations = dir.join("Foundations");
    copy(&examples().join("foundations"), &foundations);
    // The ground's own place: 50 m from T2.
    let gravel = foundations.join("gravel.ohlgr");
    let text = std::fs::read_to_string(&gravel).unwrap();
    let id = "id = \"gravel\"\n";
    assert!(text.contains(id));
    let placed = "position = [2600000.0, 1200000.0, 470.0]\ncrs = \"EPSG:2056\"\n";
    std::fs::write(&gravel, text.replace(id, &format!("{id}{placed}"))).unwrap();
    let values = ohl_structure_loads::line_values_path(&path, "T2");
    line_says(None, &values, Some(["pad-2.8", "gravel"]));
    let mut h = made::open(&path, &user, Some(values.clone()));
    h.state_mut().focus(Panel::Foundation);
    h.run_steps(4);
    assert!(!has(&h, "Pick a foundation first") && !has(&h, "Pick a ground first"));
    assert!(has(&h, "As the line says, taken 50.0 m from the structure"));
    assert!(has(&h, "Not confirmed for this structure"));
    screen_shot(&mut h, "foundation-of-line");
    // The line says another: followed.
    line_says(Some(&mut h), &values, Some(["block-1.6", "clay"]));
    until(&mut h, "followed", |h| has(h, "distance"));
    assert!(!has(&h, "Not the line's") && !has(&h, "taken 50.0 m"));
    // The user picks another here: kept, and said.
    pick(&mut h, "block", "pad-footing");
    assert!(has(&h, "Not the line's: there it is foundation block-1.6"));
    line_says(Some(&mut h), &values, Some(["pad-2.4-tied", "clay"]));
    until(&mut h, "said", |h| {
        has(h, "there it is foundation pad-2.4-tied")
    });
    h.get_by_label("Take the line's").click();
    h.run_steps(4);
    assert!(!has(&h, "Not the line's"));
    // An id no file says, and one that two say: said, none picked.
    std::fs::copy(
        foundations.join("clay.ohlgr"),
        foundations.join("clay-2.ohlgr"),
    )
    .unwrap();
    line_says(Some(&mut h), &values, Some(["pad-9", "clay"]));
    until(&mut h, "none picked", |h| {
        has(h, "Pick a foundation first") && has(h, "clay-2.ohlgr")
    });
    assert!(has(&h, "The line: ") && has(&h, "pad-9"));
    // The missing one appears: picked.
    let pad = std::fs::read_to_string(foundations.join("pad-footing.ohlfo")).unwrap();
    let pad = pad.replace("id = \"pad-2.8\"", "id = \"pad-9\"");
    std::fs::write(foundations.join("pad-9.ohlfo"), pad).unwrap();
    until(&mut h, "found", |h| !has(h, "Pick a foundation first"));
}
