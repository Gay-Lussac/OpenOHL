// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The panels' and the New structure window's **user guide ↗** (help
//! review 2026-12-06, batch S1: the Geometry, Body and Design panels, the
//! Design steps, the Inspector; batch S2: Joint details, Member details,
//! the Detail view, the Loads panels and windows, FE results, Libraries,
//! the Plugin manager, Load cases from a design code, Export options):
//! every one opens a section of the manual that exists, for the table it
//! shows; a click opens it. With
//! `OHL_RENDER_PNG` set, the panels are rendered for the user guide
//! (`structure-<name>.png`, made as `USER=tester`), with the controls
//! the rendered panel has listed beside each (`<name>.controls.txt`: the
//! review's count from the window as rendered, Q7).

use std::path::{Path, PathBuf};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ohl_structure_edit::Handle;

use crate::app::{Sheet, StructureApp};
use crate::layout::{Area, Panel};
use crate::tests::copy_of;

/// The text of the manual's `page` (e.g. `user-guide/structure-body`).
fn read(page: &str) -> String {
    let p = crate::help::shipped(&format!("docs/{page}.md")).expect(page);
    std::fs::read_to_string(p).unwrap()
}

/// Every table of every panel of the Geometry, Body and Design menus (but
/// Joint and Member details and Weight & quantities, whose help is their
/// own), the Design steps and the Inspector have their section; the New
/// structure window, Weight & quantities, Continuous members, About and
/// Unsaved changes too (help batch M1: the last two).
#[test]
fn every_panel_opens_its_section() {
    let mut with = 0;
    for p in Panel::ALL {
        let sheets: Vec<Option<Sheet>> = if p.sheets().is_empty() {
            vec![None]
        } else {
            p.sheets().iter().map(|s| Some(s.0)).collect()
        };
        for s in sheets {
            let Some((page, anchor)) = p.guide(s) else {
                let own = matches!(
                    p,
                    Panel::JointDetails | Panel::MemberDetails | Panel::Quantities
                );
                assert!(
                    !matches!(p.area(), Some(Area::Geometry | Area::Body | Area::Design)) || own,
                    "{p:?}: no user guide"
                );
                continue;
            };
            with += 1;
            assert!(
                ohl_ui::tool_window::has_heading(&read(page), anchor),
                "{p:?} {s:?}: no heading for {page}#{anchor}"
            );
        }
    }
    assert!(with >= 19, "{with}");
    for (page, anchor) in [
        crate::start::NEW_STRUCTURE_PAGE,
        crate::quantities_panel::QUANTITIES_PAGE,
        ohl_foundation_ui::SEEN_GUIDE,
        crate::joint_tools::CONTINUOUS_PAGE,
        crate::menus::ABOUT_GUIDE,
        crate::app::UNSAVED_GUIDE,
        crate::app::CHANGED_GUIDE,
        crate::libraries::NAME_TAKEN_GUIDE,
    ] {
        assert!(
            ohl_ui::tool_window::has_heading(&read(page), anchor),
            "{page}#{anchor}"
        );
    }
}

/// A harness `width` × `height` points on `path`.
fn harness_sized(path: &Path, width: f32, height: f32) -> Harness<'static, StructureApp> {
    let gpu = ohl_render::headless_device().is_ok();
    assert!(
        gpu || ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
        "no GPU"
    );
    let mut builder = Harness::builder()
        .with_size(egui::vec2(width, height))
        .with_max_steps(8);
    if gpu {
        builder = builder.wgpu();
    }
    let path = path.to_path_buf();
    let mut h = builder.build_eframe(move |cc| {
        let mut app = StructureApp::new(cc.wgpu_render_state.clone());
        app.open(&path);
        app
    });
    h.run();
    h
}

/// The folder the pictures go to (`OHL_RENDER_PNG`, a GPU there).
fn shots() -> Option<PathBuf> {
    ohl_core::env::var_os("OHL_RENDER_PNG")
        .filter(|_| ohl_render::headless_device().is_ok())
        .map(PathBuf::from)
}

