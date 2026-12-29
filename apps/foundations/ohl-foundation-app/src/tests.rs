// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The window driven as a user would, with the tutorial's pylon, the example foundations and the example plugin
//! (`plugins/examples/foundation-check-example`: invented rules): files
//! picked, run, clicked through, out of date after a change, stopped; the
//! same numbers as the functions the command line calls; the load cases of a
//! design code. With `OHL_RENDER_PNG`, the user guide's pictures.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use ohl_foundation_calc::feet::Places;
use ohl_foundation_model::choice::Choice;
use ohl_structure_loads::{
    PlacedValues, foundation_choice_path, line_values_path, made_cases_path,
};

use crate::app::{FoundationsApp, Panel};
use crate::opened::Place;

mod line;
mod parts;
mod sizes;
mod steel;
mod tools;
mod tutorial;

const PLUGIN: &str = "foundation-check-example";

/// The foot `id` of the last answer as the window names it: with where it
/// stands.
fn foot_there(h: &Harness<'static, FoundationsApp>, id: &str) -> String {
    let feet = &h.state().panel.loads().unwrap().feet;
    let out = format!("foot {}", Places::of(feet).named(id));
    assert!(out.ends_with(')'), "{out}");
    out
}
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
    folder_named(&format!("ohl-foundation-{tag}-{}", std::process::id()))
}

/// The same under a name that can be seen in a picture.
fn folder_named(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(name));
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

/// Whether the wind on a structure has its force coefficients, which the
/// plugin `sia263` gives: without it the wind is less, and what governs a
/// foundation is something else. False: not built.
fn with_wind() -> bool {
    if let Err(why) = ohl_structure_link::plugin_check::load_values::wind() {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "no coefficients for the wind: {why}"
        );
        eprintln!("skipping: no coefficients for the wind: {why}");
        return false;
    }
    true
}

fn open(file: &Path) -> Harness<'static, FoundationsApp> {
    open_at(on_its_own(file))
}

fn open_at(place: Place) -> Harness<'static, FoundationsApp> {
    let mut builder = Harness::builder()
        .with_size(egui::vec2(1500.0, 900.0))
        .with_max_steps(8);
    if ohl_render::headless_device().is_ok() {
        builder = builder.wgpu();
    }
    let mut h = builder.build_eframe(move |cc| {
        let mut app = FoundationsApp::new(cc.wgpu_render_state.clone(), None);
        app.started.dry_run = Some(Vec::new());
        app.open(place);
        app
    });
    until(&mut h, "read", is_read);
    h
}

/// Every frame a test here draws is read: a note NOT ON THE SAFE SIDE, NOT
/// CHECKED or NOT ALL CHECKED in another colour than red fails it.
pub(crate) fn watch_colours(ctx: &egui::Context) {
    ctx.add_plugin(ohl_ui::painted::Watch { is_note });
    ctx.add_plugin(NoMarks);
}

/// Nor is any text painted, a hover's too, with the marks the programs' notes
/// have in files (a field between backticks, a page between asterisks): the
/// windows take them out (`ohl_foundation_ui`'s notes).
struct NoMarks;

impl egui::Plugin for NoMarks {
    fn debug_name(&self) -> &'static str {
        "NoMarks"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        // (The background is in no list of areas.)
        let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
        layers.push(egui::LayerId::background());
        let all = ctx.graphics(|g| {
            let lists = layers.iter().filter_map(|l| g.get(*l));
            ohl_ui::painted::texts(lists.flat_map(|l| l.all_entries().map(|s| &s.shape)))
        });
        for (t, _) in &all {
            let without = ohl_document::without_marks(t, &ohl_document::Typed::default());
            assert_eq!(without, t.as_str(), "painted with its marks");
        }
    }
}

/// Whether `text` is a note: not the head line over a line's structures, which
/// only counts them ("12 structures: 3 with nothing to settle, NOT ON THE SAFE
/// SIDE") and has the colour of the worst.
fn is_note(text: &str) -> bool {
    let counts = (text.split_once(" structures: "))
        .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()));
    !counts && ohl_document::is_warning(text)
}

/// Nothing is being read any more.
fn is_read(h: &Harness<'static, FoundationsApp>) -> bool {
    let o = h.state().opened.as_ref().unwrap();
    o.read().is_some() && !o.is_reading()
}

/// Another structure opened in its place.
fn go_to(h: &mut Harness<'static, FoundationsApp>, file: &Path) {
    h.state_mut().open(on_its_own(file));
    until(h, "read", is_read);
}

fn on_its_own(file: &Path) -> Place {
    Place {
        file: file.to_path_buf(),
        ..Place::default()
    }
}

/// The window's picture `OHL_RENDER_PNG` asks for.
fn screen_shot(h: &mut Harness<'static, FoundationsApp>, name: &str) {
    let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") else {
        return;
    };
    if ohl_render::headless_device().is_err() {
        return;
    }
    // (What was said of a file names this computer's folders.)
    h.state_mut().message = None;
    // (Without the sign that the plugins are still asked.)
    let asked = |h: &Harness<'static, FoundationsApp>| {
        h.query_all_by_role(egui::accesskit::Role::ProgressIndicator)
            .next()
            .is_none()
    };
    until(h, "nothing going on", asked);
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = h.render().unwrap();
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

