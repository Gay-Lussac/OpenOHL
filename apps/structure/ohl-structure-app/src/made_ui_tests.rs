// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Loads › Make the load cases… ([`crate::made_window`]) driven as a user
//! would, with the example plugin (`plugins/examples/
//! structure-load-cases-example`: invented rules) and invented line values
//! at structure T2: the proposal with its reason, the number of cases
//! before Create, the file beside the structure file, the line's own load
//! case they replace, a change of the line, a line without load cases, the
//! deletion. Without a plugin or without a line: what to do is said.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_link::made_cases::MadeCases;
use ohl_structure_loads::{
    EndPull, LinePoint, LineQuantity, LineValue, PlacedValues, SpanSide, WireAttachment, WireEnd,
    line_values_path, made_cases_path,
};

use crate::app::StructureApp;
use crate::made_window::TITLE;

const PLUGIN: &str = "structure-load-cases-example";

/// The example plugin, when built.
fn example() -> Option<PathBuf> {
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
fn folder(tag: &str, plugin: Option<&Path>) -> (PathBuf, PathBuf) {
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
fn write(path: &Path, pull: f64, cases: &[&str]) {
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
    v.at_needed_version().save(path).unwrap();
}

fn open(path: &Path, user: &Path, values: Option<PathBuf>) -> Harness<'static, StructureApp> {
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
fn touched(h: &mut Harness<'static, StructureApp>, at: &Path, ahead: u64) {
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
        has(h, "the line gives no load case")
    });
    assert!(has(&h, "To add them, in OHL-Design"));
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
