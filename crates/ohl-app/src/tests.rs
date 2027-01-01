// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::app::App;
use crate::model::{self, Sources};
use crate::selection::Selection;

mod alignments;
mod analysis_windows;
mod asked;
mod backgrounds_lines;
mod branch_beside;
mod building_fields;
mod calculation_level;
mod check_rows;
mod check_shots;
mod check_windows;
mod checks_spacers;
mod clearances;
mod clouds_named;
mod connect;
mod contours;
mod country_view;
mod csv_limits;
mod default_cases;
mod display_codes;
mod drawing_windows;
mod edit_window;
mod edit_window_cases;
mod equipment_placed;
mod field_limits;
mod field_setup;
mod foundations_placed;
mod free_mouse;
mod ground_windows;
mod height_model;
pub(crate) mod help_shots;
mod hosting_ground;
mod in_place_line;
mod join_routes;
mod joined_points;
mod joined_writes;
mod kept;
mod kept_changes;
mod lazy_cases;
mod library_copies;
mod lidar;
mod load_case_defaults;
mod load_case_library;
mod local_winds;
mod lookups;
mod marks_joined;
mod merge_windows;
mod multi_select;
pub(crate) mod names_taken;
mod navigation;
mod network;
mod network_branches;
mod network_limits;
mod network_lost_entries;
mod network_windows;
pub(crate) mod note_colours;
mod objects;
mod open_verdicts;
mod other_line_winds;
mod parts_window;
mod placed_apply;
mod plugins_hosting;
mod project;
mod project_windows;
mod reports;
mod route_parameters;
mod route_wires;
mod routes_page;
mod server_tiles;
mod session_edits;
mod sheet_annotations;
mod sheet_tables;
mod slack_section;
mod snap_marker;
mod staking_legs;
mod string_assemblies;
mod string_builder;
mod string_library;
mod stringing;
mod strings_colours;
mod strings_deleted_assembly;
mod strings_given_here;
mod strings_picking;
mod strings_table_library;
mod strings_table_posts;
mod strings_type_shapes;
mod strings_window_stored;
mod strings_wrong_entry;
mod structure_loads_window;
mod structure_reference;
mod structure_windows;
mod structures_menus;
mod survey_points;
mod table_follow_ups;
mod tables_help;
mod tables_one_id;
mod thermal_pages;
pub(crate) mod tool_shots;
mod tutorial;
mod types_drawings;
mod types_light;
mod ui_review;
mod versions_menu;
mod view_solves;
mod window;
mod window_places;
mod wire_models;
mod worked_checks;
mod worked_fields;
mod worked_lists;
mod worked_part;
mod working_on;
mod working_on_window;
use clearances::*;
use objects::*;
use plugins_hosting::*;
pub(crate) use session_edits::*;
pub(crate) use types_drawings::*;
use window::*;

/// Opens `menu` of the menu bar, then its submenu `sub` (hovered): the
/// menus by task (OHL-Design UI review, 2026-10-26), e.g. Project ›
/// Terrain, Edit › Tools, File › Plugins.
pub(crate) fn submenu(h: &mut Harness<'_, App>, menu: &str, sub: &str) {
    h.get_by_label(menu).click();
    h.run();
    h.get_by_label(&format!("{sub} ⏵")).hover();
    h.run();
}

/// Opens the check window's *Model* (folded by default, 2026-10-31:
/// [`crate::check_ui::model_section`]), where its modelling settings are.
pub(crate) fn open_model(h: &mut Harness<'_, App>) {
    h.get_by_label_contains("  Model").click_accesskit();
    h.run_steps(3);
}

/// Opens Project › `sub` (Terrain, Structures, Sections, Criteria).
pub(crate) fn line_menu(h: &mut Harness<'_, App>, sub: &str) {
    submenu(h, "Project", sub);
}

/// The folder `name` of the running test in the temporary folder, removed
/// when the test ends: no other test's, also where that one takes the same
/// name (2026-12-30: two tests shown the same window emptied each other's
/// project); the same test gets the same folder again.
pub(crate) fn place(name: &str) -> PathBuf {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut test = DefaultHasher::new();
    std::thread::current().name().hash(&mut test);
    crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-app-{}-{:08x}-{name}",
        std::process::id(),
        test.finish() as u32
    )))
}