fn has(h: &Harness<'static, FoundationsApp>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// Frames until `done`, 5 min at most.
fn until(
    h: &mut Harness<'static, FoundationsApp>,
    what: &str,
    done: impl Fn(&Harness<'static, FoundationsApp>) -> bool,
) {
    let start = Instant::now();
    while !done(h) {
        assert!(start.elapsed() < Duration::from_secs(300), "{what}");
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    h.run_steps(4);
}

/// Opens the box that shows `now` and takes `entry`.
fn pick(h: &mut Harness<'static, FoundationsApp>, now: &str, entry: &str) {
    use egui_kittest::kittest::NodeT;
    let shown = |n: &egui_kittest::Node| n.accesskit_node().value().is_some_and(|v| v == now);
    h.query_all_by_role(egui::accesskit::Role::ComboBox)
        .find(shown)
        .unwrap_or_else(|| panic!("no box shows {now:?}"))
        .click();
    h.run_steps(3);
    h.get_by_label(entry).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(entry).click();
    h.run_steps(3);
}

/// The 3D view close to the foundation: `half` m to all sides of the feet.
fn look_at_the_feet(h: &mut Harness<'static, FoundationsApp>, half: f64) {
    h.state_mut().look_at_the_feet(half);
    h.run_steps(30);
}

fn run(h: &mut Harness<'static, FoundationsApp>) {
    // (The plugins may still be asked: greyed until they are.)
    until(h, "ready to run", |h| !is_disabled(h, "Run"));
    h.get_by_label("Run").click();
    h.run_steps(1);
    until(h, "the run", |h| {
        !h.state().panel.running() && h.state().panel.loads().is_some()
    });
}

/// The one named `label` drawn last: the panel's own, below the buttons of
/// the window's head.
fn last<'t>(h: &'t Harness<'static, FoundationsApp>, label: &'t str) -> egui_kittest::Node<'t> {
    (h.query_all_by_label(label).last()).unwrap_or_else(|| panic!("no {label:?}"))
}

fn is_disabled(h: &Harness<'static, FoundationsApp>, label: &str) -> bool {
    use egui_kittest::kittest::NodeT;
    last(h, label).accesskit_node().is_disabled()
}

fn is_ticked(h: &Harness<'static, FoundationsApp>, label: &str) -> bool {
    use egui_kittest::kittest::NodeT;
    last(h, label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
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
    assert!(!h.state().panel.running(), "Run never by itself");
    run(&mut h);
    assert!(has(&h, "Calculated, not checked: no design code asked"));
    assert!(!has(&h, "Verdict"), "no verdict without a design code");
    assert!(
        has(&h, "Not checked (") && has(&h, "What to do: "),
        "what is not calculated is counted"
    );
    // What the structure leaves out of its loads has a count and a list of its
    // own, in the report too; what its methods leave out also.
    for heading in [
        "Not on the safe side (",
        "The foundation (",
        "The structure's loads (",
        "The methods themselves (",
    ] {
        assert!(has(&h, heading), "{heading}");
    }
    let report = h.state().panel.report().unwrap();
    assert!(report.contains(&ohl_document::esc(
        "NOT ON THE SAFE SIDE, of the structure's loads: "
    )));
    assert!(report.contains("body-L0-1 (") && report.contains("The feet, seen with the line"));
    assert!(!is_disabled(&h, "Report\u{2026}"));
    // The place clicked is marked in 3D.
    let before = h.state_mut().foundation_drawn();
    let foot = foot_there(&h, "body-L0-1");
    click(&mut h, &foot);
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
    // The structure is saved in OHL-Structure: read again.
    let file = dir.join("tutorial-pylon.ohls");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("\nname = \"", "\nname = \"Another ")).unwrap();
    until(&mut h, "read again", |h| has(h, "Out of date"));
    assert!(has(&h, "The structure was changed: read again"));
    until(&mut h, "ready again", |h| !is_disabled(h, "Run"));
    // One that does not read now: said, not run, and seen as it was.
    std::fs::write(&file, "id = 3").unwrap();
    until(&mut h, "said", |h| has(h, "It does not read now"));
    assert!(is_disabled(&h, "Run"));
    assert!(h.state_mut().foundation_drawn().is_some());
    // As it was: the result is of it again only once it is run.
    std::fs::write(&file, &text).unwrap();
    until(&mut h, "reads", |h| !has(h, "It does not read now"));
}

#[test]
fn judged_by_a_plugin_as_the_command_line_judges() {
    let dir = folder("judged");
    if !with_plugin(&dir) || !with_wind() {
        return;
    }
    let file = dir.join("tutorial-pylon.ohls");
    let mut h = open(&file);
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    until(&mut h, "the plugin found", |h| {
        h.state().panel.checks().contains(&APART)
    });
    h.state_mut().panel.pick_norm(Some(APART.into()));
    h.run_steps(2);
    run(&mut h);
    let foot = foot_there(&h, "body-L0-1");
    click(&mut h, &foot);
    h.run_steps(3);
    look_at_the_feet(&mut h, 4.0);
    screen_shot(&mut h, "foundation-judged");
    // The outcome, what is open and what is NOT ON THE SAFE SIDE stand above
    // the table, in view.
    let bottom = |h: &Harness<'static, FoundationsApp>, text: &str| {
        h.get_all_by_label_contains(text)
            .next()
            .unwrap()
            .rect()
            .bottom()
    };
    let table = h.get_by_label("Verdict").rect().top();
    // The verdicts are in view too, however long the names of clauses are.
    assert!(h.get_by_label("Verdict").rect().right() < 560.0);
    for text in ["To settle first: ", "Not checked (", "The foundation ("] {
        assert!(bottom(&h, text) < table, "{text}");
    }
    let shown = h.state().panel.outcome().unwrap().to_owned();

    // The same by the functions the command line calls.
    use ohl_foundation_link::check::{Inside, Norm, check};
    let read = |f: &str| std::fs::read_to_string(dir.join("Foundations").join(f)).unwrap();
    let foundation =
        ohl_foundation_model::foundation::FoundationType::parse(&read("pad-footing.ohlfo"))
            .unwrap();
    let ground = ohl_foundation_model::ground::GroundProfile::parse(&read("gravel.ohlgr")).unwrap();
    let sections = ohl_structure_link::section_library(&dir.join("Sections")).unwrap();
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
            stands: Default::default(),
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
    let inside = Inside {
        profiles: &ohl_foundation_model::inside::Profiles::default(),
        at_limit: &[],
        slope: None,
    };
    let c = check(&norm, &input, &results, Some(&structure), inside);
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
    let checked = h.state().panel.checked().unwrap();
    let ours: Vec<_> = checked.verdicts.iter().map(usage).collect();
    assert_eq!(ours, theirs);
    assert!(!ours.is_empty());
    assert_eq!(checked.not_judged, c.not_judged);
    assert!(
        shown.starts_with(&ohl_foundation_link::check_report::outcome(&c)),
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
    h.state_mut().panel.stop();
    until(&mut h, "it to stop", |h| !h.state().panel.running());
    assert!(has(&h, "stopped: nothing was calculated"));
    assert!(h.state().panel.outcome().is_none());
    // And once more to the end.
    run(&mut h);
    assert!(h.state().panel.outcome().is_some());
    screen_shot(&mut h, "foundation-tied");
}

/// Help: the manual, and the licences of what the program holds of others.
#[test]
fn help_names_the_guide_and_the_licences() {
    let mut h = open(&folder("help").join("tutorial-pylon.ohls"));
    h.get_by_label("Help").click();
    h.run_steps(4);
    h.get_by_label("User guide\u{2026}");
    h.get_by_label(ohl_ui::manual::NOTICES_LABEL);
}

/// What was picked comes back for its structure, not for another one.
#[test]
fn picks_belong_to_the_structure() {
    let dir = folder("picks");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "clay");
    go_to(&mut h, &dir.join("tutorial-pole.ohls"));
    assert!(has(&h, "Pick a foundation first"));
    pick(&mut h, PICK, "pole-in-ground");
    pick(&mut h, PICK, "clay-over-gravel");
    run(&mut h);
    look_at_the_feet(&mut h, 2.5);
    screen_shot(&mut h, "foundation-pole");
    go_to(&mut h, &dir.join("tutorial-pylon.ohls"));
    assert!(!has(&h, "Pick a foundation first") && !has(&h, "Pick a ground first"));
    assert!(h.state().panel.outcome().is_none(), "none of the pole's");
}

