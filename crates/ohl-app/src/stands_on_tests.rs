// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the structures stand on ([`crate::stands_on`]): given in the
//! structure's window and in the Structures table, confirmed there and only
//! there, said when no file or two files say the id; nothing of the line
//! solved again, its results as they were; what OHL-Structure is handed,
//! and what it saves kept in the project. The foundations, the grounds and
//! the line are INVENTED.

use std::path::Path;
use std::time::Duration;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_foundation_model::choice::{Choice, StandsOn};
use ohl_line::{GroundConfirmed, StructureFoundation};

use crate::app::App;
use crate::editors::StructureForm;
use crate::model::{FOUNDATION_PARTS, FOUNDATIONS, GROUNDS, Model};
use crate::stands_on::{CONFIRMED_WITHIN, Confirmed, confirmed, placed, table_words};
use crate::tables::{TableKind, TablePage};

fn example(file: &str) -> String {
    let at = crate::tests::root().join("examples/foundations").join(file);
    std::fs::read_to_string(at).unwrap()
}

/// A file of the project's, as OHL-Structure leaves it: into the working
/// copy, then kept.
fn put(m: &mut Model, kind: &str, name: &str, text: String) {
    let work = m.library_dir.clone().unwrap();
    let dir = work.join(crate::model::library_folder(kind));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), text).unwrap();
    m.store_libraries().unwrap();
}

/// The example as a project with a pad and the ground `gravel`, taken 30 m
/// east of T3.
fn project(name: &str) -> Model {
    let mut m = crate::tests::synthetic_project(name);
    put(
        &mut m,
        FOUNDATIONS,
        "pad.ohlfo",
        example("pad-footing.ohlfo"),
    );
    let at = m.line.structure("T3").unwrap().position;
    let gravel = example("gravel.ohlgr").replace(
        "id = \"gravel\"\n",
        &format!(
            "id = \"gravel\"\nposition = [{:?}, {:?}, {:?}]\n",
            at[0] + 30.0,
            at[1],
            at[2]
        ),
    );
    put(&mut m, GROUNDS, "gravel.ohlgr", gravel);
    m
}

/// A terrain falling 1 in 10 to the east: seen in each structure's own
/// directions, and none where it does not go all round it.
#[test]
fn how_the_terrain_falls_at_a_structure() {
    let m = project("falls");
    let mut s = m.line.structure("T3").unwrap().clone();
    let [x, y, z] = s.position;
    let corner = |a: f64, b: f64| [x + a, y + b, z - 0.1 * a];
    let corners = [(-50.0, -50.0), (50.0, -50.0), (50.0, 50.0), (-50.0, 50.0)];
    let terrain =
        ohl_terrain::Terrain::from_xyz(&corners.map(|(a, b)| corner(a, b)), None).unwrap();
    let degrees = 0.1_f64.atan().to_degrees();
    // (Its right turned to the east, to the north, to the south.)
    for (turned, falls) in [(0.0, 90.0), (90.0, 180.0), (-90.0, 0.0)] {
        s.orientation_deg = turned;
        let p = crate::stands_on::surface(&terrain, &s).unwrap();
        assert!((p.slope_deg - degrees).abs() < 1e-3, "{p:?}");
        let off = (p.falls_to_deg - falls + 180.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 1e-2 && p.off < 1e-3, "{turned}: {p:?}");
    }
    s.position[0] += 47.0;
    assert_eq!(crate::stands_on::surface(&terrain, &s), None);
}

/// Structure `id` standing on `f`, through its window's form.
fn stand(m: &mut Model, id: &str, f: StructureFoundation) {
    let mut form = StructureForm::of(m, id).unwrap();
    form.foundation = f;
    let (what, command) = form.command(m.stored_line()).unwrap();
    m.apply(&what, command).unwrap();
}

fn on(foundation: &str, ground: &str) -> StructureFoundation {
    StructureFoundation {
        foundation_type: Some(foundation.into()),
        ground: Some(ground.into()),
        confirmed: None,
    }
}

fn of(m: &Model, id: &str) -> StructureFoundation {
    let s = m.line.structure(id).unwrap();
    s.foundation.as_deref().cloned().unwrap_or_default()
}

