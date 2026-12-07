// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The panels' and the New structure window's **user guide ↗** (help
//! review 2026-12-06, batch S1: the Geometry, Body and Design panels, the
//! To do list, the Inspector): every one opens a section of the manual
//! that exists, for the table it shows; a click opens it. With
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
/// own), the To do list and the Inspector have their section; the New
/// structure window and Weight & quantities too.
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
        crate::joint_tools::CONTINUOUS_PAGE,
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
fn shot(h: &mut Harness<'static, StructureApp>, name: &str, crop: Option<egui::Rect>) {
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
fn left_pane(h: &Harness<'static, StructureApp>) -> egui::Rect {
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
/// the example tower, the To do list and the Inspector: each user guide ↗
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
        (Panel::Level, None, "to-do"),
    ] {
        open_and_click(&mut h, panel, sheet);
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