/// Opened from the line with load cases a design code made: those load the
/// foundation, and that the others do not is said; made for another state of
/// the line, nothing is run. The line's own load cases without them.
#[test]
fn the_made_load_cases_load_it() {
    let (place, dir) = at_t2("made");
    let mut h = open_at(place.clone());
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    assert!(has(&h, "type-02 at T2"));
    assert!(has(&h, "load cases of its load table"));
    // They are made in OHL-Structure, opened at the same place.
    h.get_by_label("Load cases\u{2026}").click();
    h.run_steps(3);
    let started = h.state_mut().started.dry_run.clone().unwrap();
    let [(program, arguments)] = &started[..] else {
        panic!("{started:?}");
    };
    assert_eq!(*program, "ohl-structure");
    let after = |flag: &str| {
        let k = arguments.iter().position(|a| a == flag).unwrap();
        arguments[k + 1].clone()
    };
    assert_eq!(arguments[0], place.file.as_os_str());
    assert_eq!(after("--structure"), "T2");
    let values = place.line_values.clone().unwrap();
    assert_eq!(after("--line-values"), values.as_os_str());
    // Made there, they are here.
    let made = made_cases_path(&place.file, "T2");
    make(&place).save(&made).unwrap();
    until(&mut h, "read", |h| has(h, "1 load cases by Example rules"));
    assert!(has(&h, "Only the made load cases load the foundation: "));
    run(&mut h);
    let a = h.state().panel.loads().expect("calculated");
    assert_eq!(a.cases[0].clause, "Example rules, E 6");
    assert!(a.cases.iter().all(|c| c.own_factor.is_some()));
    // The feet drawn before a run are those it loads.
    let mut drawn = h.state().opened.as_ref().unwrap().feet();
    let mut loaded: Vec<_> = a.feet.iter().map(|f| f.position).collect();
    let by = |a: &[f64; 3], b: &[f64; 3]| a.partial_cmp(b).unwrap();
    drawn.sort_by(by);
    loaded.sort_by(by);
    assert_eq!(drawn.len(), loaded.len());
    for (a, b) in drawn.iter().zip(&loaded) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-6), "{a:?} {b:?}");
    }
    // Another foundation in the line is no other load: the result stays.
    let mut v = values_of(20_000.0);
    v.foundation = Some(Default::default());
    write(&v, &values);
    until(&mut h, "read", is_read);
    std::thread::sleep(crate::opened::LOOK);
    until(&mut h, "read", is_read);
    assert!(!has(&h, "Out of date"));
    // The line pulls more: the made ones are not its of now.
    write(&values_of(25_000.0), &values);
    until(&mut h, "not the line's of now", |h| {
        has(h, "Make the load cases again, in OHL-Structure: ")
    });
    assert!(is_disabled(&h, "Run"));
    assert!(has(&h, "Out of date"));
    std::fs::remove_file(&made).unwrap();
    until(&mut h, "its own again", |h| {
        has(h, "load cases of its load table")
    });
    std::fs::remove_dir_all(&dir).ok();
}

/// The line says how far the feet have moved: said beside the loads, and the
/// loads on the foundation are those of the structure standing so.
#[test]
fn measured_foot_movements_are_said_and_taken() {
    use ohl_structure_loads::{PlacedFeet, PlacedFoot};
    let (place, _dir) = at_t2("moved");
    let mut h = open_at(place.clone());
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    assert!(!has(&h, "moved feet"));
    run(&mut h);
    let on = |h: &Harness<'static, FoundationsApp>| {
        let l = h.state().panel.loads().unwrap();
        let all = l.cases.iter().flat_map(|c| c.feet.iter().map(|f| f.force));
        all.collect::<Vec<_>>()
    };
    let before = on(&h);
    let foot = {
        let o = h.state().opened.as_ref().unwrap();
        let joints = &o.read().unwrap().geometry.joints;
        joints.iter().find(|j| j.2).unwrap().0.clone()
    };
    let mut v = values_of(20_000.0);
    v.feet = Some(PlacedFeet {
        source: "levelling".into(),
        date: "2025-05-04".into(),
        feet: vec![PlacedFoot {
            joint: foot.clone(),
            translation: [0.0, 0.0, -0.03],
            tilt_deg: [0.0, 0.0],
        }],
    });
    write(&v, &line_values_path(&place.file, "T2"));
    until(&mut h, "said", |h| {
        has(h, "on its moved feet, as measured (levelling, 2025-05-04)")
    });
    assert!(has(
        &h,
        &format!("{foot}: across 0.0, ahead 0.0, up -30.0 mm")
    ));
    assert!(has(&h, "Out of date"));
    run(&mut h);
    let after = on(&h);
    // (Each load case on the feet as built and on the moved ones: both load
    // the foundation.)
    assert_eq!(after.len(), 2 * before.len());
    assert!(before.iter().all(|f| after.contains(f)));
    let largest = |of: &[[f64; 3]]| of.iter().map(|f| f[2].abs()).fold(0.0, f64::max);
    let (built, moved) = (largest(&before), largest(&after));
    assert!(moved > built + 100.0, "{built} N, {moved} N");
}

/// A pole its ground does not hold: why there is no result on giving feet,
/// and what can be done, before every note.
#[test]
fn a_pole_the_ground_does_not_hold() {
    if !with_wind() {
        return;
    }
    let dir = folder("falls");
    let pole = dir.join("Foundations/pole-in-ground.ohlfo");
    let shallow = (std::fs::read_to_string(&pole).unwrap()).replace("3.4 m", "2.4 m");
    std::fs::write(&pole, shallow).unwrap();
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    pick(&mut h, PICK, "pole-in-ground");
    pick(&mut h, PICK, "gravel");
    click(&mut h, GIVE);
    run(&mut h);
    let on = h.state().panel.on_giving().unwrap().clone();
    assert!(on.nothing() && !on.fails.is_empty(), "{on:?}");
    for words in [
        "fails under this load case",
        "the ground does not hold the foundation",
        "What can be done: set it deeper or wider",
    ] {
        assert!(has(&h, words), "{words}");
    }
    // Counted beside the other counts, which never scroll away.
    let count = format!("on giving feet: {}", on.outcome().len());
    assert!(has(&h, &count), "{count}");
    screen_shot(&mut h, "foundation-pole-falls");
}

