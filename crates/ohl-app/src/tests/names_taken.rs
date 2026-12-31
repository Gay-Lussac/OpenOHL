// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is brought into a project under a name that is taken there is asked
//! about first (2026-12-24: a library file, a rule file, a sheet template, a
//! field plan, a drawing and an image replaced the one there without a
//! word). With `OHL_RENDER_PNG` set (and a GPU), the question's picture.

use ohl_ui::name_taken::TITLE;

use super::*;
use crate::library::LibraryKind;

fn harness(model: model::Model) -> Harness<'static, App> {
    let mut b = Harness::builder().with_size(egui::vec2(1500.0, 950.0));
    if gpu() {
        b = b.wgpu();
    }
    let mut h = b.build_eframe(move |cc| App::with_model(model, cc.wgpu_render_state.clone()));
    h.run();
    h
}

/// Saves the part `rect` of the window as `name`.png in `OHL_RENDER_PNG`.
pub(crate) fn picture(h: &mut Harness<'_, App>, name: &str, rect: egui::Rect) {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    h.event(egui::Event::PointerGone);
    h.run_steps(4);
    let Ok(all) = h.render() else {
        return;
    };
    let k = all.width() as f32 / h.ctx.content_rect().width();
    let r = rect.intersect(h.ctx.content_rect());
    let at = |v: f32| (v * k).round() as u32;
    let (x, y) = (at(r.left()), at(r.top()));
    image::imageops::crop_imm(&all, x, y, at(r.right()) - x, at(r.bottom()) - y)
        .to_image()
        .save(PathBuf::from(dir).join(format!("{name}.png")))
        .unwrap();
}

fn press(h: &mut Harness<'_, App>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn asked(h: &Harness<'_, App>) -> bool {
    h.query_all_by_label(TITLE).next().is_some()
}

/// The project's files of library kind `kind`.
fn kept(h: &mut Harness<'_, App>, kind: &str) -> std::collections::BTreeMap<String, String> {
    let r = h.state_mut().ready().unwrap();
    let s = r.model.session().unwrap();
    s.library_files(kind).unwrap().into_iter().collect()
}

/// A folder outside the project.
fn elsewhere(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-names-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_library_file_never_replaces_one_of_its_name_unasked() {
    let mut h = harness(typed_project("names-library"));
    let from = elsewhere("library").join("type-02.ohls");
    let page = |h: &mut Harness<'_, App>, new: bool| {
        let r = h.state_mut().ready().unwrap();
        r.edit_type("type-02");
        let sources = r.model.sources.clone();
        let page = r.libraries.get_mut(&LibraryKind::StructureTypes).unwrap();
        page.workspace.on = false;
        let done = if new {
            let dir = LibraryKind::StructureTypes.new_file_dir(&sources);
            page.create_at(&sources, &dir.join("type-02"))
        } else {
            page.import(&sources, &from)
        };
        assert_eq!(done, Ok(None));
        h.run();
        assert!(asked(h));
    };
    let first = kept(&mut h, "structures")["type-02.ohls"].clone();
    // Another type in a file of that name: Cancel, then both kept.
    let other = first.replacen("id = \"type-02\"", "id = \"type-09\"", 1);
    assert_ne!(other, first);
    std::fs::write(&from, &other).unwrap();
    page(&mut h, false);
    let rect = help_shots::window_rect(&h, TITLE).expand(8.0);
    picture(&mut h, "name-taken", rect);
    press(&mut h, "Cancel");
    assert!(!asked(&h));
    let files = kept(&mut h, "structures");
    assert_eq!(files["type-02.ohls"], first);
    assert!(!files.contains_key("type-02-2.ohls"));
    page(&mut h, false);
    press(&mut h, "Keep both");
    let files = kept(&mut h, "structures");
    assert_eq!(files["type-02.ohls"], first);
    assert_eq!(files["type-02-2.ohls"], other);
    // The same type in another version: not both; replaced when asked to,
    // and Undo has the first again.
    let newer = format!("{first}\n# newer\n");
    std::fs::write(&from, &newer).unwrap();
    page(&mut h, false);
    h.get_by_label_contains("Both cannot be kept: type-02 is in both files");
    press(&mut h, "Keep both");
    assert!(asked(&h), "greyed out");
    press(&mut h, "Overwrite");
    assert_eq!(kept(&mut h, "structures")["type-02.ohls"], newer);
    h.state_mut().ready().unwrap().model.undo().unwrap();
    assert_eq!(kept(&mut h, "structures")["type-02.ohls"], first);
    // A new file: both kept, its id its own.
    page(&mut h, true);
    assert_eq!(kept(&mut h, "structures")["type-02.ohls"], first);
    press(&mut h, "Keep both");
    let files = kept(&mut h, "structures");
    assert_eq!(files["type-02.ohls"], first);
    assert!(files["type-02-3.ohls"].contains("id = \"type-02-3\""));
}

