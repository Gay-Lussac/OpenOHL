// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Loads › Make the load cases… ([`crate::made_window`]) driven as a user
//! would, with the example plugin (`plugins/examples/
//! structure-load-cases-example`: invented rules) and invented line values
//! at structure T2: the proposal with its reason, the number of cases
//! before Create, the file beside the structure file, the line's own load
//! case they replace, a change of the line, a line without load cases, the
//! deletion. Without a plugin or without a line: what to do is said. The
//! same for many structures at once ([`ohl_structure_link::many_placed`]):
//! the same files and results.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_link::made_cases::{self, MadeCases};
use ohl_structure_link::many_placed::{ManyPlaced, ManyProgress, Place};
use ohl_structure_loads::{
    EndPull, LinePoint, LineQuantity, LineValue, PlacedValues, SpanSide, WireAttachment, WireEnd,
    line_values_path, made_cases_path,
};

use crate::app::StructureApp;
use crate::layout::Panel;
use crate::made_window::TITLE;

const PLUGIN: &str = "structure-load-cases-example";

/// The example plugin, when built.
pub(crate) fn example() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/examples")
        .join(PLUGIN);
    if ohl_plugins::Manifest::load(&dir)
        .unwrap()
        .entry_path()
        .is_file()
    {
        return Some(dir);
    }
    assert!(
        ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugin not built: {PLUGIN}"
    );
    eprintln!("skipping: {PLUGIN} not built");
    None
}

/// Example structure type-02 in a folder of its own, the user's plugins
/// beside it (with `plugin` installed).
pub(crate) fn folder(tag: &str, plugin: Option<&Path>) -> (PathBuf, PathBuf) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/synthetic-line/Structures/type-02.ohls");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-made-{tag}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let user = dir.join("plugins");
    std::fs::create_dir_all(&user).unwrap();
    if let Some(p) = plugin {
        ohl_plugins::install(p, &user, false).unwrap();
    }
    let to = dir.join("type-02.ohls");
    std::fs::copy(&from, &to).unwrap();
    (to, user)
}

/// Invented line values at T2's points A1 (set 1) and A11 (set 11): a wire
/// to T1 and one to T3 at each, each pulling `pull` N in every case of
/// `cases`.
pub(crate) fn write(path: &Path, pull: f64, cases: &[&str]) {
    values(pull, cases).at_needed_version().save(path).unwrap();
}

/// The values [`write`] writes.
pub(crate) fn values(pull: f64, cases: &[&str]) -> PlacedValues {
    let mut v = PlacedValues::pending("T2", "test line", "type-02", "");
    v.note = None;
    v.cases = cases.iter().map(|c| (*c).to_owned()).collect();
    v.sources = cases
        .iter()
        .map(|_| ohl_structure_loads::CaseSource::LoadCase)
        .collect();
    for (label, set, x, z) in [("A1", 1, -3.0, 20.0), ("A11", 11, 3.0, 20.0)] {
        v.values.points.push(LinePoint {
            label: label.into(),
            sets: vec![set],
            phases: vec![],
            ..LinePoint::default()
        });
        for case in cases {
            for (quantity, value) in [
                (LineQuantity::Transverse, 500.0),
                (LineQuantity::Longitudinal, 0.0),
                (LineQuantity::Vertical, 6000.0),
                (LineQuantity::PullBackTransverse, 0.0),
                (LineQuantity::PullBackLongitudinal, -pull),
                (LineQuantity::PullAheadTransverse, 0.0),
                (LineQuantity::PullAheadLongitudinal, pull),
            ] {
                v.values.values.push(LineValue {
                    case: (*case).into(),
                    point: Some(label.into()),
                    set: None,
                    quantity,
                    value,
                });
            }
        }
        for (side, to, way) in [(SpanSide::Back, "T1", -1.0), (SpanSide::Ahead, "T3", 1.0)] {
            v.wire_ends.push(WireEnd {
                section: format!("S{set}"),
                set,
                points: vec![label.into()],
                at: [x, 0.0, z],
                side,
                to: to.into(),
                direction: [0.0, way],
                wind_from_right: [-1.0, 0.0],
                span: 300.0,
                section_length: 1200.0,
                attachment: WireAttachment::Suspended,
                earth: false,
                system: Some("System 1".into()),
                circuit: String::new(),
                phase: "L1".into(),
                wire_type: "invented".into(),
                subconductors: 1,
                pulls: cases
                    .iter()
                    .map(|c| EndPull {
                        case: (*c).into(),
                        pull: [0.0, way * pull],
                    })
                    .collect(),
                no_pulls: None,
            });
        }
    }
    v
}

