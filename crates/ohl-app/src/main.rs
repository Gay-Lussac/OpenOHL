// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-design` — OHL-Design, the line application of OpenOHL: sag-tension,
//! clearances and line layout.
//!
//! ```bash
//! ohl-design examples/synthetic-line/synthetic-line.ohl.json \
//!     --terrain examples/synthetic-line/synthetic-survey.csv \
//!     --weather examples/synthetic-line/weather-cases.ohlwc
//! ```

use std::path::PathBuf;

use clap::Parser;
use eframe::egui;

mod alignment_tools;
mod annotations;
mod app;
mod area;
mod backgrounds;
mod bom;
mod branch_ticks;
mod building_fields;
mod calc_level;
mod case_groups;
mod case_ticks;
mod check_ground;
mod check_help;
mod check_library;
mod check_ui;
mod chunks;
mod circuit_join;
mod class_colors;
mod clearance;
mod clearance_zones;
mod clipping_offsets;
mod cloud_choice;
mod cloud_counts;
mod cloud_reload;
mod cloud_watch;
mod codes;
mod color_tool;
mod connect;
mod context_tiles;
mod contours;
mod controls;
mod crs;
mod default_cases;
mod dockable;
mod drawings;
mod edit;
mod editors;
mod electric_field;
mod equipment_bill;
mod export_form;
mod field_common;
mod field_envelope;
mod field_ground;
mod field_help;
mod field_limit;
mod field_overlay;
mod field_preset;
mod field_results;
mod field_saved;
mod field_systems;
mod field_unsolved;
mod files;
mod first_routes;
mod follow;
mod found_points;
mod foundation_bill;
mod foundations_under;
mod frame_work;
mod galloping;
mod ground_below;
mod ground_lines;
mod guides;
mod handles;
mod height_model;
mod height_view;
mod help;
mod ice_shedding;
mod icons;
mod import_into;
mod in_place;
mod internal_clearances;
mod job;
mod join_routes;
mod joined_copy;
mod jumper_defaults;
mod kept;
mod left_behind;
mod library;
mod library_copies;
mod lidar_clean;
mod lidar_edit;
mod lidar_window;
mod lightning;
mod line_cases_window;
mod line_foundations;
mod line_parameters;
mod line_status;
mod link_tool;
mod load_case_form;
mod load_case_sets;
mod loads;
mod loads_plan;
mod loads_shared;
mod local_solve;
mod lod;
mod lost_entries;
mod magnetic_field;
mod measure;
mod memory_limit;
mod menu;
mod merge_cases;
mod merge_conflicts;
mod merge_describe;
mod merge_plan;
mod model;
mod model_files;
mod named_files;
mod network_branches;
mod network_offline;
mod network_window;
mod next_steps;
mod notices;
mod object_list;
mod octree;
mod off_thread;
mod offline_copy;
mod offline_neighbours;
mod own_case;
mod own_types;
mod parts_bill;
mod perf;
mod phase_distance;
mod pick_list;
mod placed_editor;
mod placed_strings;
mod placement;
mod plan;
mod plan_net;
mod plans_window;
mod plugin_help;
mod plugins;
mod preset_cases;
mod preset_edits;
mod preview3d;
mod profile;
mod profile_cut;
mod project_lines;
mod properties;
mod pylon_builder;
mod python;
mod remote;
mod replace;
mod reports;
mod requirement_ui;
mod result_case;
mod result_rows;
mod revision;
mod route_parameters;
mod rows_in_view;
mod rule_editor;
mod rule_table;
mod run_on;
mod run_points;
mod safety_volume;
mod sag_limits;
mod sagging_panel;
mod scene;
mod selection;
mod server_ground;
mod server_tiles;
mod sheet_annotate;
mod sheet_ui;
mod sign_in;
mod span_join;
mod span_pick;
mod span_tool;
mod spot;
mod staking;
mod stand_on_many;
mod stands_on;
mod starter;
mod station_place;
mod stations;
mod string_builder;
mod string_checks;
mod string_drag;
mod string_entries;
mod string_library_window;
mod stringing_chart;
mod structure_app;
mod structure_desk;
mod structure_groups;
mod structure_picker;
mod structure_reference;
mod style;
mod surfaces;
mod survey_io;
mod survey_points;
mod survey_shown;
mod tables;
mod thermal;
mod tick_list;
mod tool_ui;
mod tools;
mod type_index;
mod type_workspace;
mod vegetation;
mod vegetation_run;
mod vegetation_sites;
mod versions;
mod versions_routes;
mod view3d;
mod view_solves;
mod wire_curves;
mod wire_models;
mod wire_style;
mod wire_tensions;
mod wirefit;
mod worked_part;
mod working_on;
mod working_tree;
mod xsection;