/// One change of the project, in words.
type Step = (&'static str, fn(&mut Model));

fn words(m: &Model, id: &str) -> String {
    table_words(&m.line, m).remove(id).unwrap_or_default()
}

/// Set, changed and taken away, and the files themselves changed: the same
/// revision of the line (no result out of date), the same solved cases, the
/// same reference state.
#[test]
fn no_result_of_the_line_gets_out_of_date() {
    let mut m = crate::tests::synthetic_project("stands-on-revision");
    let revision = m.revision();
    let reference = ohl_line::reference::line_fingerprint(&m.line);
    // The first case, solved again at once after an edit (the others when
    // they are wanted).
    let shapes = |m: &Model| m.cases[0].live.shapes(&m.line);
    assert!(m.cases[0].answered());
    let before = shapes(&m);
    assert!(!before.is_empty());
    let steps: [Step; 5] = [
        ("a foundation's file", |m| {
            put(m, FOUNDATIONS, "pad.ohlfo", example("pad-footing.ohlfo"));
        }),
        ("a ground's file", |m| {
            put(m, GROUNDS, "gravel.ohlgr", example("gravel.ohlgr"));
        }),
        ("set", |m| stand(m, "T3", on("pad-2.8", "gravel"))),
        ("changed", |m| stand(m, "T3", on("pad-3", "clay"))),
        ("taken away", |m| stand(m, "T3", Default::default())),
    ];
    for (what, step) in steps {
        step(&mut m);
        assert_eq!(m.revision(), revision, "{what}");
        assert_eq!(
            ohl_line::reference::line_fingerprint(&m.line),
            reference,
            "{what}"
        );
        assert!(m.cases[0].answered(), "{what}");
        assert_eq!(shapes(&m), before, "{what}");
    }
    assert!(!m.line.structure("T3").unwrap().has_foundation());
}

/// Confirmed for this ground where the structure stands: within 1 m level,
/// its height left out; another ground, or none, is not confirmed.
#[test]
fn confirmed_here_and_only_here() {
    let at = [2_600_000.0, 1_200_000.0, 500.0];
    let mut f = on("pad-2.8", "gravel");
    assert_eq!(confirmed(&f, at), Confirmed::No);
    f.confirmed = Some(GroundConfirmed {
        ground: "gravel".into(),
        at,
    });
    assert_eq!(confirmed(&f, at), Confirmed::Here);
    let moved = |dx: f64, dz: f64| [at[0] + dx, at[1], at[2] + dz];
    assert_eq!(confirmed(&f, moved(CONFIRMED_WITHIN, 0.0)), Confirmed::Here);
    assert_eq!(confirmed(&f, moved(0.0, 25.0)), Confirmed::Here);
    assert_eq!(confirmed(&f, moved(1.5, 0.0)), Confirmed::Elsewhere(1.5));
    f.ground = Some("clay".into());
    assert_eq!(confirmed(&f, at), Confirmed::No);
    f.ground = None;
    assert_eq!(confirmed(&f, at), Confirmed::NoGround);
}

/// The Structures table: ids typed, a confirmation gone with another
/// ground and kept with the same; what is to be known of them in words.
#[test]
fn typed_in_the_structures_table() {
    let mut m = project("stands-on-table");
    let kind = TableKind::Structures;
    let (foundation, ground) = (kind.column("foundation"), kind.column("ground"));
    let said = kind.column("stands on");
    let cell = |m: &Model, column: usize| {
        let rows = kind.rows(m, 0);
        let row = rows.iter().find(|r| r.key == "T3").unwrap();
        row.cells[column].clone()
    };
    let typed = |m: &mut Model, column: usize, text: &str| {
        let mut page = TablePage::default();
        page.set("T3", column, text, &cell(m, column));
        let changes = page.prepare(kind, m, 0, false).unwrap().unwrap();
        for (what, c) in changes.commands {
            m.apply(&what, c).unwrap();
        }
    };
    assert_eq!(cell(&m, said), "");
    typed(&mut m, foundation, "pad-2.8");
    typed(&mut m, ground, "gravel");
    assert_eq!(of(&m, "T3"), on("pad-2.8", "gravel"));
    assert_eq!(cell(&m, said), "ground taken 30.0 m away; not confirmed");
    let at = m.line.structure("T3").unwrap().position;
    let mut f = of(&m, "T3");
    f.confirmed = Some(GroundConfirmed {
        ground: "gravel".into(),
        at,
    });
    stand(&mut m, "T3", f);
    assert_eq!(cell(&m, said), "ground taken 30.0 m away; confirmed");
    // Another foundation: the ground is as confirmed as before.
    typed(&mut m, foundation, "pad-9");
    assert!(of(&m, "T3").confirmed.is_some());
    assert_eq!(
        cell(&m, said),
        "no file of the project says it is foundation pad-9: none taken; \
         ground taken 30.0 m away; confirmed"
    );
    typed(&mut m, ground, "clay");
    assert_eq!(of(&m, "T3"), on("pad-9", "clay"));
    typed(&mut m, foundation, "");
    typed(&mut m, ground, "");
    assert!(!m.line.structure("T3").unwrap().has_foundation());
}

/// An id that two files say is taken from neither, and the link stays.
#[test]
fn an_id_in_two_files_is_taken_from_none() {
    let mut m = project("stands-on-two");
    stand(&mut m, "T3", on("pad-2.8", "gravel"));
    put(
        &mut m,
        "foundations",
        "pad-copy.ohlfo",
        example("pad-footing.ohlfo"),
    );
    let said = words(&m, "T3");
    assert!(
        said.starts_with("2 files say they are foundation pad-2.8 (pad-copy.ohlfo, pad.ohlfo)"),
        "{said}"
    );
    assert_eq!(of(&m, "T3"), on("pad-2.8", "gravel"));
}

fn window(m: Model) -> Harness<'static, App> {
    let mut b = Harness::builder()
        // (The structure's window opens in the middle: room below it.)
        .with_size(egui::vec2(1500.0, 1400.0))
        .with_max_steps(8);
    if ohl_render::headless_device().is_ok() {
        b = b.wgpu();
    }
    let mut h = b.build_eframe(move |cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.run_steps(4);
    h
}

fn has(h: &Harness<'static, App>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// The window titled `title` alone as `name`.png in `OHL_RENDER_PNG` (when
/// set and a GPU renders; made with USER=tester).
fn picture(h: &mut Harness<'static, App>, name: &str, title: &str) {
    use crate::tests::tool_shots::{crop, window_rect};
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    let Ok(image) = h.render() else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let rect = window_rect(h, title).unwrap();
    let image = crop(&image, rect, image.width() as f32 / 1500.0);
    let path = std::path::PathBuf::from(dir).join(format!("{name}.png"));
    crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
}

/// The structure's window: its part open, the ground confirmed by a click,
/// said to be confirmed elsewhere once the structure is moved.
#[test]
fn confirmed_in_the_structures_window() {
    let mut m = project("stands-on-window");
    stand(&mut m, "T3", on("pad-2.8", "gravel"));
    let mut h = window(m);
    let form = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        let f = StructureForm::of(&r.model, "T3").unwrap();
        r.editor = Some(crate::editors::Form::Structure(f));
        h.run_steps(20);
        // (It stays open from one structure's window to the next.)
        if !has(h, "ground taken") {
            let title = "Foundation and ground: pad-2.8 on gravel";
            h.get_by_label(title).click();
            h.run_steps(20);
        }
    };
    form(&mut h);
    assert!(has(&h, "ground taken 30.0 m away"));
    h.get_by_label("confirmed for this structure").click();
    h.run_steps(4);
    picture(&mut h, "structure-foundation-form", "Structure T3");
    let edited = |h: &mut Harness<'static, App>| match &h.state_mut().ready().unwrap().editor {
        Some(crate::editors::Form::Structure(f)) => f.clone(),
        _ => panic!("no structure window"),
    };
    let f = edited(&mut h);
    assert_eq!(confirmed(&f.foundation, f.position), Confirmed::Here);
    {
        let r = h.state_mut().ready().unwrap();
        let (what, command) = f.command(r.model.stored_line()).unwrap();
        assert!(r.perform(crate::edit::Action::Command { what, command }));
        let mut position = f.position;
        position[0] += 12.0;
        let command = ohl_session::Command::MoveStructure {
            id: "T3".into(),
            position,
        };
        let what = "moved".to_owned();
        assert!(r.perform(crate::edit::Action::Command { what, command }));
        assert!(words(&r.model, "T3").contains("not confirmed here, but 12.0 m away"));
    }
    form(&mut h);
    assert!(has(&h, "It was confirmed 12.0 m from here: look again."));
}