pub(crate) fn open(
    path: &Path,
    user: &Path,
    values: Option<PathBuf>,
) -> Harness<'static, StructureApp> {
    let mut builder = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .with_max_steps(8);
    if ohl_render::headless_device().is_ok() {
        builder = builder.wgpu();
    }
    let (path, user) = (path.to_path_buf(), user.to_path_buf());
    let mut h = builder.build_eframe(move |cc| {
        let mut app = StructureApp::new(cc.wgpu_render_state.clone());
        app.plugins = crate::plugins_ui::PluginsState::load(Some(user.clone()));
        app.loads.placed = values.as_ref().map(|_| "T2".into());
        app.line_values = values.clone();
        app.open(&path);
        app
    });
    h.run_steps(4);
    h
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
    // The window grows with what came: its buttons at rest.
    h.run_steps(8);
}

/// Opens a menu and clicks an entry; frames counted, since the window
/// opened turns a spinner while the plugin works.
fn menu(h: &mut Harness<'static, StructureApp>, name: &str, entry: &str) {
    h.get_by_label(name).click();
    h.run_steps(3);
    crate::tests::menu_entry(h, entry).click();
    h.run_steps(3);
}

fn has(h: &Harness<'static, StructureApp>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// The names of the cases that run.
fn running(h: &mut Harness<'static, StructureApp>) -> Vec<String> {
    let s = h.state_mut();
    s.loads.refresh(s.file.as_ref().unwrap());
    let mut out: Vec<String> = Vec::new();
    for r in &s.loads.table().rows {
        if !out.contains(&r.case) {
            out.push(r.case.clone());
        }
    }
    out
}

/// The line-values file seen as changed.
pub(crate) fn touched(h: &mut Harness<'static, StructureApp>, at: &Path, ahead: u64) {
    std::fs::File::options()
        .write(true)
        .open(at)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + Duration::from_secs(ahead))
        .unwrap();
    std::thread::sleep(Duration::from_millis(600));
    h.step();
}

