// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structures of a line handed to OHL-Foundations, driven as a user
//! would: the synthetic example line in a project, one structure without a
//! structure file. The time first, the file whole, the program started on it
//! once; the line changed is said beside the file and taken back by an undo;
//! foundations saved beside the structures come into the project.

use std::time::Duration;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_line::{GroundConfirmed, StructureFoundation};
use ohl_structure_link::line_file::LineFile;

use super::*;
use crate::app::App;
use crate::tests::root;

fn app(tag: &str) -> Harness<'static, App> {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-app-{}-line-foundations-{tag}",
        std::process::id()
    )));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Structures")).unwrap();
    for f in std::fs::read_dir(ex.join("Structures")).unwrap().flatten() {
        std::fs::copy(f.path(), dir.join("Structures").join(f.file_name())).unwrap();
    }
    std::fs::copy(ex.join("load-cases.ohllc"), dir.join("load-cases.ohllc")).unwrap();
    let file = dir.join("p.ohl");
    let mut line = ohl_line::Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
    for s in &mut line.structures {
        let confirmed = (s.id != "T4").then(|| GroundConfirmed {
            ground: "gravel".into(),
            at: s.position,
        });
        s.foundation = ["T2", "T4", "T6"].contains(&s.id.as_str()).then(|| {
            Box::new(StructureFoundation {
                foundation_type: Some("pad-2.8".into()),
                ground: Some("gravel".into()),
                confirmed,
            })
        });
    }
    let mut t8 = line.structure("T3").unwrap().clone();
    t8.id = "T8".into();
    t8.position[1] += 500.0;
    t8.structure_type = None;
    line.structures.push(t8);
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let model = crate::model::load(
        crate::model::Sources {
            file,
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 0,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Default::default()
        },
        &|_| {},
    )
    .unwrap();
    let mut builder = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .with_max_steps(8);
    let gpu = ohl_render::headless_device().is_ok();
    if gpu {
        builder = builder.wgpu();
    }
    let mut h = builder.build_eframe(move |cc| {
        let state = cc.wgpu_render_state.clone().filter(|_| gpu);
        App::with_model(model, state)
    });
    h.run_steps(4);
    w(&mut h).started.dry_run = Some(Vec::new());
    h
}

fn w<'h>(h: &'h mut Harness<'static, App>) -> &'h mut LineFoundations {
    &mut h.state_mut().ready().unwrap().line_foundations
}

fn w_of(h: &mut Harness<'static, App>) -> PathBuf {
    match &w(h).making.result {
        Some(Ok(m)) => m.file.clone(),
        Some(Err(e)) => panic!("{e}"),
        None => panic!("nothing written"),
    }
}