#[test]
fn a_rule_file_never_replaces_one_of_its_name_unasked() {
    let mut h = harness(synthetic_project("names-rules"));
    let from = elsewhere("rules").join("mine.ohlr");
    let add = |h: &mut Harness<'_, App>, text: &str| {
        std::fs::write(&from, text).unwrap();
        let r = h.state_mut().ready().unwrap();
        let kept = crate::app::keep_rule_file(&r.model, &from);
        crate::app::rule_file_kept(r, kept);
        h.run();
    };
    let example = root().join("examples/synthetic-line/clearance-rules.ohlr");
    let first = std::fs::read_to_string(example).unwrap();
    let second = format!("{first}\n# another\n");
    add(&mut h, &first);
    assert_eq!(kept(&mut h, "rules")["mine.ohlr"], first);
    // The very same again: nothing to ask.
    add(&mut h, &first);
    assert!(!asked(&h));
    add(&mut h, &second);
    assert!(asked(&h));
    assert_eq!(kept(&mut h, "rules")["mine.ohlr"], first);
    press(&mut h, "Keep both");
    let files = kept(&mut h, "rules");
    assert_eq!(
        [&files["mine.ohlr"], &files["mine-2.ohlr"]],
        [&first, &second]
    );
    let r = h.state_mut().ready().unwrap();
    let chosen = r.clearances.chosen.map(|k| r.clearances.files[k].clone());
    assert!(chosen.unwrap().ends_with("mine-2.ohlr"));
}

#[test]
fn a_sheet_template_never_replaces_one_of_its_name_unasked() {
    use crate::sheet_ui::{Action, template_action};
    use ohl_ui::name_taken::WhenTaken;
    let mut h = harness(synthetic_project("names-sheets"));
    let from = elsewhere("sheets").join("mine.ohlsheet");
    let first = ohl_drawing::SheetTemplate::builtin().embedded();
    let mut key = "default".to_owned();
    let mut act = |h: &mut Harness<'_, App>, action| {
        let r = h.state_mut().ready().unwrap();
        let taken = template_action(&mut r.model, &mut key, &Default::default(), action);
        (taken.unwrap(), key.clone())
    };
    std::fs::write(&from, &first).unwrap();
    let (taken, key) = act(&mut h, Action::Load(from.clone()));
    assert!(taken.is_none() && key == "project:mine", "{key}");
    let there = kept(&mut h, crate::sheet_ui::KIND);
    std::fs::write(&from, format!("{first}\n# another\n")).unwrap();
    let (taken, _) = act(&mut h, Action::Load(from.clone()));
    let taken = taken.expect("asked");
    assert_eq!(kept(&mut h, crate::sheet_ui::KIND), there);
    let (again, key) = act(&mut h, Action::Keep(taken, WhenTaken::KeepBoth));
    assert!(again.is_none() && key == "project:mine-2", "{key}");
    let files = kept(&mut h, crate::sheet_ui::KIND);
    assert_eq!(files["mine.ohlsheet"], there["mine.ohlsheet"]);
    assert_eq!(files.len(), 2);
}

#[test]
fn a_drawing_never_replaces_one_of_its_name_unasked() {
    let mut h = harness(backgrounds_lines::project_with_backgrounds("names-drawing"));
    let dxf = elsewhere("drawing").join("cadastre.dxf");
    std::fs::write(
        &dxf,
        "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nA\n10\n0\n20\n0\n11\n9\n21\n9\n0\nENDSEC\n0\nEOF\n",
    )
    .unwrap();
    let r = h.state_mut().ready().unwrap();
    let file = r.model.sources.file.clone();
    let drawings = || {
        let all = ohl_background::Store::open(&file)
            .unwrap()
            .drawings()
            .unwrap();
        all.into_iter()
            .map(|d| (d.name, d.items))
            .collect::<Vec<_>>()
    };
    let before = drawings();
    assert_eq!(before.len(), 1, "{before:?}");
    r.backgrounds.drawing = Some(crate::backgrounds::DrawingImport {
        file: Some(dxf),
        name: "cadastre".into(),
        ..Default::default()
    });
    h.run();
    press(&mut h, "Import");
    assert!(asked(&h));
    assert_eq!(drawings(), before);
    h.get_by_label("Keep both").click();
    h.run_steps(4);
    let started = std::time::Instant::now();
    while drawings().len() < 2 && started.elapsed().as_secs() < 60 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(drawings(), [before[0].clone(), ("cadastre-2".into(), 1)]);
}

/// Images take the names of their files: two of one name in a run, and one
/// the layer has, each its own.
#[test]
fn images_of_one_name_each_get_their_own() {
    let files = ["/a/tile.tif", "/b/tile.tif", "/a/new.tif"].map(PathBuf::from);
    let names = |there: &[&str], both| crate::backgrounds::image_names(&files, there).names(both);
    assert_eq!(names(&[], false), ["tile", "tile-2", "new"]);
    assert_eq!(names(&["tile"], false), ["tile", "tile-3", "new"]);
    assert_eq!(names(&["tile"], true), ["tile-2", "tile-3", "new"]);
}

#[test]
fn a_field_plan_never_replaces_another_unasked() {
    let mut h = harness(synthetic_project("names-plan"));
    let text = ohl_electrical::field_plan::TEMPLATE;
    let name = format!("a.{}", ohl_electrical::field_plan::EXTENSION);
    let save = |h: &mut Harness<'_, App>, text: String, from: Option<&str>| {
        let r = h.state_mut().ready().unwrap();
        r.building_fields.show(0);
        r.building_fields.save_plan = Some((name.clone(), text, from.map(str::to_owned)));
        h.run();
        kept(h, ohl_electrical::field_plan::KIND)[&name].clone()
    };
    assert_eq!(save(&mut h, text.into(), None), text);
    // Edited and saved again: its own.
    let edited = format!("{text}\n# edited\n");
    assert_eq!(save(&mut h, edited.clone(), Some(&name)), edited);
    assert!(!asked(&h));
    // Another one given its name.
    assert_eq!(save(&mut h, text.into(), None), edited);
    assert!(asked(&h));
    press(&mut h, "Keep both");
    assert_eq!(kept(&mut h, ohl_electrical::field_plan::KIND).len(), 2);
}