#[test]
fn the_cases_are_proposed_created_followed_and_deleted() {
    let Some(plugin) = example() else { return };
    let (path, user) = folder("flow", Some(&plugin));
    let values = line_values_path(&path, "T2");
    write(&values, 20_000.0, &["calm", "storm"]);
    let mut h = open(&path, &user, Some(values.clone()));
    let own = running(&mut h);
    assert!(!own.iter().any(|c| c.starts_with("1.1")), "{own:?}");
    let before = h.state().file.as_ref().unwrap().text();

    menu(&mut h, "Loads", "Make the load cases…");
    // 1.1: two line cases, two winds; 1.2 and X: four wire ends each.
    until(&mut h, "the plugin's answer", |h| {
        has(h, "Create 12 load cases")
    });
    assert!(has(
        &h,
        "Proposed: Suspension — every wire passes on a suspension"
    ));
    assert!(has(&h, "Asked for by the code") && has(&h, "Beyond the code"));
    crate::tool_window_tests::window_shot(&mut h, TITLE, "made-cases");
    let kept = made_cases_path(&path, "T2");
    assert!(!kept.exists(), "nothing before Create");

    // The cases beyond the code switched off: counted again before Create.
    h.state_mut()
        .made_window
        .as_mut()
        .unwrap()
        .entries
        .as_mut()
        .unwrap()
        .groups_off = vec!["alone".into()];
    until(&mut h, "without the added cases", |h| {
        has(h, "Create 8 load cases")
    });
    h.get_by_label("Create 8 load cases").click();
    h.run_steps(3);
    assert!(h.state().made_window.is_none());
    let m = MadeCases::load(&kept).unwrap().unwrap();
    assert_eq!(
        (
            m.cases.len(),
            m.structure.as_str(),
            m.made_by.plugin.as_str()
        ),
        (8, "T2", PLUGIN)
    );
    assert_eq!(m.entries.kind, "suspension");
    assert_eq!(m.entries.groups_off, ["alone"]);
    let run = running(&mut h);
    // The line's case they take the place of is not run a second time; the
    // one whose forces they only take is.
    assert_eq!(m.replaces, ["calm"]);
    assert_eq!(run.len(), own.len() - 1 + 8, "{own:?} {run:?}");
    let has_case = |n: &str| run.iter().any(|c| c == n);
    assert!(!has_case("calm") && has_case("storm"), "{run:?}");
    // The structure file, shared by other places, is not touched.
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    assert!(h.state().loads.made_problem.is_none());

    // The line changes: made again with the same entries, said.
    write(&values, 25_000.0, &["calm", "storm", "ice"]);
    touched(&mut h, &values, 5);
    until(&mut h, "made again", |h| {
        h.state()
            .loads
            .made
            .as_ref()
            .is_some_and(|m| m.cases.len() == 10)
    });
    let (text, error) = h.state().message.clone().unwrap();
    assert!(
        text.contains("made again (2 new, 0 gone)") && !error,
        "{text}"
    );
    let again = MadeCases::load(&kept).unwrap().unwrap();
    assert_eq!(again.entries, m.entries);

    // Written by OHL-Design's table: taken over, not written over with
    // what was here; taken away there (an undo): gone here too.
    let mut theirs = again.clone();
    theirs.entries.groups_off.clear();
    theirs.cases.truncate(9);
    theirs.save(&kept).unwrap();
    until(&mut h, "the file of the table", |h| {
        h.state()
            .message
            .as_ref()
            .is_some_and(|(t, _)| t.contains("(from OHL-Design)"))
    });
    std::fs::remove_file(&kept).unwrap();
    until(&mut h, "taken away", |h| h.state().loads.made.is_none());
    assert!(!kept.exists());
    again.save(&kept).unwrap();
    until(&mut h, "there again", |h| {
        h.state().loads.made.as_ref() == Some(&again)
    });

    // Another parameter file beside the structure (OHL-Design hands it
    // over): the plugin is asked again with it.
    let handed = path.parent().unwrap().join("Plugins");
    std::fs::create_dir_all(&handed).unwrap();
    let handed = handed.join(format!("{}.toml", again.made_by.plugin));
    std::fs::write(&handed, "# an invented value\n").unwrap();
    until(&mut h, "made again with the parameter file", |h| {
        h.state()
            .loads
            .made
            .as_ref()
            .is_some_and(|m| m.sent != again.sent)
    });
    let (text, error) = h.state().message.clone().unwrap();
    assert!(text.contains("the same cases") && !error, "{text}");

    // The line loses its load cases: the made ones stay, said not to be
    // the line's of now; the window says what to add.
    write(&values, 25_000.0, &[]);
    touched(&mut h, &values, 10);
    until(&mut h, "not the line's of now", |h| {
        h.state().loads.made_problem.is_some()
    });
    menu(&mut h, "Loads", "Make the load cases…");
    until(&mut h, "what is missing", |h| {
        // (What the line lacks stands above before the plugin has answered.)
        has(h, "the line gives no load case") && has(h, "To add them, in OHL-Design")
    });
    assert!(has(&h, "NOT ON THE SAFE SIDE"));

    // Deleted: asked once more, then the file is gone too.
    h.get_by_label("Delete the made cases").click();
    h.run_steps(2);
    assert!(kept.exists());
    h.get_by_label("Delete them: sure?").click();
    h.run_steps(2);
    assert!(!kept.exists());
    assert!(h.state().loads.made.is_none() && h.state().made_window.is_none());
}

