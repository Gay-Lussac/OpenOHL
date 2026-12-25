// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a structure stands on, seen here ([`crate::foundation_tab`]): the
//! foundation drawn or not, its type and its ground in words, the way to
//! OHL-Foundations; an arrangement kept from when it was calculated here
//! opens. The structures, foundations and grounds are INVENTED.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui_dock::{DockState, NodeIndex};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_foundation_model::choice::{Choice, StandsOn};
use ohl_structure_loads::{PlacedFoundation, foundation_choice_path, line_values_path};

use crate::app::StructureApp;
use crate::layout::Panel;
use crate::layout_tests::Memory;
use crate::made_ui_tests as made;

/// The example structure type-02 with a pad and a ground beside it.
fn folder(tag: &str) -> PathBuf {
    let (path, _) = made::folder(tag, None);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
    let dir = path.parent().unwrap();
    for (folder, file) in [
        ("Foundations", "pad-footing.ohlfo"),
        ("Grounds", "gravel.ohlgr"),
    ] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::copy(from.join(file), dir.join(folder).join(file)).unwrap();
    }
    path
}

fn window(path: &Path, line: Option<PathBuf>) -> Harness<'static, StructureApp> {
    let mut b = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_max_steps(8);
    if ohl_render::headless_device().is_ok() {
        b = b.wgpu();
    }
    let path = path.to_path_buf();
    let mut h = b.build_eframe(move |cc| {
        let mut app = StructureApp::new(cc.wgpu_render_state.clone());
        app.started.dry_run = Some(Vec::new());
        app.loads.placed = line.is_some().then(|| "T2".to_owned());
        app.line_values = line;
        app.open(&path);
        app.focus(Panel::Foundation);
        app
    });
    h.run_steps(6);
    h
}