/// The tick is off to begin with; with it the answer is another one, asked
/// for again, with what came of the structure and how far its feet move.
#[test]
fn the_feet_give() {
    if !with_wind() {
        return;
    }
    let dir = folder("giving");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    assert!(!is_ticked(&h, GIVE));
    run(&mut h);
    let firm = h.state().panel.loads().unwrap().clone();
    assert!(h.state().panel.on_giving().is_none());
    click(&mut h, GIVE);
    assert!(is_ticked(&h, GIVE) && has(&h, "Out of date"));
    assert!(has(&h, "the check can only get worse, never better"));
    assert!(has(&h, "It can go on after the survey"));
    run(&mut h);
    {
        let p = &h.state().panel;
        let (on, loads) = (p.on_giving().unwrap(), p.loads().unwrap());
        assert_eq!(on.states.len(), 16);
        assert_eq!(loads.cases[..firm.cases.len()], firm.cases[..]);
        assert_eq!(on.reach().len(), 4 * firm.cases.len());
        let report = p.report().unwrap();
        assert!(report.contains("The structure on giving feet"));
        assert!(report.contains("no prediction") || loads.failed.is_empty());
    }
    assert!(has(&h, "16 states of the feet") && has(&h, "Not moving"));
    // Of the notes the headings with their numbers; they open to all of them.
    let note = "Left out: what its lean and settlement do to the wires";
    assert!(!has(&h, note));
    click(&mut h, ohl_ui::notes::OPEN_ALL);
    assert!(has(&h, note));
    click(&mut h, ohl_ui::notes::CLOSE_ALL);
    assert!(!has(&h, note));
    look_at_the_feet(&mut h, 4.0);
    h.set_size(egui::vec2(1500.0, 1300.0));
    h.run_steps(4);
    let title = "The structure on giving feet";
    h.get_by_label(title).scroll_to_me();
    screen_shot(&mut h, "foundation-giving");
    h.set_size(egui::vec2(1500.0, 900.0));
    h.run_steps(4);
    // In ground that has slipped its feet get to what they hold.
    edit(&mut h, 1);
    typed(&mut h, "Strength left after a slip", 0, "0.25");
    click(&mut h, "Calculation");
    run(&mut h);
    let on = h.state().panel.on_giving().unwrap().clone();
    assert!(!on.at_limits().is_empty() && has(&h, "Feet at their resistance: "));
    assert!(has(&h, "moves on by") && has(&h, "of the loads beside the own weight"));
    h.set_size(egui::vec2(1500.0, 1300.0));
    h.run_steps(4);
    h.get_by_label_contains("Feet at their resistance: ")
        .scroll_to_me();
    screen_shot(&mut h, "foundation-limits");
    h.set_size(egui::vec2(1500.0, 900.0));
    h.run_steps(4);
    // Kept with the structure; tied by beams they give too, those on
    // micropiles where the ground says what holds a pile: this one does not,
    // which is said before Run.
    pick(&mut h, "pad-footing", "pad-with-tie-beams");
    until(&mut h, "taken", |h| !is_disabled(h, "Run"));
    pick(&mut h, "pad-with-tie-beams", "pad-on-micropiles");
    assert!(has(&h, "how its micropiles give is not known"));
    assert!(is_disabled(&h, "Run"));
    click(&mut h, GIVE);
    until(&mut h, "taken", |h| !is_disabled(h, "Run"));
}

const GIVE: &str = "The feet give";

/// Of a structure in no line the measured movements are a file of its own,
/// made and saved here.
#[test]
fn feet_that_have_moved() {
    let dir = folder("slip");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    run(&mut h);
    let firm = h.state().panel.loads().unwrap().cases.len();
    let foot = h.state().panel.loads().unwrap().feet[0].id.clone();
    new(&mut h, 2);
    assert!(has(&h, "Still needed: Foot"));
    typed(&mut h, "Structure", 0, "Invented pylon 12");
    typed(&mut h, "Measured by", 0, "levelling");
    typed(&mut h, "On", 0, "2026-05-04");
    typed(&mut h, "Foot", 0, &foot);
    // As in OHL-Design: mm, each its own field; the file has m.
    typed(&mut h, "Up, mm", 0, "deep");
    assert!(has(&h, "not a number"));
    typed(&mut h, "Up, mm", 0, "-25");
    assert!(!has(&h, "not a number"));
    assert_eq!(says(&h, "Up, mm", 0), "-25");
    assert!(!has(&h, "Still needed: "));
    screen_shot(&mut h, "foundation-moved");
    let to = dir.join("pylon-12.ohlfm");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let read = ohl_foundation_link::FootMovements::parse(&std::fs::read_to_string(&to).unwrap());
    assert_eq!(
        read.unwrap().movements.feet[0].translation,
        [0.0, 0.0, -0.025]
    );
    click(&mut h, "Calculation");
    assert!(has(&h, "It can go on after the survey"));
    run(&mut h);
    let loads = h.state().panel.loads().unwrap();
    assert_eq!(loads.cases.len(), 2 * firm);
    assert!(has(&h, "The foundation ("));
    let report = h.state().panel.report().unwrap();
    assert!(report.contains("a slip took of it"));
    // The strength it has left, typed in for the ground.
    edit(&mut h, 1);
    typed(&mut h, "Strength left after a slip", 0, "0.6");
    click(&mut h, "Calculation");
    run(&mut h);
    let report = h.state().panel.report().unwrap();
    assert!(!report.contains("a slip took of it"));
    assert!(report.contains("the ground has slipped: 60 % of its strength is left"));
    // Another structure has none of it; back again it is picked.
    go_to(&mut h, &dir.join("tutorial-pole.ohls"));
    assert!(!has(&h, "pylon-12"));
    go_to(&mut h, &dir.join("tutorial-pylon.ohls"));
    h.run_steps(4);
    assert_eq!(boxes(&h).iter().filter(|v| *v == "pylon-12").count(), 1);
}

/// What the boxes to pick from show.
fn boxes(h: &Harness<'static, FoundationsApp>) -> Vec<String> {
    h.query_all_by_role(egui::accesskit::Role::ComboBox)
        .filter_map(|n| n.value())
        .collect()
}

/// The example structure type-02 at T2 of an invented line.
fn at_t2(tag: &str) -> (Place, PathBuf) {
    at_t2_in(folder(tag))
}

fn at_t2_in(dir: PathBuf) -> (Place, PathBuf) {
    let file = dir.join("type-02.ohls");
    let from = examples().join("synthetic-line/Structures/type-02.ohls");
    std::fs::copy(from, &file).unwrap();
    let values = line_values_path(&file, "T2");
    write(&values_of(20_000.0), &values);
    let place = Place {
        file,
        placed: Some("T2".into()),
        line_values: Some(values),
        ..Place::default()
    };
    (place, dir)
}

fn write(v: &PlacedValues, to: &Path) {
    v.clone().at_needed_version().save(to).unwrap();
}