/// Cases made before are there when the structure is opened again.
/// A building stage: made with the strings of the wires not strung yet and
/// without them until the user says which, the cost of both ways said.
#[test]
fn a_stage_asks_whether_the_strings_hang() {
    use ohl_structure_link::made_cases::{MadeStage, StringsHung};
    let Some(plugin) = example() else { return };
    let (path, user) = folder("strings", Some(&plugin));
    let values = line_values_path(&path, "T2");
    write(&values, 20_000.0, &["calm", "storm"]);
    let mut h = open(&path, &user, Some(values.clone()));
    menu(&mut h, "Loads", "Make the load cases…");
    until(&mut h, "the plugin's answer", |h| {
        has(h, "Create 12 load cases")
    });
    let entries = |h: &mut Harness<'static, StructureApp>, strings| {
        let w = h.state_mut().made_window.as_mut().unwrap();
        w.entries.as_mut().unwrap().stages = vec![MadeStage {
            name: "circuit 1".into(),
            sets: vec![1],
            strings,
        }];
    };
    // Two line cases, two winds, both ways.
    entries(&mut h, StringsHung::NotKnown);
    until(&mut h, "both ways", |h| has(h, "Create 20 load cases"));
    h.get_by_label_contains("3. Building stages").click();
    h.run_steps(8);
    assert!(has(&h, "Both ways: 4 load cases more"));
    crate::tool_window_tests::window_shot(&mut h, TITLE, "made-cases-stage");
    h.get_by_label("not hung").click();
    until(&mut h, "one way", |h| has(h, "Create 16 load cases"));
    assert!(!has(&h, "Both ways:"));
    h.get_by_label("Create 16 load cases").click();
    h.run_steps(3);
    let m = MadeCases::load(&made_cases_path(&path, "T2"))
        .unwrap()
        .unwrap();
    assert_eq!(m.entries.stages[0].strings, StringsHung::NotHung);
    let of_stage = m.cases.iter().filter(|c| c.stage.is_some());
    assert!(
        of_stage.clone().count() == 4
            && of_stage
                .clone()
                .all(|c| c.recipe.name.ends_with(", strings not hung"))
    );
}

#[test]
fn made_cases_are_read_with_the_placed_structure() {
    let Some(plugin) = example() else { return };
    let (path, user) = folder("again", Some(&plugin));
    let values = line_values_path(&path, "T2");
    write(&values, 20_000.0, &["calm"]);
    let mut h = open(&path, &user, Some(values.clone()));
    menu(&mut h, "Loads", "Make the load cases…");
    until(&mut h, "the answer", |h| has(h, "Create 10 load cases"));
    until(&mut h, "the time of a run", |h| has(h, "a run takes about"));
    h.get_by_label("Create 10 load cases").click();
    h.run_steps(3);
    drop(h);
    let mut h = open(&path, &user, Some(values));
    assert_eq!(h.state().loads.made.as_ref().unwrap().cases.len(), 10);
    h.run_steps(4);
    assert!(h.state().loads.made_problem.is_none());
    // Opened on its own: none of them, and the entry says why.
    drop(h);
    let h = open(&path, &user, None);
    assert!(h.state().loads.made.is_none());
}

/// The plugin of the made cases replaced by another build of it, and taken
/// away (2026-12-24): the line is the same, but whether these are the cases
/// it makes now is no longer so, or not known. Said, never made again by
/// themselves; the first build there again, they are current.
#[test]
fn cases_of_another_build_of_the_plugin_are_said() {
    let Some(plugin) = example() else { return };
    let (path, user) = folder("build", Some(&plugin));
    let values = line_values_path(&path, "T2");
    let mut h = created(&path, &user, &values);
    h.run_steps(4);
    assert!(h.state().loads.made_problem.is_none());
    let kept = h.state().loads.made.clone();
    let dir = h.state().plugins.codes()[0].1.clone();
    let more = dir.join("another-build.txt");
    let again = |h: &mut Harness<'static, StructureApp>| {
        // (The code written again, as an installation does.)
        let entry = ohl_plugins::Manifest::load(&dir).unwrap().entry_path();
        let bytes = std::fs::read(&entry).unwrap();
        std::fs::write(&entry, bytes).unwrap();
        h.state_mut().plugins.refresh();
    };
    let problem = |h: &Harness<'static, StructureApp>| h.state().loads.made_problem.clone();
    std::fs::write(&more, "invented").unwrap();
    again(&mut h);
    until(&mut h, "another build", |h| {
        problem(h).is_some_and(|p| p.contains("another build of it"))
    });
    assert_eq!(h.state().loads.made, kept, "not made again");
    let run = finished(&mut h);
    let said = |n: &String| n.starts_with("NOT ON THE SAFE SIDE") && n.contains("another build");
    assert!(run.notes.iter().any(said), "{:?}", run.notes);
    std::fs::remove_file(&more).unwrap();
    again(&mut h);
    until(&mut h, "the first build", |h| problem(h).is_none());
    // Turned off: nobody can tell.
    h.state_mut().plugins.set_enabled(PLUGIN, false);
    until(&mut h, "no plugin", |h| {
        problem(h).is_some_and(|p| p.contains("cannot be known"))
    });
}