/// What OHL-Structure is handed: the ids, whether it is confirmed here, the
/// place and the coordinate system.
#[test]
fn handed_to_the_structure_application() {
    let mut m = project("stands-on-handed");
    // (Where it stands is told of all: a ground picked there is so far.)
    let none = placed(&m)["T3"].clone();
    assert!(none.foundation_type.is_none() && none.ground.is_none() && !none.confirmed);
    stand(&mut m, "T3", on("pad-2.8", "gravel"));
    let p = placed(&m);
    let t3 = &p["T3"];
    assert_eq!(t3.foundation_type.as_deref(), Some("pad-2.8"));
    assert_eq!(t3.ground.as_deref(), Some("gravel"));
    assert!(!t3.confirmed);
    assert_eq!(t3.at, m.line.structure("T3").unwrap().position);
    assert_eq!(t3.crs.as_deref().unwrap_or(""), m.line.crs.trim());
}

/// A foundation or a ground saved beside the structure's file is a change
/// of its own (nothing of the line is read again for it).
#[test]
fn saved_there_is_a_change_of_its_own() {
    use crate::structure_app::{Change, POLL, StructureApps};
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-design-stands-on-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.ohls");
    std::fs::write(&path, "id = \"t\"\n").unwrap();
    let mut apps = StructureApps::default();
    apps.watch_libraries(&path, "t", Vec::new());
    assert!(apps.poll().is_empty());
    for (folder, file) in [("Foundations", "a.ohlfo"), ("Grounds", "b.ohlgr")] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::write(dir.join(folder).join(file), "id = \"x\"\n").unwrap();
        std::thread::sleep(POLL + Duration::from_millis(50));
        assert_eq!(apps.poll(), vec![Change::Foundations("t".into())]);
        std::thread::sleep(POLL + Duration::from_millis(50));
        assert!(apps.poll().is_empty());
    }
}