pub(crate) fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The anchors of the headings of the manual's page `page` (mdBook's:
/// lower case, spaces as `-`, punctuation dropped).
pub(crate) fn anchors_of(page: &str) -> Vec<String> {
    std::fs::read_to_string(root().join(format!("docs/{page}.md")))
        .unwrap()
        .lines()
        .filter_map(|l| l.strip_prefix('#'))
        .map(|h| {
            h.trim_start_matches('#')
                .trim()
                .to_lowercase()
                .chars()
                .filter_map(|c| match c {
                    ' ' => Some('-'),
                    c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// What **`title`: user guide ↗** opened (`ctx`'s record of the click): page
/// `guide.0` at section `guide.1`, a heading of that page.
pub(crate) fn opened(ctx: &egui::Context, title: &str, guide: (&str, &str)) {
    let said = crate::help::guide_outcome(ctx, title)
        .expect("clicked")
        .unwrap_or_else(|e| panic!("{title}: {e}"));
    let name = guide.0.rsplit('/').next().unwrap();
    assert!(said.contains(name), "{title}: {said}");
    assert!(said.contains(guide.1), "{title}: {said}");
    let anchors = anchors_of(guide.0);
    assert!(
        anchors.iter().any(|a| a == guide.1),
        "{title}: #{} not a heading of {}: {anchors:?}",
        guide.1,
        guide.0
    );
}

/// The roles of the controls a user works.
pub(crate) const CONTROLS: [Role; 9] = [
    Role::Button,
    Role::CheckBox,
    Role::RadioButton,
    Role::ComboBox,
    Role::TextInput,
    Role::SpinButton,
    Role::Slider,
    Role::Tab,
    Role::Link,
];

/// The controls inside `rect`, top to bottom, as `role: label` lines.
pub(crate) fn controls(h: &Harness<'_, App>, rect: egui::Rect) -> String {
    let mut found: Vec<(f32, f32, String)> = Vec::new();
    for role in CONTROLS {
        for n in h.query_all_by_role(role) {
            let r = n.rect();
            if !rect.expand(2.0).contains_rect(r) {
                continue;
            }
            let a = n.accesskit_node();
            let label = a.label().unwrap_or_default();
            let value = a.value().map(|v| format!(" = {v}")).unwrap_or_default();
            found.push((r.top(), r.left(), format!("{role:?}: {label}{value}")));
        }
    }
    found.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
    found.into_iter().map(|f| f.2 + "\n").collect()
}

pub(crate) fn gpu() -> bool {
    let gpu = ohl_render::headless_device().is_ok();
    assert!(
        gpu || ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
        "no GPU"
    );
    gpu
}

/// Every weather case solved (the application solves the others when
/// they are shown; the tests look at all of them), each as it is drawn
/// (as it is given, 2026-12-15).
fn solved_all(mut m: model::Model) -> model::Model {
    solve_every_case(&mut m);
    m
}

/// [`solved_all`] of `m`.
fn solve_every_case(m: &mut model::Model) {
    for k in 0..m.cases.len() {
        m.ensure_solved(k);
    }
}

/// Works on project line `name`, every weather case solved at once (the
/// application solves them in the background).
fn switch(m: &mut model::Model, name: &str) {
    m.switch_line(name).unwrap();
    solve_every_case(m);
}

/// The Run button of the check window titled `title` (in its footer, at
/// the bottom left): of the Run buttons in the window (its accessible
/// node is named by its title, as a layer may be too), the one nearest its
/// bottom left corner (several check windows may be open, overlapping).
pub(crate) fn run_in<'h>(h: &'h Harness<'_, App>, title: &str) -> egui_kittest::Node<'h> {
    let window = egui::accesskit::Role::Window;
    let w = h.get_by_role_and_label(window, title).rect();
    h.query_all_by_label("Run")
        .filter(|n| w.contains_rect(n.rect()))
        .min_by(|a, b| {
            let d = |n: &egui_kittest::Node<'_>| {
                (n.rect().left() - w.left()).abs() + (w.bottom() - n.rect().bottom()).abs()
            };
            d(a).total_cmp(&d(b))
        })
        .unwrap_or_else(|| panic!("no Run in \"{title}\""))
}

/// The shielded example line (examples/lightning: the synthetic line's
/// five structures, three phases and two earth wires) on the synthetic
/// survey.
pub(crate) fn shielded() -> model::Model {
    let ex = root().join("examples/synthetic-line");
    solved_all(
        model::load(
            Sources {
                file: root().join("examples/lightning/shielded-line.ohl.json"),
                library: Some(root().join("libraries/cables")),
                terrain: Some(ex.join("synthetic-survey.csv")),
                weather: Some(root().join("examples/lightning/weather-cases.ohlwc")),
                point_budget: 1000,
                corridor: 60.0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap(),
    )
}

pub(crate) fn synthetic() -> model::Model {
    let ex = root().join("examples/synthetic-line");
    solved_all(
        model::load(
            Sources {
                file: ex.join("synthetic-line.ohl.json"),
                library: Some(root().join("libraries/cables")),
                terrain: Some(ex.join("synthetic-survey.csv")),
                weather: Some(ex.join("weather-cases.ohlwc")),
                point_budget: 1000,
                corridor: 60.0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap(),
    )
}