/// The application's name, as the window title shows it.
pub const APP_NAME: &str = "OHL-Design";

/// Where the settings, the recent files and the user's plugins are kept
/// (eframe's storage id, its data folder): the name from before OpenOHL,
/// kept so that nothing is lost. The structure application reads the
/// plugins there too.
pub const STORAGE_ID: &str = ohl_plugins::STORAGE_ID; // storage id: kept

/// The cores OHL-Design leaves free of the work it splits over every core
/// (`ohl_core::parallel`), for its window's thread: with every core taken,
/// a frame waited for one (decision of 2026-12-21).
pub const CORES_LEFT_FREE: usize = 2;

#[cfg(test)]
mod area_tests;
#[cfg(test)]
mod bench;
#[cfg(test)]
mod check_footer_tests;
#[cfg(test)]
mod cloud_counts_tests;
#[cfg(test)]
mod country_bench;
#[cfg(test)]
mod country_checks_bench;
#[cfg(test)]
mod country_photos_bench;
#[cfg(test)]
mod country_sky_bench;
#[cfg(test)]
mod country_solve_bench;
#[cfg(test)]
mod glyph_tests;
#[cfg(test)]
mod ground_lines_tests;
#[cfg(test)]
mod handle_tests;
#[cfg(test)]
mod import_waits_tests;
#[cfg(test)]
mod lidar_tests;
#[cfg(test)]
mod lidar_window_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod member_tests;
#[cfg(test)]
mod memory_limit_tests;
#[cfg(test)]
mod plan_background_tests;
#[cfg(test)]
mod revision_tests;
#[cfg(test)]
mod rule_editor_tests;
#[cfg(test)]
mod run_points_tests;
#[cfg(test)]
mod safety_volume_tests;
#[cfg(test)]
mod stands_on_tests;
#[cfg(test)]
mod string_drag_tests;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ux_tests;
#[cfg(test)]
mod vegetation_tests;
mod wire_colours;
#[cfg(test)]
mod xsection_tests;

/// OHL-Design, the line application of OpenOHL — view and edit a line
/// model in 3D, plan and profile.
#[derive(Parser)]
#[command(name = "ohl-design", version = crate::structure_app::VERSION)]
struct Args {
    /// Line file (.ohl.json) or project file (.ohl); none: the start page
    /// (File › New project, Open).
    file: Option<PathBuf>,
    /// Wire library (file or directory); default: *.ohlw next to the file,
    /// else libraries/cables.
    #[arg(long)]
    library: Option<PathBuf>,
    /// Pylon files directory; default: Structures/ next to the file.
    #[arg(long)]
    structures: Option<PathBuf>,
    /// Insulator library directory.
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Weather case file (.ohlwc); default: still air at 15 °C.
    #[arg(long)]
    weather: Option<PathBuf>,
    /// Survey points for the ground (CSV / XYZ).
    #[arg(long)]
    terrain: Option<PathBuf>,
    /// Point cloud in a project file (FILE.ohl or FILE.ohl#name) or a COPC
    /// file (FILE.copc.laz); default:
    /// the project's own.
    #[arg(long)]
    pointcloud: Option<String>,
    /// Most LiDAR points shown.
    #[arg(long, default_value_t = 2_000_000)]
    points: usize,
    /// Half width of the LiDAR corridor around the spans, m.
    #[arg(long, default_value_t = 60.0)]
    corridor: f64,
    /// User editing the project (default: the login name).
    #[arg(long)]
    user: Option<String>,
    /// Clearance rules (.ohlr) for the Clearances window; default: the only
    /// .ohlr next to the file.
    #[arg(long)]
    rules: Option<PathBuf>,
    /// Load cases (.ohllc) for the structure loads; default: the
    /// project's own, else the first .ohllc next to the file.
    #[arg(long)]
    load_cases: Option<PathBuf>,
    /// LiDAR class scheme (.ohlc: class names, roles, display colours)
    /// used instead of the point cloud's own.
    #[arg(long)]
    class_scheme: Option<PathBuf>,
    /// Instead of opening a window: load, render the 3D view to this PNG
    /// file and exit (checks, documentation).
    #[arg(long)]
    screenshot: Option<PathBuf>,
    /// Navigation scheme of the 3D view: orbit, minecraft or cad (default: the
    /// one used last).
    #[arg(long)]
    controls: Option<String>,
    /// With --screenshot: look at this structure's first attachment.
    #[arg(long)]
    focus: Option<String>,
    /// With --focus: from this distance, m.
    #[arg(long, default_value_t = 250.0)]
    distance: f64,
}