/// The window on the project `m`, T3 of the type of the example's
/// structure file `type-03`, read from the project.
fn window_typed(name: &str, change: impl FnOnce(&mut Model)) -> Harness<'static, App> {
    let mut m = project(name);
    change(&mut m);
    let mut h = window(m);
    let file = crate::tests::root().join("examples/synthetic-line/Structures/type-03.ohls");
    let r = h.state_mut().ready().unwrap();
    let kind = crate::library::LibraryKind::StructureTypes;
    let to = (r.model.library_dir.clone().unwrap()).join("structures");
    std::fs::create_dir_all(&to).unwrap();
    std::fs::copy(file, to.join("type-03.ohls")).unwrap();
    r.library_saved(kind, crate::library::PageAction::Saved(to));
    let mut form = StructureForm::of(&r.model, "T3").unwrap();
    form.structure_type = Some("type-03".into());
    let (what, command) = form.command(r.model.stored_line()).unwrap();
    assert!(r.perform(crate::edit::Action::Command { what, command }));
    h.run_steps(4);
    h
}

/// T3's structure file with OHL-Foundations looking at it, and where its
/// choice is written.
fn looked_at_there(h: &mut Harness<'static, App>) -> std::path::PathBuf {
    let r = h.state_mut().ready().unwrap();
    let of = r.model.line.structure("T3").unwrap().structure_type.clone();
    let of = of.unwrap();
    let (path, placed) = crate::structure_app::prepare_edit(&r.model, &of, Some("T3")).unwrap();
    // (The values computed again are not what is tested.)
    r.structure_apps
        .watch_foundations(&path, &of, placed.unwrap());
    ohl_structure_loads::foundation_choice_path(&path, Some("T3"))
}