/// The wires at T2 end there now.
fn dead_ended(path: &Path) {
    let mut v = values(20_000.0, &["calm"]);
    for e in &mut v.wire_ends {
        e.attachment = WireAttachment::DeadEnded;
    }
    v.at_needed_version().save(path).unwrap();
}

/// The cases of T2 made for a suspension structure, the application open.
fn created(path: &Path, user: &Path, values: &Path) -> Harness<'static, StructureApp> {
    write(values, 20_000.0, &["calm"]);
    let mut h = open(path, user, Some(values.to_path_buf()));
    menu(&mut h, "Loads", "Make the load cases…");
    until(&mut h, "the answer", |h| has(h, "Create 10 load cases"));
    h.get_by_label("Create 10 load cases").click();
    h.run_steps(3);
    assert!(
        h.state()
            .loads
            .made
            .as_ref()
            .unwrap()
            .kind_words()
            .is_none()
    );
    h
}

/// The mark in the window, the load panels and the run; gone with Create.
fn marked_until_created(h: &mut Harness<'static, StructureApp>, why: &str) {
    let words = h.state().loads.made.as_ref().unwrap().kind_words().unwrap();
    assert!(words.starts_with("NOT ON THE SAFE SIDE: ") && words.contains(why));
    // (Cases of the line of now, made with the entries of then: they run.)
    assert!(h.state().loads.made_problem.is_none());
    for panel in [Panel::LoadRecipes, Panel::LoadTable] {
        h.state_mut().focus(panel);
        h.run_steps(3);
        assert!(has(h, &words), "{panel:?}");
    }
    let run = finished(h);
    assert!(run.notes.contains(&words), "{:?}", run.notes);
    let standing = ohl_structure_link::state::run_state(&run).standing();
    assert_ne!(standing, ohl_structure_link::state::Standing::Passes);
    menu(h, "Loads", "Make the load cases…");
    until(h, "the answer", |h| has(h, "Make them again ("));
    assert!(
        h.query_all_by_label(&words).count() >= 2,
        "window and panel"
    );
}

/// The structure's run, waited for.
fn finished(h: &mut Harness<'static, StructureApp>) -> ohl_structure_link::StructureRun {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().run_results(&ctx), "{:?}", h.state().message);
    until(h, "the run", |h| !h.state().results.running());
    h.state().results.run().unwrap().clone()
}

/// The wires of a structure change from passing to ending while it is open:
/// its cases are made again with the user's type and say, wherever they are
/// used, that it was confirmed for other wires.
#[test]
fn a_type_confirmed_for_other_wires_is_said_while_open() {
    let Some(plugin) = example() else { return };
    let (path, user) = folder("lapsed", Some(&plugin));
    let values = line_values_path(&path, "T2");
    let mut h = created(&path, &user, &values);
    dead_ended(&values);
    touched(&mut h, &values, 5);
    until(&mut h, "made again", |h| {
        h.state().loads.made.as_ref().unwrap().lapsed.is_some()
    });
    let why = "confirmed when the plugin proposed Suspension, it proposes Strain now";
    let (text, _) = h.state().message.clone().unwrap();
    assert!(text.contains("made again") && text.contains(why), "{text}");
    let kept = MadeCases::load(&made_cases_path(&path, "T2"))
        .unwrap()
        .unwrap();
    assert_eq!(Some(&kept), h.state().loads.made.as_ref());
    assert_eq!(kept.entries.kind, "suspension", "the user's");
    marked_until_created(&mut h, why);
    // Created again: the user's word for the wires of now.
    h.get_by_label_contains("Make them again (").click();
    h.run_steps(3);
    let m = h.state().loads.made.clone().unwrap();
    assert_eq!(m.confirmed.as_ref().unwrap().proposed, "strain");
    assert!(m.kind_words().is_none());
    // The wires pass again: another change, said again.
    write(&values, 20_000.0, &["calm"]);
    touched(&mut h, &values, 10);
    until(&mut h, "said again", |h| {
        h.state().loads.made.as_ref().unwrap().lapsed.is_some()
    });
}