fn main() -> std::process::ExitCode {
    // Warnings (e.g. a cursor lock refused by the system) and `RUST_LOG`
    // to the terminal.
    env_logger::Builder::from_env(
        env_logger::Env::default()
            .default_filter_or("info,wgpu=warn,naga=warn,eframe=warn,egui_wgpu=warn"),
    )
    .init();
    let args = Args::parse();
    ohl_core::parallel::leave_free(CORES_LEFT_FREE);
    // The system fonts for sheet images, read once in the background (a
    // second or so) so the first sheet preview does not wait for them.
    ohl_drawing::png::load_fonts_in_background();
    let open = args.file.is_some();
    let sources = model::Sources {
        file: args.file.unwrap_or_default(),
        library: args.library,
        structures: args.structures,
        insulators: args.insulators,
        weather: args.weather,
        terrain: args.terrain,
        pointcloud: args.pointcloud,
        cloud: None,
        point_budget: args.points,
        corridor: args.corridor,
        user: args.user,
        rules: args.rules,
        load_cases: args.load_cases,
        view: None,
        class_scheme: args.class_scheme,
        parts: None,
        first_routes: false,
        ground_later: None,
        streamed_above: None,
        joined: false,
        ground_of_view: false,
    };
    library_copies::remove_at_close();
    if let Some(path) = args.screenshot {
        if !open {
            eprintln!("error: --screenshot needs a file");
            return std::process::ExitCode::FAILURE;
        }
        let shot = screenshot(sources, &path, args.focus.as_deref(), args.distance);
        library_copies::closed(&model::libraries_root());
        return match shot {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                std::process::ExitCode::FAILURE
            }
        };
    }
    let chosen = match &args.controls {
        Some(name) => match controls::Controls::by_name(name) {
            Some(c) => Some(c),
            None => {
                eprintln!("error: --controls {name}: use orbit, minecraft or cad");
                return std::process::ExitCode::FAILURE;
            }
        },
        None => None,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1500.0, 950.0])
            .with_icon(icons::window_icon()),
        wgpu_options: ohl_ui::graphics::options(),
        ..Default::default()
    };
    // The jumpers' cut lengths of earlier runs (written by `App::save`).
    ohl_io::cut_file::begin(None);
    // The grounds triangulated from LiDAR by earlier runs.
    ohl_io::ground_file::begin(None);
    let result = eframe::run_native(
        STORAGE_ID,
        options,
        Box::new(move |cc| {
            let rs = cc.wgpu_render_state.clone();
            let mut app = app::App::empty(sources.clone(), rs);
            if let Some(st) = cc.storage {
                app.recent = files::Recent::load(st);
                app.view_prefs = model::ViewPrefsStore::load(st);
                app.palette = color_tool::Palette::load(st);
                named_files::load(st);
                app.ahead_alone = st
                    .get_string("ahead-alone")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0.0);
                backgrounds::set_converter(&st.get_string("ecw-converter").unwrap_or_default());
                app.default_class_scheme = st
                    .get_string("class-scheme")
                    .filter(|s| !s.is_empty())
                    .map(std::path::PathBuf::from);
            }
            if open {
                app.start(sources, &cc.egui_ctx);
            }
            // Given, else the one used last, else the default.
            app.controls = chosen
                .or_else(|| cc.storage.and_then(controls::Controls::load))
                .unwrap_or_default();
            log::info!("controls: {}", app.controls.name);
            if let Some(st) = cc.storage {
                memory_limit::load(st);
                server_tiles::load(st);
                calc_level::load(st);
            }
            if let Some(s) = cc.storage.and_then(selection::Snaps::load) {
                app.snaps = s;
            }
            if let Some(h) = cc.storage.and_then(tools::Hotbar::load) {
                app.hotbar = h;
            }
            if let Some(st) = cc.storage {
                app.lod = lod::LodSettings::load(st);
                height_model::load(st);
            }
            if let Some(q) = cc.storage.and_then(menu::QuickBar::load) {
                app.quickbar = q;
            }
            app.plugins = plugins::Plugins::load(cc.storage, plugins::Plugins::default_user_dir());
            // The design codes bundled as plugins (SIA 263:2013, 2026-11-18): one
            // that does not load is an error at start, never another code in
            // its place.
            if let Err(e) = ohl_loads::check_bundled_plugins() {
                log::error!("{e}");
                app.notices.observe(&Some((e, true)), 0.0);
            }
            app.ui_scale = style::load_scale(cc.storage);
            ohl_ui::snap_marker::Settings::load(cc.storage, app::SNAP_MARKER_KEY).set(&cc.egui_ctx);
            if let Some(st) = cc.storage {
                app.layer_groups = scene::LayerGroups::load(st);
            }
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Loads the model and writes the 3D view (all layers but other cases) as
/// a PNG.
fn screenshot(
    sources: model::Sources,
    path: &std::path::Path,
    focus: Option<&str>,
    distance: f64,
) -> Result<(), String> {
    let model = model::load(sources, &|m| eprintln!("{m}"))?;
    let sel = selection::Selection::None;
    let scenes: Vec<ohl_render::Scene> = scene::Layer::ALL
        .into_iter()
        .filter(|l| *l != scene::Layer::OtherCases)
        .map(|l| scene::layer(&model, l, 0, &sel))
        .collect();
    let bounds = scene::layer(&model, scene::Layer::Structures, 0, &sel)
        .bounds()
        .or_else(|| scenes.iter().find_map(|s| s.bounds()))
        .ok_or("nothing to show")?;
    let mut camera = ohl_render::Camera::fit(&bounds);
    if let Some(id) = focus {
        // Its first wire point (where the wires are).
        let s = model
            .line
            .structure(id)
            .ok_or_else(|| format!("no structure {id}"))?;
        camera.target = s.wires.first().map_or(s.position, |w| w.position);
        camera.distance = distance;
        camera.pitch = 20f64.to_radians();
    }
    let refs: Vec<&ohl_render::Scene> = scenes.iter().collect();
    let (w, h) = (1600, 1000);
    let rgba = ohl_render::render_rgba(&refs, &camera, w, h)?;
    write_png(path, w, h, &rgba)?;
    eprintln!("wrote {}", path.display());
    Ok(())
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    #[cfg(test)]
    written_by_one_test(path);
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(rgba))
        .map_err(|e| e.to_string())
}

/// Panics where another test wrote the picture `path` before: the tests of
/// one run save their pictures in one folder (`OHL_RENDER_PNG`), and each
/// picture of the user guide is drawn by one test alone. (The tests run
/// one by one share a thread, so it is not seen then.)
#[cfg(test)]
fn written_by_one_test(path: &std::path::Path) {
    use std::collections::HashMap;
    use std::sync::{Mutex, PoisonError};
    static BY: Mutex<Option<HashMap<std::path::PathBuf, String>>> = Mutex::new(None);
    let test = std::thread::current().name().unwrap_or("?").to_owned();
    let first = BY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default()
        .entry(path.to_path_buf())
        .or_insert_with(|| test.clone())
        .clone();
    assert_eq!(
        first,
        test,
        "two tests save the picture {}: give each its own name",
        path.display()
    );
}