/// Invented values at T2: a wire to T1 and one to T3, each pulling `pull` N.
fn values_of(pull: f64) -> PlacedValues {
    use ohl_structure_loads::{
        CaseSource, EndPull, LinePoint, LineQuantity, LineValue, SpanSide, WireAttachment, WireEnd,
    };
    let mut v = PlacedValues::pending("T2", "test line", "type-02", "");
    v.note = None;
    v.cases = vec!["calm".into()];
    v.sources = vec![CaseSource::LoadCase];
    v.values.points.push(LinePoint {
        label: "A1".into(),
        sets: vec![1],
        phases: vec![],
        ..LinePoint::default()
    });
    for (quantity, value) in [
        (LineQuantity::Transverse, 500.0),
        (LineQuantity::Longitudinal, 0.0),
        (LineQuantity::Vertical, 6000.0),
        (LineQuantity::PullBackLongitudinal, -pull),
        (LineQuantity::PullAheadLongitudinal, pull),
    ] {
        v.values.values.push(LineValue {
            case: "calm".into(),
            point: Some("A1".into()),
            set: None,
            quantity,
            value,
        });
    }
    for (side, to, way) in [(SpanSide::Back, "T1", -1.0), (SpanSide::Ahead, "T3", 1.0)] {
        v.wire_ends.push(WireEnd {
            section: "S1".into(),
            set: 1,
            points: vec!["A1".into()],
            at: [-3.0, 0.0, 20.0],
            side,
            to: to.into(),
            direction: [0.0, way],
            wind_from_right: [-1.0, 0.0],
            span: 300.0,
            section_length: 1200.0,
            attachment: WireAttachment::Suspended,
            earth: false,
            system: None,
            circuit: String::new(),
            phase: "L1".into(),
            wire_type: "invented".into(),
            subconductors: 1,
            pulls: vec![EndPull {
                case: "calm".into(),
                pull: [0.0, way * pull],
            }],
            no_pulls: None,
        });
    }
    v
}

/// One load case of an invented code, as OHL-Structure keeps what a plugin
/// made for `place`.
fn make(place: &Place) -> ohl_structure_link::made_cases::MadeCases {
    use ohl_plugins::structure_load_cases as plugin;
    use ohl_structure_link::made_cases::{self, MadeBy, MadeEntries};
    let text = std::fs::read_to_string(&place.file).unwrap();
    let t = ohl_structure_edit::StructureFile::parse(&text, Some(&place.file)).unwrap();
    let v = PlacedValues::load(place.line_values.as_ref().unwrap()).unwrap();
    let none = ohl_foundation_link::SectionLibrary::default();
    let dir = place.file.parent().unwrap();
    let s = made_cases::sent(t.structure(), dir, &none, &v, None)
        .and_then(|s| made_cases::with_parameters(s, Some(dir), "example"))
        .unwrap();
    let by = MadeBy {
        plugin: "example".into(),
        version: "0.1.0".into(),
        hash: "00".into(),
        code: "Example rules".into(),
    };
    let case = plugin::LoadCase {
        name: "storm".into(),
        clause: "E 6".into(),
        groups: Vec::new(),
        sentence: "An invented case.".into(),
        stage: None,
        twin_of: None,
        states: Vec::new(),
        pulls: Vec::new(),
        winds: Vec::new(),
        points: vec![plugin::PointLoad {
            point: "A1".into(),
            force: (20_000.0, 0.0, 9_000.0),
            what: "invented".into(),
        }],
        factor: 1.4,
        factor_from: "7.9".into(),
        notes: Vec::new(),
    };
    let answer = plugin::Made {
        cases: vec![case],
        notes: Vec::new(),
        replaces: Vec::new(),
    };
    let mut m = made_cases::made(by, MadeEntries::default(), &s, &answer);
    m.confirmed = Some(made_cases::Confirmation::default());
    m
}

/// The `nth` box named `label`.
fn typed(h: &mut Harness<'static, FoundationsApp>, label: &str, nth: usize, text: &str) {
    use egui::accesskit::Role;
    let all = |h: &Harness<'static, FoundationsApp>| {
        h.query_all_by_role_and_label(Role::TextInput, label)
            .count()
    };
    assert!(all(h) > nth, "no field {label:?} ({nth})");
    let find = |h: &Harness<'static, FoundationsApp>, f: &dyn Fn(egui_kittest::Node)| {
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
fn says(h: &Harness<'static, FoundationsApp>, label: &str, nth: usize) -> String {
    use egui::accesskit::Role;
    h.query_all_by_role_and_label(Role::TextInput, label)
        .nth(nth)
        .and_then(|n| n.value())
        .unwrap_or_else(|| panic!("no field {label:?} ({nth})"))
}