/// The same when it was changed while the structure was closed; a file from
/// before confirmations were kept is asked for at the opening, and one whose
/// plugin is not here says that nobody knows.
#[test]
fn a_type_confirmed_for_other_wires_is_said_when_opened() {
    let Some(plugin) = example() else { return };
    let (path, user) = folder("lapsed-closed", Some(&plugin));
    let values = line_values_path(&path, "T2");
    drop(created(&path, &user, &values));
    let kept = made_cases_path(&path, "T2");
    let good = MadeCases::load(&kept).unwrap().unwrap();
    dead_ended(&values);
    let mut h = open(&path, &user, Some(values.clone()));
    until(&mut h, "asked", |h| {
        h.state().loads.made.as_ref().unwrap().lapsed.is_some()
    });
    marked_until_created(&mut h, "it proposes Strain now");
    drop(h);

    // Version 1, of the line as it is.
    write(&values, 20_000.0, &["calm"]);
    let mut old = good.clone();
    (old.version, old.confirmed) = (1, None);
    old.save(&kept).unwrap();
    let mut h = open(&path, &user, Some(values.clone()));
    until(&mut h, "confirmed as it is", |h| {
        h.state().loads.made.as_ref() == Some(&good)
    });
    drop(h);
    old.entries.kind = "strain".into();
    old.save(&kept).unwrap();
    let mut h = open(&path, &user, Some(values.clone()));
    until(&mut h, "another one is proposed", |h| {
        h.state().loads.made.as_ref().unwrap().lapsed.is_some()
    });
    marked_until_created(&mut h, "made as Strain, the plugin proposes Suspension now");
    drop(h);

    // Nobody to ask.
    old.save(&kept).unwrap();
    let none = path.parent().unwrap().join("no-plugins");
    std::fs::create_dir_all(&none).unwrap();
    let mut h = open(&path, &none, Some(values));
    h.run_steps(8);
    let m = h.state().loads.made.as_ref().unwrap();
    assert!(m.kind_unknown() && m.kind_words().unwrap().contains("does not say"));
    let run = finished(&mut h);
    assert!(run.notes.contains(&old.kind_words().unwrap()));
}

/// No plugin that makes load cases: said, with where to add one; Escape
/// closes the window.
#[test]
fn without_a_plugin_the_window_says_what_to_do_and_closes() {
    let (path, user) = folder("none", None);
    let values = line_values_path(&path, "T2");
    write(&values, 20_000.0, &["calm"]);
    let mut h = open(&path, &user, Some(values));
    menu(&mut h, "Loads", "Make the load cases…");
    until(&mut h, "no plugin", |h| {
        has(h, "No plugin in use makes load cases")
    });
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().made_window.is_none());
}

