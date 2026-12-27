// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The load cases of every structure by a design code, driven as a user
//! would: the synthetic example line in a project, one structure without a
//! structure file, with the example plugin (invented rules). Nothing is
//! ticked, created or run by itself; Create is one undo; a line changed
//! leaves no usage counting; files written elsewhere are followed.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::app::App;
use crate::tests::root;

const PLUGIN: &str = "structure-load-cases-example";

/// The example plugin's folder, when it is built.
fn example() -> Option<PathBuf> {
    let dir = root().join("plugins/examples").join(PLUGIN);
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

/// The typed example line as a project keeping its libraries (T8, without a
/// type, added), the example plugin beside it.
fn app(tag: &str) -> Option<Harness<'static, App>> {
    let plugin = example()?;
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-line-cases-{tag}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Structures")).unwrap();
    for f in std::fs::read_dir(ex.join("Structures")).unwrap().flatten() {
        std::fs::copy(f.path(), dir.join("Structures").join(f.file_name())).unwrap();
    }
    std::fs::copy(ex.join("load-cases.ohllc"), dir.join("load-cases.ohllc")).unwrap();
    let file = dir.join("p.ohl");
    let mut line = ohl_line::Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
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
        let state = if gpu {
            cc.wgpu_render_state.clone()
        } else {
            None
        };
        let mut app = App::with_model(model, state);
        app.plugins = crate::plugins::Plugins::load(None, None);
        app.plugins.folders = vec![plugin];
        app.plugins.refresh();
        app
    });
    h.run_steps(4);
    Some(h)
}

fn w<'h>(h: &'h mut Harness<'static, App>) -> &'h mut LineCasesWindow {
    &mut h.state_mut().ready().unwrap().line_cases
}