fn until(
    h: &mut Harness<'static, App>,
    what: &str,
    done: impl Fn(&mut Harness<'static, App>) -> bool,
) {
    let from = Instant::now();
    while !done(h) {
        assert!(from.elapsed() < Duration::from_secs(60), "{what}");
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    h.run_steps(3);
}

fn has(h: &Harness<'static, App>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

fn shot(h: &mut Harness<'static, App>, name: &str) {
    let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG").map(PathBuf::from) else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(4);
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / 1500.0;
    let r = crate::tests::tool_shots::window_rect(h, TITLE).unwrap();
    let image = crate::tests::tool_shots::crop(&image, r, ppp);
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

#[test]
fn the_line_is_handed_over_and_watched() {
    let mut h = app("flow");
    crate::tests::line_menu(&mut h, "Structures");
    h.get_by_label("Foundations of every structure\u{2026}")
        .click();
    h.run_steps(3);
    assert!(has(
        &h,
        "8 structures, 3 of them with a foundation and a ground"
    ));
    assert!(has(&h, "5 without one of the two"));
    assert!(has(&h, "1 with a ground that is not confirmed"));
    assert!(has(&h, "1 without a structure type"));
    // The time before anything else is solved.
    until(&mut h, "measured", |h| {
        let w = w(h);
        w.one_case.result.is_some() && !w.one_case.running()
    });
    assert!(has(&h, "about 1 s") || has(&h, "about "));
    assert!(w(&mut h).making.result.is_none());
    shot(&mut h, "line-foundations");

    h.get_by_label("3 Open the table").click();
    h.run_steps(2);
    until(&mut h, "written", |h| w(h).watched.is_some());
    let file = w(&mut h).watched.as_ref().unwrap().file.clone();
    let f = LineFile::open(&file).unwrap();
    assert_eq!(f.places.len(), 8);
    // (Beside the project, a file per line; the working copies go.)
    let results = format!("p.{}.foundation-results.json", plain(&f.head.line));
    assert_eq!(f.head.results, f.head.source.with_file_name(results));
    assert!(f.head.source.ends_with("p.ohl"));
    let t = |id: &str| &f.places[f.find(id).unwrap()];
    let stands = t("T2").foundation.clone().unwrap();
    assert_eq!(stands.foundation_type.as_deref(), Some("pad-2.8"));
    assert!(stands.confirmed && !t("T4").foundation.as_ref().unwrap().confirmed);
    assert!(
        t("T8")
            .no_file
            .as_ref()
            .unwrap()
            .contains("no structure type")
    );
    assert!(t("T2").file.as_ref().unwrap().is_file());
    // As one structure handed over gets them.
    let r = h.state_mut().ready().unwrap();
    let inputs = inputs_of(&r.model, r.loads.local, r.loads.level_for(&r.model.line));
    let mut own = inputs.placed_values(&inputs.compute().unwrap(), "T2", &f.head.line);
    own.others.clear();
    assert_eq!(
        f.values(f.find("T2").unwrap()).unwrap(),
        own.at_needed_version()
    );
    // OHL-Foundations on it.
    let dry = w(&mut h).started.dry_run.clone().unwrap();
    assert_eq!(dry.len(), 1);
    assert_eq!(dry[0].0, "ohl-foundations");
    assert_eq!(dry[0].1[0], file.as_os_str());

    // The line is another one: said beside the file; an undo takes it back.
    let older = older_path(&file);
    assert!(!older.exists());
    let r = h.state_mut().ready().unwrap();
    let mut position = r.model.line.structure("T1").unwrap().position;
    position[0] -= 2.0;
    assert!(r.perform(crate::edit::Action::Move {
        id: "T1".into(),
        position,
    }));
    until(&mut h, "the change said", |_| older.exists());
    assert_eq!(std::fs::read_to_string(&older).unwrap(), "the line");
    assert!(has(&h, "The line changed since the table was opened"));
    let r = h.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Undo));
    until(&mut h, "taken back", |_| !older.exists());
    // The project was written meanwhile, the line is the same: the file is
    // the newer one.
    let source = f.head.source.clone();
    until(&mut h, "the newer one", |_| {
        written_since(&file, &source).is_none()
    });

    // What a structure stands on is another one: said too.
    let model = &mut h.state_mut().ready().unwrap().model;
    let t2 = model.line.structures.iter_mut().find(|s| s.id == "T2");
    t2.unwrap().foundation = None;
    model.line_version += 1;
    until(&mut h, "the foundation said", |_| older.exists());
    assert_eq!(
        std::fs::read_to_string(&older).unwrap(),
        "what the structures stand on"
    );

    // A foundation saved beside the structures comes into the project.
    let folder = file.parent().unwrap().join("Foundations");
    std::fs::create_dir_all(&folder).unwrap();
    let example = root().join("examples/foundations/pad-footing.ohlfo");
    std::fs::copy(example, folder.join("pad-footing.ohlfo")).unwrap();
    until(&mut h, "kept", |h| {
        let model = &h.state_mut().ready().unwrap().model;
        let files = model.session().unwrap();
        let files = files.library_files(crate::model::FOUNDATIONS).unwrap();
        files.iter().any(|(name, _)| name == "pad-footing.ohlfo")
    });
}

/// With one route worked on its structures only are written, solved on their
/// part of the line; the same values as from the whole line, a tower shared
/// with the other route with that route's wires too.
#[test]
fn the_routes_worked_on_have_the_whole_lines_values() {
    let mut h = app("routes");
    let ctx = h.ctx.clone();
    let mut write = |routes: &[&str], whole: bool| {
        let r = h.state_mut().ready().unwrap();
        let routes = routes.iter().map(|s| (*s).to_owned()).collect();
        r.model.set_work_routes(routes);
        let window = &mut r.line_foundations;
        window.open = true;
        window.whole = whole;
        let ids = window.counts(&r.model).ids;
        let of = window.state(&r.model, true, CalculationLevel::Rigid);
        let before = window.making.generation;
        window.make(&r.model, of, ids, &ctx);
        until(&mut h, "written", |h| w(h).making.generation > before);
        let made = w_of(&mut h);
        LineFile::open(&made).unwrap()
    };
    let values =
        |f: &LineFile| -> Vec<_> { (0..f.places.len()).map(|k| f.values(k).unwrap()).collect() };
    let all = write(&[], false);
    let all_values = values(&all);
    let branch = write(&["branch"], false);
    let ids: Vec<&str> = branch.places.iter().map(|p| p.structure.as_str()).collect();
    assert_eq!(ids, ["T3", "T6", "T7"]);
    for (p, v) in branch.places.iter().zip(values(&branch)) {
        let k = all.find(&p.structure).unwrap();
        assert_eq!(v, all_values[k], "{}", p.structure);
        assert_eq!(p.loads, all.places[k].loads, "{}", p.structure);
    }
    assert!(branch.head.of.starts_with("3 structures, "));
    // The whole line all the same, when it is asked.
    assert_eq!(write(&["branch"], true).places.len(), 8);
}

#[test]
fn names_of_files_are_plain() {
    assert_eq!(plain("North 1/2: a"), "North 1_2_ a");
    assert_eq!(plain(" .. "), "line");
}

#[test]
fn its_guide_has_the_section() {
    let page = root().join(format!("docs/{}.md", GUIDE.0));
    let text = std::fs::read_to_string(page).unwrap();
    assert!(ohl_ui::tool_window::has_heading(&text, GUIDE.1));
}