/// [`many_placed`] makes and solves the cases of four places at once: the
/// files and the results are those of this application, each structure
/// opened, its cases created and run on its own, bit for bit; whatever the
/// order and however many at a time. The places differ in the pulls, a
/// point the line unlinks, a value typed over the load table, an extension.
#[test]
fn many_structures_at_once_give_what_the_application_gives_for_one() {
    let Some(plugin) = example() else { return };
    let cases = ["calm", "storm"];
    let mut places = Vec::new();
    let mut alone: Vec<(String, ohl_structure_link::StructureRun)> = Vec::new();
    let mut shared = None;
    for (n, tag) in ["same-a", "same-b", "same-c", "same-d"].iter().enumerate() {
        let (path, user) = folder(tag, Some(&plugin));
        let mut v = values(20_000.0 + 3_000.0 * n as f64, &cases);
        match n {
            1 => v.links.push(ohl_structure_loads::PlacedLink {
                label: "A1".into(),
                joint: None,
                offset: [0.0; 3],
                unlinked: true,
            }),
            3 => {
                let text = std::fs::read_to_string(&path).unwrap() + LEGS_LONGER;
                std::fs::write(&path, text).unwrap();
                v.extension = Some("+2".into());
            }
            _ => {}
        }
        let at = line_values_path(&path, "T2");
        v.clone().at_needed_version().save(&at).unwrap();
        let mut h = open(&path, &user, Some(at));
        menu(&mut h, "Loads", "Make the load cases…");
        until(&mut h, "the plugin's answer", |h| {
            has(h, "Create 12 load cases")
        });
        h.get_by_label("Create 12 load cases").click();
        h.run_steps(3);
        if n == 2 {
            let s = h.state_mut();
            s.loads.refresh(s.file.as_ref().unwrap());
            let row = s.loads.table().rows[0].clone();
            s.loads.type_value(&row, [1234.5, -67.25, 8901.125]);
            s.loads.saved(&path).unwrap();
        }
        let ctx = h.ctx.clone();
        assert!(h.state_mut().run_results(&ctx), "{:?}", h.state().message);
        until(&mut h, "the results", |h| !h.state().results.running());
        let run = h.state().results.run().unwrap().clone();
        assert!(run.cases.len() > 12 && run.cases.iter().all(|c| c.usage().is_some()));
        assert_eq!(run.extension.is_some(), n == 3);
        let kept = std::fs::read_to_string(made_cases_path(&path, "T2")).unwrap();
        alone.push((kept, timeless(run)));
        shared.get_or_insert_with(|| {
            let s = h.state();
            (s.loads.sections.clone(), s.plugins.codes())
        });
        places.push(Place::new(&path, v).unwrap());
    }
    // (They differ: the comparison says something.)
    assert!((1..4).all(|k| alone[k].1 != alone[0].1 && alone[k].0 != alone[0].0));

    let (sections, plugins) = shared.unwrap();
    let host = ohl_structure_link::plugin_check::host().unwrap();
    let (offers, problems) = made_cases::offers(host, &plugins);
    assert!(problems.is_empty(), "{problems:?}");
    let many = ManyPlaced::new(places, &sections, host, &offers[0]);
    // OHL-Design's table: read at once, each kind confirmed.
    let made: Vec<MadeCases> =
        ohl_structure_link::line_cases::read_rows(&many, &Default::default())
            .into_iter()
            .map(|mut r| {
                r.confirm(true);
                r.made.unwrap()
            })
            .collect();
    for (m, a) in made.iter().zip(&alone) {
        assert_eq!(m.to_toml().unwrap(), a.0);
    }
    for (order, side) in [([0, 1, 2, 3], 1), ([3, 1, 0, 2], 4), ([2, 3, 1, 0], 2)] {
        let rows: Vec<(usize, &MadeCases)> = order.iter().map(|k| (*k, &made[*k])).collect();
        let p = ManyProgress::new(vec![1.0; 4]);
        let out = many.run(&rows, side, &p, |k, run| (k, timeless(run)));
        for (k, o) in order.iter().zip(&out) {
            let (of, run) = o.done().unwrap_or_else(|| panic!("{k}: not done"));
            assert_eq!(of, k);
            assert!(run == &alone[*k].1, "place {k}, {side} at a time");
            assert_eq!(format!("{run:?}"), format!("{:?}", alone[*k].1));
        }
        let now = p.now();
        assert_eq!((now.done, now.of, now.share), (4, 4, 1.0));
    }
}

/// `run` without the time each case took.
fn timeless(mut run: ohl_structure_link::StructureRun) -> ohl_structure_link::StructureRun {
    for c in &mut run.cases {
        if let Some(Ok(r)) = &mut c.fe {
            r.took = Duration::ZERO;
        }
    }
    run
}

/// An extension of type-02, INVENTED: 2 m longer legs, a brace each way in
/// every face.
const LEGS_LONGER: &str = r#"
[[extension]]
name = "+2"
dz = "2 m"
node = [
  { id = "E0A", point = ["-2.8 m", "-2.8 m", "-2 m"], support = "pinned" },
  { id = "E0B", point = ["2.8 m", "-2.8 m", "-2 m"], support = "pinned" },
  { id = "E0C", point = ["2.8 m", "2.8 m", "-2 m"], support = "pinned" },
  { id = "E0D", point = ["-2.8 m", "2.8 m", "-2 m"], support = "pinned" },
]
member = [
  { id = "x1", nodes = ["E0A", "L0A"], section = "leg" },
  { id = "x2", nodes = ["E0B", "L0B"], section = "leg" },
  { id = "x3", nodes = ["E0C", "L0C"], section = "leg" },
  { id = "x4", nodes = ["E0D", "L0D"], section = "leg" },
  { id = "x5", nodes = ["E0A", "L0B"], section = "leg" },
  { id = "x6", nodes = ["E0B", "L0A"], section = "leg" },
  { id = "x7", nodes = ["E0B", "L0C"], section = "leg" },
  { id = "x8", nodes = ["E0C", "L0B"], section = "leg" },
  { id = "x9", nodes = ["E0C", "L0D"], section = "leg" },
  { id = "x10", nodes = ["E0D", "L0C"], section = "leg" },
  { id = "x11", nodes = ["E0D", "L0A"], section = "leg" },
  { id = "x12", nodes = ["E0A", "L0D"], section = "leg" },
]
"#;