/// Frames until nothing of the window is under way.
fn settle(h: &mut Harness<'static, App>) {
    h.run_steps(2);
    let started = std::time::Instant::now();
    while w(h).busy() {
        assert!(started.elapsed() < std::time::Duration::from_secs(120));
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.step();
    }
    h.run_steps(4);
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn has(h: &Harness<'static, App>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

fn row(h: &mut Harness<'static, App>, id: &str) -> LineRow {
    let r = w(h).rows().iter().find(|r| r.structure == id);
    r.unwrap_or_else(|| panic!("{id}: no row")).clone()
}

/// Opens it from Project › Structures and waits for its table.
fn open(h: &mut Harness<'static, App>) {
    crate::tests::line_menu(h, "Structures");
    click(h, "Load cases of every structure by a design code…");
    settle(h);
    if let Some(Err(e)) = &w(h).table.result {
        panic!("{e}");
    }
}

/// The window alone, light and dark, as `name`.png and `name`-dark.png in
/// `OHL_RENDER_PNG`, when set.
fn shot(h: &mut Harness<'static, App>, name: &str) {
    let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG").map(PathBuf::from) else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    for (theme, tag) in [(egui::Theme::Light, ""), (egui::Theme::Dark, "-dark")] {
        h.ctx.set_theme(theme);
        h.input_mut().events.push(egui::Event::PointerGone);
        h.run_steps(4);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / 1500.0;
        let image = match crate::tests::tool_shots::window_rect(h, TITLE) {
            Some(r) => crate::tests::tool_shots::crop(&image, r, ppp),
            None => image,
        };
        image.save(dir.join(format!("{name}{tag}.png"))).unwrap();
    }
    h.ctx.set_theme(egui::Theme::Light);
    h.run_steps(2);
}

#[test]
fn every_structure_is_confirmed_created_and_run() {
    let Some(mut h) = app("flow") else { return };
    open(&mut h);
    // The only plugin is taken; every structure is a row, the one without a
    // structure file too; nothing is ticked.
    assert_eq!(w(&mut h).rows().len(), 8);
    assert!(w(&mut h).picked.is_empty());
    assert!(
        w(&mut h)
            .rows()
            .iter()
            .all(|r| !r.confirmed && r.kept.is_none())
    );
    let t8 = row(&mut h, "T8");
    assert!(t8.made.unwrap_err().contains("no structure type"));
    assert!(has(
        &h,
        "Of 8 structures: 7 not confirmed, 1 without load cases"
    ));
    assert!(has(&h, "NOT ALL CHECKED"));
    assert!(has(&h, "Create (0)") && has(&h, "Run (0)"));
    shot(&mut h, "line-made-cases-proposed");

    // Picking is not confirming.
    click(&mut h, "Pick those shown");
    assert_eq!(w(&mut h).picked.len(), 8);
    assert!(w(&mut h).rows().iter().all(|r| !r.confirmed));
    click(&mut h, "Confirm the 8 picked");
    assert_eq!(w(&mut h).rows().iter().filter(|r| r.confirmed).count(), 7);
    assert!(!row(&mut h, "T8").confirmed);

    // Create: the files beside the structure files, in the project, one
    // undo for all of them.
    let undo = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model
            .editing
            .as_ref()
            .unwrap()
            .session
            .library_files("loads")
            .unwrap()
            .len()
    };
    let before = undo(&mut h);
    click(&mut h, "Create (7)");
    let status = w(&mut h).status.clone().unwrap();
    assert!(!status.1 && status.0.contains("7 structures"), "{status:?}");
    assert_eq!(undo(&mut h), before + 7);
    for id in ["T1", "T2", "T3", "T4", "T5", "T6", "T7"] {
        let r = row(&mut h, id);
        assert!(r.is_current() && !r.to_create(), "{id}");
        let at = ohl_structure_loads::made_cases_path(&r.file, id);
        assert_eq!(MadeCases::load(&at).unwrap(), r.made.ok(), "{id}");
    }
    // The headless tool's way, from the line's files: the same bytes.
    {
        let model = &h.state_mut().ready().unwrap().model;
        let work = model.library_dir.clone().unwrap();
        let line = work.with_extension("handed.ohl.json");
        std::fs::write(&line, model.stored_line().unwrap().to_json()).unwrap();
        let read = ohl_structure_link::line_inputs::LineInputs::load(
            &ohl_structure_link::line_inputs::LineFiles {
                line: line.clone(),
                name: crate::structure_app::line_name(model),
                cables: model.sources.library.clone().unwrap(),
                structures: model.sources.structures.clone().unwrap(),
                insulators: model.sources.insulators.clone().unwrap(),
                sections: Some(model.sections_folder()),
                weather: model.sources.weather.clone().unwrap(),
                load_cases: model.sources.load_cases.clone().unwrap(),
                local: false,
            },
        );
        std::fs::remove_file(&line).unwrap();
        let read = read.unwrap();
        let loads = read.inputs.compute().unwrap();
        let ids = ["T1", "T2", "T3", "T4", "T5", "T6", "T7"];
        let structures = (ids.iter())
            .map(|id| {
                let (t, f) = structure_file(&read.inputs.line, Some(&read.types), id);
                ((*id).to_owned(), t, f)
            })
            .collect();
        let name = crate::structure_app::line_name(model);
        let (places, without) = places_of(&read.inputs, &loads, &name, structures);
        assert!(without.is_empty());
        let host = ohl_structure_link::plugin_check::host().unwrap();
        let folder = (PLUGIN.to_owned(), example().unwrap());
        let offer = made_cases::offers(host, &[folder]).0.remove(0);
        let many = ManyPlaced::new(places, &read.sections, host, &offer);
        for r in read_rows(&many, &Default::default()) {
            let at = ohl_structure_loads::made_cases_path(&r.file, &r.structure);
            let kept = std::fs::read_to_string(at).unwrap();
            assert!(r.confirmed && r.is_current(), "{}", r.structure);
            assert_eq!(r.made.unwrap().to_toml().unwrap(), kept);
        }
    }
    // Checks › Structure loads says that they are not in its results.
    let r = h.state_mut().ready().unwrap();
    let ids = ["T1".to_owned(), "T2".to_owned(), "T8".to_owned()];
    let said = not_in_structure_loads(&r.model, &ids).unwrap();
    assert!(said.starts_with("2 of the structures have"), "{said}");
    assert!(not_in_structure_loads(&r.model, &ids[2..]).is_none());
    // The table still holds: its own files do not make it out of date.
    assert!(!has(&h, "Out of date"));
    assert!(has(&h, "Create (0)") && has(&h, "Run (3)"));

    // Run: only on the click.
    assert!(w(&mut h).rows().iter().all(|r| r.ran == Ran::No));
    click(&mut h, "Run (3)");
    settle(&mut h);
    for id in ["T2", "T4", "T6"] {
        let r = row(&mut h, id);
        assert!(
            r.result().is_some_and(|x| x.usage.is_some()),
            "{id}: {:?}",
            r.ran
        );
    }
    // (T2 and T4 share a file, not their load cases.)
    assert_ne!(row(&mut h, "T2").ran, row(&mut h, "T4").ran);
    assert!(has(&h, "4 without a body to check"));
    assert!(has(&h, "Largest usage") && has(&h, "of the 3 structures run"));
    h.state_mut().ready().unwrap().go_to_structure("T2");
    h.run_steps(3);
    crate::tests::note_colours::assert_red(&h, "Load cases by a design code");
    shot(&mut h, "line-made-cases");

    // Its report, made at once: every structure, what is not checked first.
    click(&mut h, "Report…");
    h.run_steps(3);
    while h.state_mut().ready().unwrap().reports.job.running() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(m.kind, crate::reports::Kind::DesignCode);
    assert_eq!(m.table.rows.len(), 8);
    assert_ne!(m.judged(), ohl_document::Judgement::Holds);
    assert!(m.verdict.contains("NOT ALL CHECKED"));
    let csv = m.table.csv();
    let t2 = csv.lines().find(|l| l.starts_with("T2,")).unwrap();
    assert!(t2.contains("Suspension") && t2.contains(",yes,"), "{t2}");
    let page = m.document.html();
    // (What is not checked directly under the head line, before any table.)
    let open = page.find("class=\"notsafe\">").unwrap();
    assert!(open < page.find("<h2>Results").unwrap());
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
        let to = PathBuf::from(dir).join("design-code-load-cases.html");
        std::fs::write(to, page).unwrap();
    }
    r.reports.open = false;
    h.run_steps(2);

    // One undo takes the seven files away: the table follows, no old usage
    // beside it.
    let r = h.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Undo));
    assert_eq!(undo(&mut h), before);
    w(&mut h).looked = None;
    h.run_steps(3);
    let r = row(&mut h, "T2");
    assert!(r.kept.is_none() && r.ran == Ran::No && r.confirmed);
    assert!(has(&h, "Create (7)") && !has(&h, "Largest usage"));
}