/// Takes `entry` in the box named `label`.
fn choose(h: &mut Harness<'static, FoundationsApp>, label: &str, entry: &str) {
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

fn click(h: &mut Harness<'static, FoundationsApp>, label: &str) {
    last(h, label).click();
    h.run_steps(4);
}

/// The button "New…" of the foundation (0) or the ground (1).
fn new(h: &mut Harness<'static, FoundationsApp>, nth: usize) {
    h.query_all_by_label("New\u{2026}")
        .nth(nth)
        .unwrap()
        .click();
    h.run_steps(4);
}

/// The button "Edit" of the foundation (0) or the ground (1).
fn edit(h: &mut Harness<'static, FoundationsApp>, nth: usize) {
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
    click(&mut h, "One footing for each foot");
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
    let report = h.state().panel.report().unwrap();
    assert!(report.contains("The foundation my-pad is in no file yet"));

    // Saved, the answer stays and says it no more.
    click(&mut h, "* Measures");
    let to = dir.join("Foundations/my-pad.ohlfo");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    assert!(has(&h, "Saved: "));
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(
        text.contains("length = \"2.4 m\"\nwidth = \"2400 mm\""),
        "{text}"
    );
    ohl_foundation_model::foundation::FoundationType::parse(&text).unwrap();
    assert!(h.state().panel.outcome().is_some());
    let report = h.state().panel.report().unwrap();
    assert!(!report.contains("my-pad is in no file yet"));
}

const PAD: &str = "Foundations/pad-footing.ohlfo";
const CLAY: &str = "Foundations/clay-over-gravel.ohlgr";

fn save_key(h: &mut Harness<'static, FoundationsApp>) {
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
    h.state_mut().panel.save_page_as(copy.clone());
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
    h.state_mut().panel.undo();
    h.run_steps(3);
    assert_eq!(says(&h, "Weight", 0), "18 kN/m3");
    assert_eq!(says(&h, "Depth", 0), "2.7 m");
    h.state_mut().panel.redo();
    h.run_steps(3);
    assert_eq!(says(&h, "Weight", 0), "19 kN/m3");
    click(&mut h, "Undo");
    save_key(&mut h);
    let after = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert_eq!(
        after,
        before.replace("depth = \"2.5 m\"", "depth = \"2.7 m\"")
    );
    assert!(h.state().panel.unsaved().is_empty());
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
    assert!(!h.state().panel.asking());
    assert_eq!(h.state().panel.unsaved(), ["pad-footing.ohlfo"]);
    pick(&mut h, now, "pad-with-tie-beams");
    click(&mut h, "Don't save");
    assert!(h.state().panel.unsaved().is_empty());
    let text = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert!(text.contains("2.5 m"));

    // Another structure is not opened over them unasked.
    edit(&mut h, 1);
    typed(&mut h, "Down to", 0, "5");
    h.state_mut().open_chosen(dir.join("tutorial-pole.ohls"));
    h.run_steps(3);
    assert!(has(&h, "Not saved: clay-over-gravel.ohlgr. Save first?"));
    click(&mut h, "Cancel");
    assert!(has(&h, "tutorial-pylon"));
    // One put before it all the same keeps them for its place.
    go_to(&mut h, &dir.join("tutorial-pole.ohls"));
    assert_eq!(h.state().panel.unsaved(), ["clay-over-gravel.ohlgr"]);
    go_to(&mut h, &dir.join("tutorial-pylon.ohls"));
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
    go_to(&mut h, &dir.join("tutorial-pylon.ohls"));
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
    let ground = |h: &mut Harness<'static, FoundationsApp>| {
        let to = dir.join("copy.ohlgr");
        h.state_mut().panel.save_page_as(to.clone());
        h.run_steps(3);
        std::fs::read_to_string(to).unwrap()
    };
    let before = ground(&mut h);
    last(&h, "Add a layer").scroll_to_me();
    h.run_steps(3);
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
    assert!(has(&h, "Across the line") && h.state().is_open(Panel::Section));
    h.state_mut().show(Panel::Foundation);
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
    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    pick(&mut h, PICK, "pole-in-ground");
    assert!(has(&h, "No ground that reads is picked"));
    screen_shot(&mut h, "foundation-section-no-ground");
    pick(&mut h, PICK, "clay");
    screen_shot(&mut h, "foundation-section-pole");
    go_to(&mut h, &dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-tie-beams");
    pick(&mut h, PICK, "gravel");
    screen_shot(&mut h, "foundation-section-beams");
}

/// Layers, water and a surface that slope, in the cut and round the
/// foundation in 3D; each foot in its own layers, those said in the cut.
#[test]
fn a_hillside() {
    let dir = folder("hillside");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "hillside");
    look_at_the_feet(&mut h, 9.0);
    screen_shot(&mut h, "foundation-hillside-3d");
    click(&mut h, "Section");
    h.get_by_label("All feet in the cut").click();
    screen_shot(&mut h, "foundation-hillside");
    h.get_by_label("Along the line").click();
    h.run_steps(3);
    assert!(!has(&h, "drawn level"));
    // Calculated: the table of what lies under each foot is in the report.
    run(&mut h);
    until(&mut h, "calculated", |h| has(h, "The calculation in short"));
    // A foot's loads: the structure's and the ground's apart.
    assert!(!has(&h, "from the ground uphill"));
    let foot = foot_there(&h, "body-L0-1");
    click(&mut h, &foot);
    h.run_steps(3);
    assert!(has(&h, &format!("{foot}, from the structure: ")));
    assert!(has(&h, &format!("{foot}, from the ground uphill: ")));
    screen_shot(&mut h, "foundation-uphill");
}

/// The slope as a whole: off to begin with; ticked, F stands beside the
/// outcome and the Section draws the body, and what slides is said there.
#[test]
fn the_slope_as_a_whole() {
    const SLOPE: &str = "The slope as a whole";
    const BODY: &str = "The worst body of the slope";
    if !with_wind() {
        return;
    }
    let dir = folder("slope");
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    pick(&mut h, PICK, "block");
    pick(&mut h, PICK, "stream-bank");
    assert!(!is_ticked(&h, SLOPE));
    run(&mut h);
    let without = h.state().panel.outcome().unwrap().to_owned();
    assert!(!has(&h, "F = "));
    click(&mut h, "Section");
    assert!(is_disabled(&h, BODY));
    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    click(&mut h, SLOPE);
    assert!(is_ticked(&h, SLOPE) && has(&h, "Out of date"));
    assert!(has(&h, "No limit is put on F here") && has(&h, " instead of "));
    // The time limit follows the estimate, or is the user's.
    const OWN: &str = "Own time limit";
    assert!(!is_ticked(&h, OWN) && has(&h, "at most 5 min, by the estimate"));
    click(&mut h, OWN);
    assert!(is_ticked(&h, OWN) && !has(&h, "by the estimate"));
    click(&mut h, OWN);
    assert!(has(&h, "at most 5 min, by the estimate"));
    run(&mut h);
    assert_eq!(h.state().panel.outcome().unwrap(), without);
    assert!(has(&h, "The slope as a whole: F = "));
    screen_shot(&mut h, "foundation-slope");
    // With all that said the window is too low for the results: the page
    // scrolls to them, and they keep some rows.
    let wheel = |h: &mut Harness<'static, FoundationsApp>, by: f32| {
        h.event(egui::Event::PointerMoved(egui::pos2(300.0, 640.0)));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(12);
    };
    wheel(&mut h, -1e4);
    let head = h.get_by_label("Demand / resistance").rect();
    assert!(
        head.top() > 54.0 && head.bottom() < 900.0 - 100.0,
        "{head:?}"
    );
    wheel(&mut h, 1e4);
    let report = h.state().panel.report().unwrap();
    for said in [
        "The slope as a whole: F = ",
        "Its base goes through",
        "surface along its fall",
        "not finished",
    ] {
        assert_eq!(report.contains(said), said != "not finished", "{said}");
    }
    click(&mut h, "Section");
    click(&mut h, BODY);
    assert!(has(&h, "wide") && has(&h, "sliding towards"));
    // First the lowest of all, here of the bank in front of the block; with
    // the pole on it by choice.
    assert!(has(&h, "for the worst body beside foot pole"));
    screen_shot(&mut h, "foundation-slope-body");
    pick(&mut h, "The lowest F of all that count", "Foot pole on it");
    assert!(has(
        &h,
        "for the worst body with foot pole on it, under load case"
    ));
    // Back to the cut; and out of date there is no body of before.
    h.get_by_label("Across the line").click();
    h.run_steps(3);
    assert!(!has(&h, "sliding towards"));
    click(&mut h, BODY);
    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    click(&mut h, SLOPE);
    click(&mut h, "Section");
    assert!(is_disabled(&h, BODY) && !has(&h, "sliding towards"));
}