/// Saves the window as `structure-<name>.png` (all of it, or the part
/// `crop` in points), and the controls drawn in that part as
/// `<name>.controls.txt` (role and name, in their order on the screen).
pub(crate) fn shot(h: &mut Harness<'static, StructureApp>, name: &str, crop: Option<egui::Rect>) {
    let Some(dir) = shots() else {
        return;
    };
    // No pointer over the picture (the guide button was just clicked).
    h.event(egui::Event::PointerGone);
    h.run_steps(4);
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / h.ctx.content_rect().width();
    let all = h.ctx.content_rect();
    let rect = crop.unwrap_or(all).intersect(all);
    let x0 = (rect.left() * ppp).max(0.0) as u32;
    let y0 = (rect.top() * ppp).max(0.0) as u32;
    let x1 = ((rect.right() * ppp) as u32).min(image.width());
    let y1 = ((rect.bottom() * ppp) as u32).min(image.height());
    image::imageops::crop_imm(&image, x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
        .to_image()
        .save(dir.join(format!("structure-{name}.png")))
        .unwrap();
    use egui::accesskit::Role;
    let mut found: Vec<(egui::Pos2, String)> = h
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .filter(|n| rect.contains(n.rect().center()))
        .filter_map(|n| {
            let a = n.accesskit_node();
            let role = a.role();
            matches!(
                role,
                Role::Button
                    | Role::CheckBox
                    | Role::ComboBox
                    | Role::TextInput
                    | Role::SpinButton
                    | Role::Slider
                    | Role::RadioButton
                    | Role::Link
            )
            .then(|| {
                (
                    n.rect().min,
                    format!("{role:?}\t{}", a.label().unwrap_or_default()),
                )
            })
        })
        .collect();
    found.sort_by(|a, b| (a.0.y, a.0.x).partial_cmp(&(b.0.y, b.0.x)).unwrap());
    let text: Vec<String> = found.into_iter().map(|(_, t)| t).collect();
    std::fs::write(
        dir.join(format!("{name}.controls.txt")),
        text.join("\n") + "\n",
    )
    .unwrap();
}

/// The panel `panel` in front with its table `sheet`; its user guide ↗
/// clicked: the page and section of [`Panel::guide`] opened.
fn open_and_click(h: &mut Harness<'static, StructureApp>, panel: Panel, sheet: Option<Sheet>) {
    if let Some(s) = sheet {
        h.state_mut().sheets.insert(panel, s);
    }
    h.state_mut().focus(panel);
    h.run();
    let (page, anchor) = panel.guide(sheet).expect("a guide");
    let title = panel.title();
    h.get_by_label(&format!("{title}: user guide ↗")).click();
    h.run();
    assert_eq!(
        crate::help::guide_outcome(&h.ctx, title),
        Some(Ok(format!("{page}#{anchor}"))),
        "{title}"
    );
}

/// The panels' tables full width (the 3D view closed for the picture).
fn tables_alone(h: &mut Harness<'static, StructureApp>) {
    crate::layout::close_panel(&mut h.state_mut().dock, Panel::View3d);
    crate::layout::close_panel(&mut h.state_mut().dock, Panel::JointView);
    h.run();
}

/// The left pane (the text and edit panels) beside the 3D view.
pub(crate) fn left_pane(h: &Harness<'static, StructureApp>) -> egui::Rect {
    let all = h.ctx.content_rect();
    egui::Rect::from_min_max(
        all.min,
        egui::pos2(
            all.left() + all.width() * crate::layout::LEFT_SHARE + 4.0,
            all.bottom(),
        ),
    )
}

/// Geometry, Body (but generators, pole, extensions) and Design panels of
/// the example tower, the Design steps and the Inspector: each user guide ↗
/// opens its section; rendered for the manual.
#[test]
fn the_panels_open_their_sections_and_are_rendered() {
    let path = copy_of("type-02.ohls", "help-panels");
    // The example cross-sections beside it (the Cross-section library
    // tab, the members' lists).
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let sections = path.parent().unwrap().join("Sections");
    std::fs::create_dir_all(&sections).unwrap();
    std::fs::copy(
        root.join("libraries/sections/example-sections.ohlsec"),
        sections.join("example-sections.ohlsec"),
    )
    .unwrap();
    let mut h = harness_sized(&path, 1500.0, 900.0);
    tables_alone(&mut h);
    for (panel, sheet, name) in [
        (
            Panel::PointsInsulators,
            Some(Sheet::Points),
            "attachment-points",
        ),
        (Panel::PointsInsulators, Some(Sheet::Strings), "strings"),
        (Panel::WiresSets, Some(Sheet::Wires), "wire-points"),
        (Panel::WiresSets, Some(Sheet::Sets), "sets"),
        (Panel::StructureFields, None, "structure-fields"),
        (Panel::Joints, None, "joints"),
        (Panel::Members, None, "members"),
        (Panel::Supports, None, "supports"),
        (Panel::MemberSections, None, "member-cross-sections"),
        (Panel::Groups, None, "groups"),
        (
            Panel::SectionsMaterials,
            Some(Sheet::Sections),
            "cross-sections",
        ),
        (
            Panel::SectionsMaterials,
            Some(Sheet::Materials),
            "materials",
        ),
        (
            Panel::SectionsMaterials,
            Some(Sheet::Library),
            "cross-section-library",
        ),
        // Its picture: the steps after a run over 100 % (proposal_ui_tests).
        (Panel::Level, None, ""),
    ] {
        open_and_click(&mut h, panel, sheet);
        if name.is_empty() {
            continue;
        }
        let rect = used(&h);
        shot(&mut h, name, Some(rect));
    }
    // The Inspector on a joint, a member and an attachment point, beside
    // the 3D view.
    let mut h = harness_sized(&path, 1300.0, 900.0);
    open_and_click(&mut h, Panel::Inspector, None);
    for (handle, name) in [
        (Handle::Joint("L10B".into()), "inspector-joint"),
        (Handle::Member("m1".into()), "inspector-member"),
        (Handle::Point("A1".into()), "inspector-point"),
    ] {
        h.state_mut().selected = vec![handle];
        h.run();
        let rect = left_pane(&h);
        shot(&mut h, name, Some(rect));
    }
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// The Generators panel with the legs-and-panels form open (its preview in
/// the view), the Pole and Pole design panels of a pole brought into its
/// file, the Extensions panel with a piece built and shown.
#[test]
fn the_body_panels_open_their_sections_and_are_rendered() {
    let path = copy_of("type-01.ohls", "help-generators");
    let mut h = harness_sized(&path, 1400.0, 900.0);
    open_and_click(&mut h, Panel::Generators, None);
    h.get_by_label("legs and panels").click();
    h.run();
    shot(&mut h, "generators", None);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();

    let path = copy_of("type-05.ohls", "help-pole");
    copy_of("steel-pole-30m.ohlp", "help-pole");
    let mut h = harness_sized(&path, 1400.0, 900.0);
    open_and_click(&mut h, Panel::Pole, None);
    h.get_by_label("Bring it into this file").click();
    h.run();
    h.get_by_label("+ Height").click();
    h.run();
    shot(&mut h, "pole", None);
    open_and_click(&mut h, Panel::PoleDesign, None);
    let rect = left_pane(&h);
    shot(&mut h, "pole-design", Some(rect));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();

    let path = copy_of("type-02.ohls", "help-extensions");
    let mut h = harness_sized(&path, 1400.0, 900.0);
    open_and_click(&mut h, Panel::Extensions, None);
    h.get_by_label("+ Extension").click();
    h.run();
    h.get_by_label("Build the piece").click();
    h.run();
    shot(&mut h, "extensions", None);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// File › New structure…: its user guide ↗ opens its section; rendered.
#[test]
fn the_new_structure_window_opens_its_section() {
    let path = copy_of("type-02.ohls", "help-new");
    let mut h = harness_sized(&path, 1300.0, 900.0);
    h.state_mut().new_structure = Some(crate::start::NewStructure::default());
    h.run();
    h.get_by_label("New structure: user guide ↗").click();
    h.run();
    let (page, anchor) = crate::start::NEW_STRUCTURE_PAGE;
    assert_eq!(
        crate::help::guide_outcome(&h.ctx, "New structure"),
        Some(Ok(format!("{page}#{anchor}")))
    );
    h.get_by_label("Barrel, two circuits, one earth wire")
        .click();
    h.run();
    let window = h
        .query_all_by_label_contains("New structure")
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .map(|n| n.rect())
        .max_by(|a, b| a.area().total_cmp(&b.area()));
    shot(&mut h, "new-structure", window.map(|r| r.expand(6.0)));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// Design › Continuous members…: rendered for its section (its user
/// guide ↗ is checked by `every_tool_has_its_section`).
#[test]
fn the_continuous_members_window_is_rendered() {
    let path = copy_of("type-02.ohls", "help-continuous");
    let mut h = harness_sized(&path, 1300.0, 900.0);
    h.state_mut().open_continuous_window();
    h.run();
    let window = h
        .query_all_by_label_contains("Continuous members")
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .map(|n| n.rect())
        .max_by(|a, b| a.area().total_cmp(&b.area()));
    shot(&mut h, "continuous-members", window.map(|r| r.expand(6.0)));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// The window down to its lowest widget (a table without the empty space
/// under it), its full width.
fn used(h: &Harness<'static, StructureApp>) -> egui::Rect {
    let all = h.ctx.content_rect();
    let bottom = h
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .map(|n| n.rect())
        // Widgets and text, not the panes holding them.
        .filter(|r| r.is_positive() && r.height() < 60.0 && all.contains_rect(*r))
        .map(|r| r.bottom())
        .fold(all.top(), f32::max);
    egui::Rect::from_min_max(
        all.min,
        egui::pos2(all.right(), (bottom + 12.0).min(all.bottom())),
    )
}

/// The windows of batch S2 with a user guide ↗ of their own (not a
/// panel's): each opens a section that exists; every panel of the Loads
/// and Results menus, Joint and Member details, the Detail view and the
/// Libraries has its own.
#[test]
fn the_s2_windows_open_their_sections() {
    for (page, anchor) in [
        crate::load_cases_tab::STORE_GUIDE,
        crate::plugins_ui::MANAGER_GUIDE,
        crate::plugins_ui::CODE_GUIDE,
        crate::export_menu::OPTIONS_GUIDE,
    ] {
        assert!(
            ohl_ui::tool_window::has_heading(&read(page), anchor),
            "{page}#{anchor}"
        );
    }
    for p in [
        Panel::LoadRecipes,
        Panel::LoadTable,
        Panel::InTheLine,
        Panel::Results,
        Panel::JointDetails,
        Panel::MemberDetails,
        Panel::JointView,
        Panel::Libraries,
    ] {
        assert!(p.guide(None).is_some(), "{p:?}");
    }
}

/// The window `title` (its largest node of that name), a margin round it.
pub(crate) fn window_rect(h: &Harness<'static, StructureApp>, title: &str) -> Option<egui::Rect> {
    h.query_all_by_label_contains(title)
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .map(|n| n.rect())
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .map(|r| r.expand(6.0))
}

/// A panel opened as a window over the panels (the Loads panels): its
/// tabs, then down to its last widget, at the window's width (at a harness
/// 1500 points wide).
fn floating_panel(h: &Harness<'static, StructureApp>, title: &str) -> egui::Rect {
    let b = h.get_by_label(&format!("{title}: user guide ↗")).rect();
    let window = egui::Rect::from_min_size(
        egui::pos2(b.left() - 10.0, b.top() - 36.0),
        egui::vec2(975.0, 758.0),
    );
    let bottom = h
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .map(|n| n.rect())
        .filter(|r| r.is_positive() && r.height() < 60.0 && window.contains_rect(*r))
        .map(|r| r.bottom())
        .fold(b.bottom(), f32::max);
    egui::Rect::from_min_max(
        window.min,
        egui::pos2(window.right(), (bottom + 12.0).min(window.bottom())),
    )
}

/// Clicks the window's **`title`: user guide ↗** and checks it opened
/// `guide`.
fn click_guide(h: &mut Harness<'static, StructureApp>, title: &str, guide: (&str, &str)) {
    h.get_by_label(&format!("{title}: user guide ↗")).click();
    h.run();
    assert_eq!(
        crate::help::guide_outcome(&h.ctx, title),
        Some(Ok(format!("{}#{}", guide.0, guide.1))),
        "{title}"
    );
}

/// The right pane (the views) beside the left one.
fn right_pane(h: &Harness<'static, StructureApp>) -> egui::Rect {
    let all = h.ctx.content_rect();
    egui::Rect::from_min_max(
        egui::pos2(
            all.left() + all.width() * crate::layout::LEFT_SHARE - 4.0,
            all.top(),
        ),
        all.max,
    )
}

/// A harness `width` × `height` on `path`, started as `app` says.
fn harness_with(
    path: &Path,
    width: f32,
    height: f32,
    app: impl FnOnce(&mut StructureApp) + 'static,
) -> Harness<'static, StructureApp> {
    let gpu = ohl_render::headless_device().is_ok();
    let mut builder = Harness::builder()
        .with_size(egui::vec2(width, height))
        .with_max_steps(8);
    if gpu {
        builder = builder.wgpu();
    }
    let path = path.to_path_buf();
    let mut h = builder.build_eframe(move |cc| {
        let mut a = StructureApp::new(cc.wgpu_render_state.clone());
        app(&mut a);
        a.open(&path);
        a
    });
    h.run();
    h
}

/// Started for placed structure T2 of the example tower with invented
/// line values: the Load case editor, the Load table, Line loads, Store
/// in the structure file and FE results each open their section, the
/// Libraries panel and Export options too; rendered for the manual.
#[test]
fn the_load_and_result_panels_open_their_sections_and_are_rendered() {
    let path = copy_of("type-02.ohls", "help-loads");
    let dir = path.parent().unwrap().to_path_buf();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::copy(
        root.join("libraries/sections/example-sections.ohlsec"),
        dir.join("Sections/example-sections.ohlsec"),
    )
    .unwrap();
    // Invented line values at A1 and A11: a wind case and an ice case.
    let values = ohl_structure_loads::line_values_path(&path, "T2");
    let mut v = ohl_structure_loads::PlacedValues::pending("T2", "example line", "type-02", "");
    v.note = None;
    v.cases = vec!["wind".into(), "ice".into()];
    for (label, set) in [("A1", 1), ("A11", 11)] {
        use ohl_structure_loads::{LinePoint, LineQuantity as Q, LineValue};
        v.values.points.push(LinePoint {
            label: label.into(),
            sets: vec![set],
            phases: vec!["L1".into()],
            ..LinePoint::default()
        });
        for (case, q, value) in [
            ("wind", Q::Transverse, 4000.0),
            ("wind", Q::TransverseFactored, 6000.0),
            ("wind", Q::Vertical, 3000.0),
            ("wind", Q::VerticalFactored, 4050.0),
            ("ice", Q::Vertical, 8000.0),
            ("ice", Q::VerticalFactored, 10800.0),
        ] {
            v.values.values.push(LineValue {
                case: case.into(),
                point: Some(label.into()),
                set: None,
                quantity: q,
                value,
            });
        }
    }
    v.save(&values).unwrap();
    let vals = values.clone();
    let mut h = harness_with(&path, 1500.0, 900.0, move |a| {
        a.loads.placed = Some("T2".into());
        a.line_values = Some(vals);
    });
    tables_alone(&mut h);
    for (panel, name) in [
        (Panel::LoadRecipes, "load-case-editor"),
        (Panel::LoadTable, "load-table"),
        (Panel::InTheLine, "line-loads"),
    ] {
        open_and_click(&mut h, panel, None);
        if panel == Panel::LoadRecipes {
            // A case with its parts: its line forces and its own loads.
            h.root()
                .children_recursive()
                .find(|n| {
                    n.accesskit_node()
                        .label()
                        .is_some_and(|l| l.starts_with("high wind, from the left"))
                })
                .expect("the case high wind")
                .click();
            h.run();
        }
        let rect = floating_panel(&h, panel.title());
        shot(&mut h, name, Some(rect));
    }
    // Loads › Store the line's cases…: its window.
    h.state_mut().open_store();
    h.run();
    click_guide(
        &mut h,
        "Store in the structure file",
        crate::load_cases_tab::STORE_GUIDE,
    );
    let rect = window_rect(&h, "Store in the structure file");
    shot(&mut h, "store-in-the-structure-file", rect);
    h.state_mut().loads.store = None;
    h.run();
    // FE results: every case run (the Loads panels' window closed: it lies
    // over the panels).
    for panel in [Panel::LoadRecipes, Panel::LoadTable, Panel::InTheLine] {
        crate::layout::close_panel(&mut h.state_mut().dock, panel);
    }
    h.run();
    open_and_click(&mut h, Panel::Results, None);
    assert!(h.state_mut().can_run_results(), "FE results cannot run");
    let ctx = h.ctx.clone();
    let started = h.state_mut().run_results(&ctx);
    assert!(started, "not started: {:?}", h.state().message);
    let started = std::time::Instant::now();
    loop {
        h.step();
        if !h.state().results.running() {
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "no result in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run();
    match &h.state().results.results {
        Some(Err(e)) => panic!("the run failed: {e:?}"),
        None => panic!("not run"),
        Some(Ok(_)) => {}
    }
    let rect = used(&h);
    shot(&mut h, "fe-results", Some(rect));
    // The notes opened: the heading, then its first line.
    let mut opened = |starts: &str| {
        h.root()
            .children_recursive()
            .find(|n| (n.accesskit_node().value()).is_some_and(|l| l.starts_with(starts)))
            .unwrap_or_else(|| panic!("no {starts:?}"))
            .click();
        h.run();
    };
    opened("\u{23f5} Not on the safe side (");
    opened("\u{23f5} ");
    let rect = used(&h);
    shot(&mut h, "fe-results-notes", Some(rect));
    // The Libraries panel and File › Export › Export options….
    open_and_click(&mut h, Panel::Libraries, None);
    let rect = used(&h);
    shot(&mut h, "libraries", Some(rect));
    h.state_mut().export_options = true;
    h.run();
    click_guide(&mut h, "Export options", crate::export_menu::OPTIONS_GUIDE);
    let rect = window_rect(&h, "Export options");
    shot(&mut h, "export-options", rect);
    std::fs::remove_dir_all(&dir).ok();
}

/// File › Plugins › Plugin manager… with a folder holding copies of three
/// plugins' files (their entry files where built) and Loads › Load cases
/// from a design code…:
/// each opens its section; rendered for the manual.
#[test]
fn the_plugin_windows_open_their_sections_and_are_rendered() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let user = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-help-plugins-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&user);
    let folder = user.join("plugin-folder");
    for (from, name) in [
        ("plugins/examples/hello-python", "hello-python"),
        ("plugins/examples/geojson", "geojson"),
        ("plugins/codes/en50341", "en50341"),
    ] {
        let to = folder.join(name);
        std::fs::create_dir_all(&to).unwrap();
        for e in std::fs::read_dir(root.join(from)).unwrap().flatten() {
            if e.path().is_file() {
                std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
            }
        }
        // Its entry file where it is built (as tools/check.sh builds it).
        let wasm = Path::new("target/wasm32-wasip2/release").join(format!("{name}.wasm"));
        if root.join(from).join(&wasm).is_file() {
            std::fs::create_dir_all(to.join(wasm.parent().unwrap())).unwrap();
            std::fs::copy(root.join(from).join(&wasm), to.join(&wasm)).unwrap();
        }
    }
    ohl_plugins::PluginSettings {
        folders: vec![folder.clone()],
        ..Default::default()
    }
    .save(&ohl_plugins::PluginSettings::path(&user))
    .unwrap();
    let path = copy_of("type-02.ohls", "help-plugins");
    let u = user.clone();
    let mut h = harness_with(&path, 1300.0, 900.0, move |a| {
        a.plugins = crate::plugins_ui::PluginsState::load(Some(u));
    });
    h.state_mut().plugins.open_manager();
    h.run();
    click_guide(&mut h, "Plugin manager", crate::plugins_ui::MANAGER_GUIDE);
    let rect = window_rect(&h, "Plugin manager");
    shot(&mut h, "plugin-manager", rect);
    h.state_mut().plugins.open = false;
    h.state_mut().plugins.code = Some(crate::plugins_ui::CodeWindow {
        plugin: "en50341".into(),
        ..Default::default()
    });
    h.run();
    click_guide(
        &mut h,
        "Load cases from a design code",
        crate::plugins_ui::CODE_GUIDE,
    );
    let rect = window_rect(&h, "Load cases from a design code");
    shot(&mut h, "load-cases-from-a-design-code", rect);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
    std::fs::remove_dir_all(&user).ok();
}

/// An invented angle tower (the joint tests'): Joint details on joint N2
/// with its close-up and face view in the Detail view, Member details on
/// D1 with its leg laid flat: each user guide ↗ opens its section;
/// rendered for the manual.
#[test]
fn the_joint_panels_open_their_sections_and_are_rendered() {
    let path = copy_of("type-02.ohls", "help-joints");
    let dir = path.parent().unwrap().to_path_buf();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::copy(
        root.join("libraries/sections/example-sections.ohlsec"),
        dir.join("Sections/example-sections.ohlsec"),
    )
    .unwrap();
    let tower = dir.join("angles.ohls");
    std::fs::write(&tower, crate::joint_ui_tests::ANGLES).unwrap();
    let mut h = harness_sized(&tower, 1500.0, 950.0);
    h.state_mut().selected = vec![Handle::Joint("N2".into())];
    open_and_click(&mut h, Panel::JointDetails, None);
    h.run();
    h.state_mut().joints.yaw = 0.6;
    h.state_mut().joints.zoom = 0.9;
    h.run();
    let rect = left_pane(&h);
    shot(&mut h, "joint-details", Some(rect));
    let title = Panel::JointView.title();
    h.get_by_label(&format!("{title}: user guide ↗")).click();
    h.run();
    assert_eq!(
        crate::help::guide_outcome(&h.ctx, title),
        Some(Ok("user-guide/structure-joints#the-detail-view".into()))
    );
    let rect = right_pane(&h);
    shot(&mut h, "detail-view-close-up", Some(rect));
    h.get_by_label("Face view").click();
    h.run();
    let rect = right_pane(&h);
    shot(&mut h, "detail-view-face", Some(rect));
    // Member details on D1: its leg laid flat in the Detail view.
    h.state_mut().selected = vec![Handle::Member("D1".into())];
    open_and_click(&mut h, Panel::MemberDetails, None);
    h.run();
    let rect = left_pane(&h);
    shot(&mut h, "member-details", Some(rect));
    let rect = right_pane(&h);
    shot(&mut h, "detail-view-member", Some(rect));
    std::fs::remove_dir_all(&dir).ok();
}