/// A kind chosen by hand; the line changed; a file of another program.
#[test]
fn a_change_leaves_nothing_old_counting() {
    let Some(mut h) = app("change") else { return };
    open(&mut h);
    let ctx = h.ctx.clone();
    let proposed = row(&mut h, "T2").entries.kind;
    let other = if proposed == "strain" {
        "suspension"
    } else {
        "strain"
    };
    let t2 = ["T2".to_owned()];
    w(&mut h).confirm(&t2, true);
    // Another kind: not confirmed with it.
    w(&mut h).set_kind(&t2, other, &ctx);
    settle(&mut h);
    let r = row(&mut h, "T2");
    assert_eq!((r.entries.kind.as_str(), r.confirmed), (other, false));
    w(&mut h).confirm(&t2, true);
    h.run_steps(2);
    click(&mut h, "Create (1)");
    click(&mut h, "Run (1)");
    settle(&mut h);
    assert!(has(&h, "Largest usage"));

    // The line changes: said, no usage counts, nothing to press but Read
    // again; what was confirmed is kept while it holds, the cases are of an
    // older line.
    {
        let r = h.state_mut().ready().unwrap();
        let mut position = r.model.line.structure("T1").unwrap().position;
        position[0] -= 2.0;
        assert!(r.perform(crate::edit::Action::Move {
            id: "T1".into(),
            position,
        }));
    }
    h.run_steps(3);
    assert!(has(&h, "Out of date: the line changed since"));
    assert!(!has(&h, "Largest usage"));
    {
        let r = h.state_mut().ready().unwrap();
        let stale = r.line_cases.out_of_date(&r.model);
        let report = r.line_cases.report(stale.as_deref()).unwrap();
        assert!(report.verdict().starts_with("OUT OF DATE: the line"));
        assert!(!report.passes());
        let page = report.document("a line", "").html();
        assert!(!page.contains("Largest usage") && page.contains("out of date"));
        let csv = report.table().csv();
        let t2 = csv.lines().find(|l| l.starts_with("T2,")).unwrap();
        assert!(t2.contains(",out of date,,,,"), "{t2}");
    }
    click(&mut h, "Run (1)");
    assert!(!w(&mut h).busy(), "greyed");
    click(&mut h, "Read again");
    settle(&mut h);
    let r = row(&mut h, "T2");
    assert!(r.confirmed && r.ran == Ran::No, "{:?}", r.lapsed);
    assert_eq!(r.entries.kind, other);
    assert_eq!(r.older().as_deref(), Some("made for an older line"));
    assert!(has(&h, "Create (1)") && has(&h, "Run (0)"));

    // Written elsewhere: followed.
    std::fs::remove_file(ohl_structure_loads::made_cases_path(&r.file, "T2")).unwrap();
    w(&mut h).looked = None;
    h.run_steps(3);
    assert!(row(&mut h, "T2").kept.is_none());
    // Another structure file: the table is not of it.
    let text = std::fs::read_to_string(&r.file).unwrap() + "\n# changed\n";
    std::fs::write(&r.file, text).unwrap();
    w(&mut h).looked = None;
    h.run_steps(3);
    assert!(has(&h, "Out of date: a structure file"));
}