fn chosen(foundation: &str, ground: &str, confirmed: bool) -> StandsOn {
    StandsOn {
        foundation: Some(foundation.into()),
        ground: Some(ground.into()),
        confirmed,
    }
}

/// `want` chosen for T3 in OHL-Foundations while the line said `instead_of`.
fn choose(h: &mut Harness<'static, App>, at: &Path, want: StandsOn, instead_of: StandsOn) {
    let mut c = Choice::new("T3", want, instead_of);
    let r = h.state_mut().ready().unwrap();
    c.at = Some(r.model.line.structure("T3").unwrap().position);
    std::fs::write(at, c.to_toml().unwrap()).unwrap();
    std::thread::sleep(crate::structure_app::POLL + Duration::from_millis(50));
    h.run_steps(4);
}

fn t3(h: &mut Harness<'static, App>) -> StructureFoundation {
    of(&h.state_mut().ready().unwrap().model, "T3")
}

fn undo(h: &mut Harness<'static, App>) {
    let r = h.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Undo));
    std::thread::sleep(crate::structure_app::POLL + Duration::from_millis(50));
    h.run_steps(4);
}

/// Chosen in OHL-Foundations: one edit of the line, undone in one step and
/// not taken again; the structure's window open meanwhile shows it. One
/// chosen again is taken.
#[test]
fn chosen_in_ohl_foundations_is_one_edit() {
    let mut h = window_typed("stands-on-chosen", |_| {});
    let at = looked_at_there(&mut h);
    let r = h.state_mut().ready().unwrap();
    let f = StructureForm::of(&r.model, "T3").unwrap();
    r.editor = Some(crate::editors::Form::Structure(f));
    let before = r.model.revision();
    let want = chosen("pad-2.8", "gravel", true);
    choose(&mut h, &at, want.clone(), StandsOn::default());
    let now = t3(&mut h);
    assert_eq!(now.foundation_type.as_deref(), Some("pad-2.8"));
    assert_eq!(now.ground.as_deref(), Some("gravel"));
    assert!(now.confirmed.is_some());
    assert!(has(&h, "T3: foundation pad-2.8, ground gravel (confirmed)"));
    let r = h.state_mut().ready().unwrap();
    assert!(words(&r.model, "T3").contains("confirmed"));
    let Some(crate::editors::Form::Structure(f)) = &r.editor else {
        panic!("no structure window");
    };
    assert_eq!(f.foundation, now);
    assert_eq!(r.model.revision(), before);
    r.editor = None;
    undo(&mut h);
    assert_eq!(t3(&mut h), StructureFoundation::default());
    assert!(
        h.state_mut()
            .ready()
            .unwrap()
            .structure_apps
            .reports
            .is_empty()
    );
    choose(&mut h, &at, want, StandsOn::default());
    assert_eq!(t3(&mut h), now);
}

/// The line was changed since the structure was looked at there: it stays,
/// and both are said. A choice of an older session counts for nothing.
#[test]
fn the_line_stays_the_truth() {
    let mut h = window_typed("stands-on-truth", |m| {
        stand(m, "T3", on("block-1.6", "clay"));
    });
    // An older session's file, there before: never looked at.
    let r = h.state_mut().ready().unwrap();
    let of = r.model.line.structure("T3").unwrap().structure_type.clone();
    let (path, _) = crate::structure_app::prepare_edit(&r.model, &of.unwrap(), Some("T3")).unwrap();
    let old = ohl_structure_loads::foundation_choice_path(&path, Some("T3"));
    let line_says = chosen("block-1.6", "clay", false);
    let c = Choice::new("T3", chosen("pad-2.8", "gravel", false), line_says);
    std::fs::write(old, c.to_toml().unwrap()).unwrap();
    let at = looked_at_there(&mut h);
    std::thread::sleep(crate::structure_app::POLL + Duration::from_millis(50));
    h.run_steps(4);
    assert_eq!(t3(&mut h), on("block-1.6", "clay"));
    // Chosen where the line said something else.
    let want = chosen("pad-2.8", "gravel", true);
    choose(&mut h, &at, want, StandsOn::default());
    assert_eq!(t3(&mut h), on("block-1.6", "clay"));
    let reports = &h.state_mut().ready().unwrap().structure_apps.reports;
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].title, "What T3 stands on was not changed");
    for said in ["pad-2.8", "block-1.6", "The line stays as it is"] {
        assert!(reports[0].text.contains(said), "{said}");
    }
}