/// The surface along its fall typed in: the file gets the version that has it,
/// and the one before again without it.
#[test]
fn a_surface_along_its_fall() {
    let dir = folder("surface");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "stream-bank");
    edit(&mut h, 1);
    h.get_by_label("The surface along its fall").scroll_to_me();
    screen_shot(&mut h, "foundation-surface");
    typed(
        &mut h,
        "Points, uphill first",
        0,
        "-20 m, 5 m; 0 m; 9 m, -2 m",
    );
    assert!(has(&h, "how far downhill and how high"));
    typed(&mut h, "Points, uphill first", 0, "-20 m, 5 m; 9 m, -2 m");
    assert!(!has(&h, "how far downhill and how high"));
}

/// Boreholes: drawn as they lie between them, typed in one a column, a layer
/// named anew in all of them; depths made the first one.
#[test]
fn boreholes_one_a_column() {
    let dir = folder("boreholes");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "boreholes");
    look_at_the_feet(&mut h, 9.0);
    screen_shot(&mut h, "foundation-boreholes-3d");
    click(&mut h, "Section");
    h.get_by_label("All feet in the cut").click();
    h.run_steps(3);
    let ground = |h: &mut Harness<'static, FoundationsApp>| {
        click(h, "Save");
        let text = std::fs::read_to_string(dir.join("Foundations/boreholes.ohlgr")).unwrap();
        toml::from_str::<toml::Table>(&text).unwrap()
    };
    edit(&mut h, 1);
    h.get_by_label("Remove the borehole").scroll_to_me();
    screen_shot(&mut h, "foundation-boreholes");
    typed(&mut h, "Clay down to, borehole 3", 0, "2.6");
    let t = ground(&mut h);
    let third = t["borehole"][2]["layer"].as_array().unwrap();
    assert_eq!(third.len(), 3);
    assert_eq!(third[1]["name"].as_str(), Some("Clay"));
    assert_eq!(third[1]["to"].as_str(), Some("2.6 m"));
    // Typed over the gravel's end: said, and out again.
    typed(&mut h, "Clay down to, borehole 3", 0, "8.6");
    assert!(has(
        &h,
        "Borehole 3 B3: Gravel: to 8 m is not below its top, 8.6 m"
    ));
    typed(&mut h, "Clay down to, borehole 3", 0, "");
    assert_eq!(
        ground(&mut h)["borehole"][2]["layer"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // The first layer's name is the boreholes' too.
    typed(&mut h, "Name", 1, "Silt");
    let t = ground(&mut h);
    for b in t["borehole"].as_array().unwrap() {
        assert_eq!(b["layer"][0]["name"].as_str(), Some("Silt"));
    }
    typed(&mut h, "Name", 1, "Clay");
    assert!(has(&h, "another layer has this name"));
    typed(&mut h, "Name", 1, "Loam");
    h.get_by_label("Add a borehole").scroll_to_me();
    h.run_steps(3);
    click(&mut h, "Add a borehole");
    assert_eq!(ground(&mut h)["borehole"].as_array().unwrap().len(), 4);
    h.get_by_label("Remove the borehole").scroll_to_me();
    h.run_steps(3);
    click(&mut h, "Remove the borehole");
    assert_eq!(ground(&mut h)["borehole"].as_array().unwrap().len(), 3);
    click(&mut h, "Calculation");
    run(&mut h);
    until(&mut h, "calculated", |h| has(h, "The calculation in short"));
    click(&mut h, ohl_ui::notes::OPEN_ALL);
    assert!(has(&h, "taken straight between the boreholes"));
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
    assert!(has(&h, "Not saved: pad-footing.ohlfo. Save first?"));
    click(&mut h, "Save");
    let text = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert!(text.contains("depth = \"2.7 m\""));
}

/// What the line says T2 stands on, written to its values as OHL-Design
/// does.
fn line_says(place: &Place, ids: [&str; 2]) {
    line_says_it(place, ids, false);
}

fn line_says_it(place: &Place, [foundation, ground]: [&str; 2], confirmed: bool) {
    let mut v = values_of(20_000.0);
    v.foundation = Some(ohl_structure_loads::PlacedFoundation {
        foundation_type: Some(foundation.into()),
        ground: Some(ground.into()),
        confirmed,
        at: [2_600_030.0, 1_200_040.0, 480.0],
        crs: Some("EPSG:2056".into()),
        surface: Some(ohl_structure_loads::PlacedSurface {
            slope_deg: 7.0,
            falls_to_deg: 200.0,
            within: 5.0,
            off: 0.1,
            up: 0.0,
        }),
        right_deg: None,
        terrain: None,
    });
    write(&v, place.line_values.as_ref().unwrap());
}

/// Opened from the line: what it says the structure stands on is picked by
/// itself, found by the ids in the files. The line's word followed when it
/// changes, a pick of the user's kept and said; an id no file or two files
/// say picks nothing.
#[test]
fn what_the_line_says_is_picked() {
    let (place, dir) = at_t2("of-line");
    let foundations = dir.join("Foundations");
    // The ground's own place: 50 m from T2.
    let gravel = foundations.join("gravel.ohlgr");
    let text = std::fs::read_to_string(&gravel).unwrap();
    let id = "id = \"gravel\"\n";
    assert!(text.contains(id));
    let placed = "position = [2600000.0, 1200000.0, 470.0]\ncrs = \"EPSG:2056\"\n";
    std::fs::write(&gravel, text.replace(id, &format!("{id}{placed}"))).unwrap();
    line_says(&place, ["pad-2.8", "gravel"]);
    let mut h = open_at(place.clone());
    assert!(!has(&h, "Pick a foundation first") && !has(&h, "Pick a ground first"));
    assert!(has(&h, "As the line says, taken 50.0 m from the structure"));
    assert!(!is_ticked(&h, "Confirmed for this structure"));
    // (Its file says level ground.)
    assert!(has(&h, "falls by 7\u{b0} there, towards 200\u{b0}"));
    assert!(has(&h, "the ground's file says otherwise, and that counts"));
    screen_shot(&mut h, "foundation-of-line");
    // The line says another: followed.
    line_says(&place, ["block-1.6", "clay"]);
    until(&mut h, "followed", |h| has(h, "distance"));
    assert!(!has(&h, "Not the line's") && !has(&h, "taken 50.0 m"));
    // The user picks another here: kept, and said.
    pick(&mut h, "block", "pad-footing");
    assert!(has(&h, "Not the line's: there it is foundation block-1.6"));
    line_says(&place, ["pad-2.4-tied", "clay"]);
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
    line_says(&place, ["pad-9", "clay"]);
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

/// The choice in the file beside the structure.
fn choice(place: &Place) -> Option<Choice> {
    Choice::load(&foundation_choice_path(
        &place.file,
        place.placed.as_deref(),
    ))
    .unwrap()
}

/// Used for T2: written beside the structure with what the line said before,
/// a file from elsewhere copied to where the line finds it; taken by the
/// line, all agree. The line changed afterwards: its word is followed, the
/// choice of before is said and can be forgotten.
#[test]
fn used_for_the_structure_of_the_line() {
    let (place, dir) = at_t2("choice");
    line_says(&place, ["pad-2.8", "gravel"]);
    let mut h = open_at(place.clone());
    assert!(!has(&h, "Use for T2") && choice(&place).is_none());
    // Trying another one writes nothing.
    let elsewhere = dir.parent().unwrap().join(format!(
        "ohl-foundation-elsewhere-{}.ohlfo",
        std::process::id()
    ));
    let pad = std::fs::read_to_string(dir.join(PAD)).unwrap();
    let pad = pad.replace("id = \"pad-2.8\"", "id = \"pad-new\"");
    std::fs::write(&elsewhere, &pad).unwrap();
    h.state_mut().panel.pick_foundation(Some(elsewhere.clone()));
    h.run_steps(4);
    assert!(has(&h, "Not the line's: there it is foundation pad-2.8"));
    h.get_by_label("Confirmed for this structure").click();
    h.run_steps(4);
    assert!(has(&h, "Use for T2") && choice(&place).is_none());
    screen_shot(&mut h, "foundation-choice");
    click(&mut h, "Use for T2");
    std::fs::remove_file(&elsewhere).unwrap();
    let c = choice(&place).unwrap();
    assert_eq!(c.structure, "T2");
    assert_eq!(
        c.stands_on.words(),
        "foundation pad-new, ground gravel (confirmed)"
    );
    assert_eq!(
        c.instead_of.words(),
        "foundation pad-2.8, ground gravel (not confirmed)"
    );
    assert_eq!(c.at, Some([2_600_030.0, 1_200_040.0, 480.0]));
    let name = elsewhere.file_name().unwrap();
    let copied = dir.join("Foundations").join(name);
    assert_eq!(std::fs::read_to_string(&copied).unwrap(), pad);
    assert!(dir.join("Grounds/gravel.ohlgr").is_file());
    assert!(has(&h, "Handed to the line"));
    // As OHL-Design writes it once it has taken it.
    line_says_it(&place, ["pad-new", "gravel"], true);
    until(&mut h, "taken", |h| !has(h, "Handed to the line"));
    assert!(is_ticked(&h, "Confirmed for this structure"));
    assert!(!has(&h, "Use for T2") && !has(&h, "Chosen here before"));
    // Undone or changed there: the line's word counts.
    line_says_it(&place, ["block-1.6", "clay"], false);
    until(&mut h, "said", |h| {
        has(h, "Chosen here before, and not what the line says")
    });
    assert!(!has(&h, "Not the line's"));
    click(&mut h, "Forget it");
    assert!(choice(&place).is_none() && !has(&h, "Chosen here before"));
}

/// What cannot be used says why: not saved, no values of the line yet.
#[test]
fn what_cannot_be_used_is_said() {
    let (place, _dir) = at_t2("choice-not");
    line_says(&place, ["pad-2.8", "gravel"]);
    let mut h = open_at(place.clone());
    edit(&mut h, 0);
    typed(&mut h, "Id", 0, "pad-3");
    click(&mut h, "Calculation");
    h.run_steps(4);
    assert!(is_disabled(&h, "Use for T2") && has(&h, "Save the foundation first"));
    assert!(choice(&place).is_none());
}

/// A structure on its own keeps it in a file beside it, and stands on it the
/// next time.
#[test]
fn used_for_a_structure_on_its_own() {
    let dir = folder("choice-own");
    let file = dir.join("tutorial-pylon.ohls");
    let mut h = open(&file);
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    click(&mut h, "Use for this structure");
    let c = choice(&on_its_own(&file)).unwrap();
    assert_eq!(
        c.stands_on.words(),
        "foundation pad-2.8, ground gravel (not confirmed)"
    );
    assert!(!has(&h, "Use for this structure") && !has(&h, "Handed to the line"));
    let h = open(&file);
    assert!(has(&h, "As chosen for this structure"));
    assert!(!has(&h, "Pick a foundation first") && !has(&h, "Pick a ground first"));
}

/// A storage in memory.
#[derive(Default)]
struct Memory(std::collections::HashMap<String, String>);

impl eframe::Storage for Memory {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

/// The arrangement and what was picked are kept to the next run.
#[test]
fn the_window_is_kept_between_runs() {
    let dir = folder("kept");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    h.state_mut().show(Panel::Section);
    h.run_steps(3);
    let mut storage = Memory::default();
    eframe::App::save(h.state_mut(), &mut storage);
    let next = FoundationsApp::new(None, Some(&storage));
    assert!(next.is_open(Panel::Section) && next.is_open(Panel::Foundation));
    assert_eq!(next.recent, h.state().recent);
    assert_eq!(
        format!("{:?}", next.panel.settings),
        format!("{:?}", h.state().panel.settings)
    );
}

/// Every page of the manual the window opens has its heading.
#[test]
fn the_guides_have_their_headings() {
    use ohl_foundation_ui::{
        ADD_GUIDE, BARS_GUIDE, COPY_GUIDE, DEPTHS_GUIDE, EDIT_GUIDE, GIVING_GUIDE, GROUND_GUIDE,
        HANDLES_GUIDE, HOLES_GUIDE, MEASURED_GUIDE, PILES_GUIDE, SAVE_GUIDE, SECTION_GUIDE,
    };
    for (page, anchor) in [
        crate::app::GUIDE,
        crate::app::OPEN_GUIDE,
        crate::app::TUTORIAL,
        crate::line::GUIDE,
        ohl_foundation_ui::GUIDE,
        EDIT_GUIDE,
        GROUND_GUIDE,
        MEASURED_GUIDE,
        GIVING_GUIDE,
        SAVE_GUIDE,
        SECTION_GUIDE,
        HANDLES_GUIDE,
        ADD_GUIDE,
        COPY_GUIDE,
        PILES_GUIDE,
        BARS_GUIDE,
        HOLES_GUIDE,
        DEPTHS_GUIDE,
    ] {
        let file = examples().join("../docs").join(format!("{page}.md"));
        let text = std::fs::read_to_string(&file).unwrap();
        let has = (text.lines().filter_map(|l| l.strip_prefix('#')))
            .any(|l| ohl_ui::tool_window::anchor(l.trim_start_matches('#').trim()) == anchor);
        assert!(has, "{page}#{anchor}");
    }
}