fn has(h: &Harness<'static, StructureApp>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// What the 3D view draws of it.
fn drawn(h: &Harness<'static, StructureApp>) -> Option<u64> {
    h.state().view.foundation_key()
}

fn again(h: &mut Harness<'static, StructureApp>) {
    std::thread::sleep(std::time::Duration::from_millis(1100));
    h.run_steps(6);
}

/// Of a structure of the line: what the line says, drawn whatever menu is
/// worked in, off in Display options; an id no file says is said; what was
/// chosen in OHL-Foundations and is not in the line is said too.
#[test]
fn seen_as_the_line_says() {
    let path = folder("foundation-seen");
    let values = line_values_path(&path, "T2");
    let says = |foundation: &str, confirmed: bool| {
        let mut v = made::values(20_000.0, &["calm"]);
        v.foundation = Some(PlacedFoundation {
            foundation_type: Some(foundation.into()),
            ground: Some("gravel".into()),
            confirmed,
            at: [2_600_030.0, 1_200_040.0, 480.0],
            crs: Some("EPSG:2056".into()),
            surface: None,
            right_deg: None,
            terrain: None,
        });
        v.at_needed_version().save(&values).unwrap();
    };
    says("pad-2.8", true);
    let mut h = window(&path, Some(values.clone()));
    assert!(has(&h, "What the line says T2 stands on"));
    assert!(has(&h, "pad-2.8 \u{2014} "));
    assert!(has(&h, "gravel \u{2014} "));
    assert!(has(&h, "Confirmed for this structure"));
    let gpu = ohl_render::headless_device().is_ok();
    assert_eq!(drawn(&h).is_some(), gpu);
    crate::tool_window_tests::screen_shot(&mut h, "structure-foundation");
    for panel in [Panel::Members, Panel::Results, Panel::LoadTable] {
        h.state_mut().focus(panel);
        h.run_steps(4);
        assert_eq!(drawn(&h).is_some(), gpu, "{panel:?}");
    }
    h.state_mut().foundation_shown = false;
    h.run_steps(4);
    assert_eq!(drawn(&h), None);
    h.state_mut().foundation_shown = true;
    h.state_mut().focus(Panel::Foundation);
    says("pad-9", false);
    again(&mut h);
    assert!(has(
        &h,
        "no file of the project says it is foundation pad-9"
    ));
    assert!(has(&h, "Not confirmed for this structure"));
    assert_eq!(drawn(&h), None);
    let c = Choice::new(
        "T2",
        StandsOn {
            foundation: Some("pad-2.8".into()),
            ..StandsOn::default()
        },
        StandsOn::default(),
    );
    let at = foundation_choice_path(&path, Some("T2"));
    std::fs::write(at, c.to_toml().unwrap()).unwrap();
    again(&mut h);
    assert!(has(
        &h,
        "Chosen in OHL-Foundations, and not what the line says: foundation pad-2.8, ground none"
    ));
    // The structure is opened there at the same place.
    h.get_by_label(crate::foundation_tab::OPEN_IN_FOUNDATIONS)
        .click();
    h.run_steps(3);
    let started = h.state_mut().started.dry_run.clone().unwrap();
    assert_eq!(started.len(), 1);
    let (program, arguments) = &started[0];
    assert_eq!(*program, "ohl-foundations");
    assert_eq!(arguments[0], path.as_os_str());
    for (flag, is) in [
        ("--structure", "T2".as_ref()),
        ("--line-values", values.as_os_str()),
    ] {
        let k = arguments.iter().position(|a| a == flag).unwrap();
        assert_eq!(arguments[k + 1], is);
    }
}

/// Of a structure on its own: what was chosen for it in OHL-Foundations.
#[test]
fn seen_as_chosen_for_a_structure_on_its_own() {
    let path = folder("foundation-own");
    let mut h = window(&path, None);
    assert!(has(&h, "Nothing chosen yet"));
    assert_eq!(drawn(&h), None);
    let stands_on = StandsOn {
        foundation: Some("pad-2.8".into()),
        ground: Some("gravel".into()),
        confirmed: true,
    };
    let c = Choice::new("", stands_on, StandsOn::default());
    let at = foundation_choice_path(&path, None);
    std::fs::write(&at, c.to_toml().unwrap()).unwrap();
    again(&mut h);
    assert!(has(
        &h,
        "What was chosen for this structure in OHL-Foundations"
    ));
    assert!(has(&h, "Confirmed for this structure"));
    assert_eq!(drawn(&h).is_some(), ohl_render::headless_device().is_ok());
    std::fs::write(&at, "format = \"another\"").unwrap();
    again(&mut h);
    assert!(has(&h, "format \"another\""));
}

/// The tabs the next run opens with, `before` kept by the last one with the
/// Joints tab in the place of the cut of before.
fn next_run(before: DockState<Panel>) -> Vec<Vec<Panel>> {
    let mut storage = Memory::default();
    let mut app = StructureApp::new(None);
    app.dock = before;
    eframe::App::save(&mut app, &mut storage);
    let key = crate::layout::DOCK_KEY;
    let text = eframe::Storage::get_string(&storage, key).unwrap();
    assert!(text.contains("Joints"));
    eframe::Storage::set_string(
        &mut storage,
        key,
        text.replace("Joints", "FoundationSection"),
    );
    let mut next = StructureApp::new(None);
    next.restore(Some(&storage));
    let dock = next.dock.iter_leaves();
    dock.map(|(_, l)| l.tabs().to_vec()).collect()
}

/// An arrangement kept with the panel's pages of before (the Foundation on
/// the left, its cut beside the 3D view) opens, with Foundation once.
#[test]
fn an_arrangement_with_the_pages_of_before_opens() {
    let mut before = DockState::new(vec![Panel::Inspector, Panel::Foundation]);
    before.main_surface_mut().split_right(
        NodeIndex::root(),
        0.44,
        vec![Panel::View3d, Panel::Joints],
    );
    assert_eq!(
        next_run(before),
        [
            vec![Panel::Inspector, Panel::Foundation],
            vec![Panel::View3d]
        ]
    );
    // The cut alone was open: Foundation, where it stood.
    let alone = next_run(DockState::new(vec![Panel::View3d, Panel::Joints]));
    assert_eq!(alone, [vec![Panel::View3d, Panel::Foundation]]);
}