/// The button of a structure's properties starts OHL-Foundations on its
/// structure file, with its place's line values.
#[test]
fn opened_in_ohl_foundations_with_its_loads() {
    let mut h = window_typed("stands-on-open", |_| {});
    let r = h.state_mut().ready().unwrap();
    r.structure_apps.dry_run = Some(Vec::new());
    r.open_in_foundations("T3");
    let apps = &h.state_mut().ready().unwrap().structure_apps;
    assert_eq!(apps.dry_names, ["ohl-foundations"]);
    let started = &apps.dry_run.as_ref().unwrap()[0];
    let k = (started.iter()).position(|a| a == "--line-values").unwrap();
    let values = started[k + 1].to_string_lossy();
    assert!(values.ends_with(".T3.line-values.json"), "{values}");
}

/// A copy elsewhere takes the foundation along and not the ground: that is
/// of the place.
#[test]
fn a_copy_takes_the_foundation_not_the_ground() {
    let mut m = project("stands-on-copy");
    let copy = |m: &Model| {
        let of = m.line.structure("T3").unwrap();
        let mut position = of.position;
        position[0] += 100.0;
        let place = crate::station_place::Place {
            station: 0.0,
            offset: 0.0,
            on_ground: true,
            point: None,
            angle_point: false,
            position,
            orientation_deg: of.orientation_deg,
        };
        crate::station_place::copy_of(of, "T30", &place, Vec::new())
    };
    let mut f = on("pad-2.8", "gravel");
    f.confirmed = Some(GroundConfirmed {
        ground: "gravel".into(),
        at: m.line.structure("T3").unwrap().position,
    });
    stand(&mut m, "T3", f.clone());
    let only = StructureFoundation {
        foundation_type: Some("pad-2.8".into()),
        ..Default::default()
    };
    assert_eq!(copy(&m).foundation.as_deref(), Some(&only));
    f.foundation_type = None;
    stand(&mut m, "T3", f);
    assert_eq!(copy(&m).foundation, None);
}

/// A foundation that names entries of the project's library is the one with
/// their values, and no result of the line gets out of date by an entry.
#[test]
fn a_foundation_takes_its_entries_from_the_project() {
    let mut m = project("foundation-parts");
    let revision = m.revision();
    let named = example("pad-on-named-micropiles.ohlfo");
    put(&mut m, FOUNDATIONS, "named.ohlfo", named);
    let of = |m: &Model| {
        let library = crate::stands_on::Library::of(m);
        library.foundation("pad-2.0-piles-named").cloned()
    };
    assert!(of(&m).unwrap_err().contains("nothing taken"));
    let parts = example("FoundationParts/example-parts.ohlfparts");
    put(&mut m, FOUNDATION_PARTS, "a.ohlfparts", parts.clone());
    let f = of(&m).unwrap();
    assert_eq!(f.taken.len(), 6);
    // Its values are invented: said in the Structures table. A data sheet's
    // are not.
    stand(&mut m, "T3", on("pad-2.0-piles-named", "gravel"));
    let said = words(&m, "T3");
    assert!(
        said.starts_with("values nobody has confirmed: concrete example-concrete-25 (an example")
            && said.contains("micropile example-pile-180"),
        "{said}"
    );
    let sheet = parts.replace("origin = \"example\"", "origin = \"maker\"");
    put(&mut m, FOUNDATION_PARTS, "a.ohlfparts", sheet);
    assert!(!words(&m, "T3").contains("nobody has confirmed"));
    let thinner = parts.replace("wall = \"8 mm\"", "wall = \"7 mm\"");
    put(&mut m, FOUNDATION_PARTS, "a.ohlfparts", thinner);
    assert_ne!(of(&m).unwrap().footing, f.footing);
    assert_eq!(m.revision(), revision);
}
