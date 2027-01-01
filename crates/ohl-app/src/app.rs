// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The application: loads a model in the background, then shows it in
//! dockable views that share the weather case and the selection.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use eframe::egui_wgpu;
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};

use crate::model::{self, Model, Sources};
use crate::plan::PlanView;
use crate::profile::ProfileView;
use crate::scene::Layer;
use crate::selection::Selection;
use crate::view3d::View3d;

pub(crate) mod clearance_panel;
mod click_ground;
mod drafting;
mod edits;
mod link_windows;
mod menu_bar;
mod object_windows;
mod settings_windows;
mod station;
pub(crate) mod stop_hosting;
mod structure_edit;
mod tool_use;
mod viewer;
pub(crate) mod windows;
pub(crate) use clearance_panel::*;
pub(crate) use edits::*;
use menu_bar::*;
#[cfg(test)]
pub use object_windows::ANGLES_HELP;
pub(crate) use object_windows::*;
pub(crate) use settings_windows::*;
pub(crate) use viewer::*;

/// Where the snap marker's settings are kept between runs
/// ([`ohl_ui::snap_marker::Settings::save`]).
pub const SNAP_MARKER_KEY: &str = "snap-marker";
pub(crate) use windows::*;

/// The pages (tabs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    /// 3D view.
    View3d,
    /// Plan view.
    Plan,
    /// Profile view.
    Profile,
    /// Properties of the selection.
    Properties,
    /// Layers, weather cases, load log.
    Model,
    /// A library editor.
    Library(crate::library::LibraryKind),
    /// A table of the line.
    Table(crate::tables::TableKind),
    /// The level-of-detail table of the 3D view.
    Lod,
    /// The Python console.
    Python,
    /// Who works on the project (server mode).
    People,
    /// What each role may do.
    Roles,
    /// A structure without a type in the pylon editor.
    StructureEditor,
    /// What the line still needs, each step a link ([`crate::next_steps`]).
    NextSteps,
    /// A tool window docked as a panel ([`crate::dockable`]).
    Tool(crate::dockable::Panel),
    /// A cross-section view, by its number ([`crate::xsection`]).
    CrossSection(u32),
}

/// Where a tab's context menu moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// With the pages on the left (Model, Next steps).
    Left,
    /// With Properties, on the right.
    Right,
    /// A window of its own (still a page: dragged back in).
    Window,
}

impl Tab {
    /// The pages of the View menu (library pages: the Libraries menu).
    pub const VIEWS: [Tab; 9] = [
        Tab::NextSteps,
        Tab::View3d,
        Tab::Plan,
        Tab::Profile,
        Tab::Properties,
        Tab::Model,
        Tab::Lod,
        Tab::People,
        Tab::Roles,
    ];

    /// A page for looking into the program (the model's numbers, the
    /// level of detail): View › Pages › Advanced.
    pub fn advanced(self) -> bool {
        matches!(self, Tab::Model | Tab::Lod)
    }

    /// Title on its tab.
    pub fn title(self) -> &'static str {
        match self {
            Tab::View3d => "3D",
            Tab::Plan => "Plan",
            Tab::Profile => "Profile",
            Tab::Properties => "Properties",
            Tab::Model => "Model",
            Tab::Library(k) => k.title(),
            Tab::Table(k) => k.title(),
            Tab::Lod => "Level of detail",
            Tab::Python => "Python console",
            Tab::People => "People",
            Tab::Roles => "Roles",
            Tab::StructureEditor => "Structure editor",
            Tab::NextSteps => "Next steps",
            Tab::Tool(p) => p.name(),
            Tab::CrossSection(_) => "Cross-section",
        }
    }
}

enum Message {
    Progress(String),
    Done(Result<Box<Model>, String>),
}

/// The "Move structure" window: the structure, where it was, where it is
/// being moved (previewed live), whether its base stays on the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct MoveDialog {
    /// Structure.
    pub id: String,
    /// Its position when the window opened.
    pub start: [f64; 3],
    /// The position typed.
    pub position: [f64; 3],
    /// The base follows the ground (z from the ground at E, N).
    pub on_ground: bool,
    /// The position shown (previewed) now.
    pub shown: [f64; 3],
}

/// A plugin window asked for from the menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginRequest {
    /// File › Plugins › Plugin manager.
    Manager,
    /// File › Import into the line.
    Import,
    /// File › Export.
    Export,
}

/// The check whose clearance violations the views draw (dimmed while it
/// is out of date, [`crate::revision::frame`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarksFrom {
    /// The Clearances window.
    Clearances,
    /// A vertical or radial clearance window.
    Zone(ohl_clearance::Measure),
    /// The wire tension check (its spans above the allowed tension, else
    /// the worst, at their most tensioned support).
    Tensions,
    /// The string check (its strings beyond a limit, else the worst, at
    /// their wire points).
    Strings,
    /// The internal clearances (the parts too near, else the nearest).
    Internal,
    /// Thermal rating › Clearance (the clearances failing just above the
    /// limits, or those at the current).
    Thermal,
}

/// What is shown once the model is loaded.
pub struct Ready {
    /// The model.
    pub model: Model,
    /// Weather case shown.
    pub case: usize,
    /// Selected object.
    pub selection: Selection,
    /// What can be clicked.
    pub snaps: crate::selection::Snaps,
    /// Visible 3D layers.
    pub visible: HashSet<Layer>,
    /// 3D view.
    pub view3d: View3d,
    /// What the views showed of the wires in the last frame
    /// ([`crate::view_solves`]).
    pub views: crate::view_solves::Views,
    /// When they rested, and what the model was told.
    pub look: crate::view_solves::Look,
    /// Plan view.
    pub plan: PlanView,
    /// Profile view.
    pub profile: ProfileView,
    /// The cross-section views open and the window making one
    /// ([`crate::xsection`]).
    pub xsections: crate::xsection::CrossSections,
    /// The "Go to structure" window, when open: the structure chosen.
    pub goto: Option<String>,
    /// Its search: a structure's number, type or route, typed
    /// (decided 2026-12-11: projects too big for the list alone).
    pub goto_search: String,
    /// What the last edit did (or why it was not done: `true`).
    pub status: Option<(String, bool)>,
    /// A deletion waiting for its confirmation: what it takes with it, one
    /// for each object deleted that takes others, and the deletion
    /// confirmed.
    pub confirm: Option<(Vec<ohl_session::Impact>, crate::edit::Action)>,
    /// The editor window open (structure, string, section).
    pub editor: Option<crate::editors::Form>,
    /// String wire: the strings clicked so far.
    pub chain: Vec<ohl_line::SectionPoint>,
    /// String wire: the section whose points are picked again.
    pub restring: Option<String>,
    /// New alignment: the points clicked so far.
    pub new_alignment: Vec<ohl_line::AlignmentPoint>,
    /// The points laid out are the Edit alignment tool's: the first is a
    /// point of the alignment changed.
    pub reroute: bool,
    /// The coordinates of a point placed where nothing was to snap to.
    pub coord_dialog: Option<crate::alignment_tools::CoordDialog>,
    /// The ground under that point being made, for its height.
    coord_ground: Option<crate::app::tool_use::HeightMade>,
    /// New alignment (Enter): the route(s) it belongs to.
    pub route_choice: Option<crate::alignment_tools::RouteChoice>,
    /// A project with no route yet: its first steps (the route's name and
    /// description typed), then its first alignment.
    pub first_steps: Option<(String, String)>,
    /// Section editor: the other sections of its circuit the change also
    /// sets, shown on Apply; a second Apply with the same list applies.
    pub circuit_warned: Option<Vec<crate::editors::CircuitMate>>,
    /// The structure window's preview (its camera, its image).
    pub structure_preview: crate::preview3d::Preview,
    /// The structure picker, open for the structure window.
    pub structure_picker: Option<crate::structure_picker::Picker>,
    /// The structure pickers' preview (its camera, its image).
    pub picker_preview: crate::preview3d::Preview,
    /// The window of the angles around structures (the angle ahead being
    /// typed), when open.
    pub angles_window: Option<f64>,
    /// Tools: the hotbar (the active tool says what a click does).
    pub hotbar: crate::tools::Hotbar,
    /// Properties' "Solve all": every weather case solved in the
    /// background, not only those shown (until all are in).
    pub solve_all: bool,
    /// The menu a right-click in a view opened on what it selected
    /// ([`ContextMenu`]).
    pub context_menu: Option<ContextMenu>,
    /// The 3D view held the mouse (first person) when the frame began:
    /// its Escape frees the mouse, it does not drop the tool.
    pub captured_before: bool,
    /// When the frame began, Escape had something else to give up (a
    /// window, a step of a tool, a menu): it does not drop the tool.
    pub escape_busy: bool,
    /// The inventory window is open.
    pub inventory: bool,
    /// The "Move structure" window, when open.
    pub move_dialog: Option<MoveDialog>,
    /// The Place by station window, when open ([`crate::station_place`]).
    pub station: Option<crate::station_place::StationWindow>,
    /// What it would place as last drawn, and what that was made from
    /// (made again only when that changes).
    station_drawn: Option<(u64, crate::span_tool::Ghost)>,
    /// What the Place by station window would join (O27.2), kept while
    /// the window and the line are as they were.
    station_joining: Option<(u64, std::sync::Arc<crate::station_place::Joining>)>,
    /// Turns wheel events into hotbar steps.
    wheel: crate::tools::WheelSteps,
    /// Where tool windows open (the crosshair, or the mouse).
    pub popup_at: egui::Pos2,
    /// Counts the windows opened: a new one opens at `popup_at` again.
    popup_serial: u64,
    /// A tool window is open.
    popup_open: bool,
    /// A page or the structure screen opened from a tool in the 3D view:
    /// a captured mouse is freed in the next frame ([`popups`]).
    release_mouse: bool,
    /// Replace structure: the picker or the mapping window, when open.
    pub replace: Option<crate::replace::Replace>,
    /// The Delete tool on an alignment point on several alignments: the
    /// point and its alignments, ticked to take it off.
    pub point_delete: Option<(String, Vec<(String, bool)>)>,
    /// A deletion of a spread, or of a point a spread ends on, waiting
    /// for the choice of what goes with it.
    pub spread_delete: Option<SpreadDelete>,
    /// The strings are being taken into the library (its own command must
    /// not start it again).
    cataloguing: bool,
    /// The frame a tool window opened in (every pass of it: egui may
    /// discard a first one) ...
    popup_opened: Option<u64>,
    /// ... and this pass is in it: the window is put at `popup_at` (not
    /// where a window of the same id was in an earlier run).
    popup_fresh: bool,
    /// Where the last tool window was opened, before it was moved onto the
    /// screen.
    popup_from: egui::Pos2,
    /// The tool window moved back onto the screen in this frame.
    popup_moved: Option<&'static str>,

    /// A position being typed in the properties: (structure, position).
    pub edit_position: Option<(String, [f64; 3])>,
    /// Clearance checks.
    pub clearances: crate::clearance::Clearances,
    /// A rule file to add whose name is taken: asked first.
    pub rule_file_taken: Option<Box<ohl_ui::name_taken::Waiting>>,
    /// Library editor pages opened.
    pub libraries:
        std::collections::BTreeMap<crate::library::LibraryKind, crate::library::LibraryPage>,
    /// The "Display weather cases" window, when open: a tick per case.
    pub display_window: Option<DisplayWindow>,
    /// A window of the Versions menu, when open.
    pub lines_window: Option<crate::project_lines::LinesWindow>,
    /// Versions › Working on…: the branch and the routes worked on.
    pub working_on: Option<crate::working_on::WorkingOn>,
    /// Versions › History › By branch (the working tree).
    pub working_tree: crate::working_tree::TreeWindow,
    /// The "Survey data display options" window, when open: its changes
    /// (applied with its Apply button).
    pub survey_window: Option<SurveyDraft>,
    /// Dragging over its classes: the state they all get (shown).
    pub survey_paint: Option<bool>,
    /// The Import LAS/LAZ window.
    pub survey_import: Option<crate::survey_io::ImportDialog>,
    /// The Export LAS/LAZ window.
    pub survey_export: Option<crate::survey_io::ExportDialog>,
    /// An import or export running.
    pub survey_job: Option<crate::survey_io::Job>,
    /// Plans & sheets › Profile sheets: the window and the export running.
    pub drawings: crate::drawings::Drawings,
    /// Open the project again (after an import).
    pub reopen: bool,
    /// The plugin manager or a format window asked for (from the menus).
    pub plugin_request: Option<PluginRequest>,
    /// The Python console's page.
    pub console: crate::python::Console,
    /// Versions › Operation log is open.
    pub history_open: bool,
    /// Versions › Revisions, tags and reviews (also Commit and Changes
    /// since the last commit): revisions, lines, tags, merges, reviews.
    pub versions: crate::versions::VersionsWindow,
    /// The line worked on and its uncommitted changes, as last counted
    /// (the Versions menu's first line, the status bar).
    pub line_status: crate::line_status::LineStatus,
    /// Versions › Offline copy › Import bundle, when open.
    pub bundle_import: Option<Box<crate::offline_copy::ImportWindow>>,
    /// Versions › Offline copy › a network's offline working set, when
    /// open (2026-11-21).
    pub network_offline: Option<Box<crate::network_offline::OfflineWindow>>,
    /// Checks › Structure loads.
    pub loads: crate::loads::LoadsPage,
    /// Checks › Thermal rating.
    pub thermal: crate::thermal::ThermalWindow,
    /// Plans & sheets › Bill of materials › Cables.
    pub bom: crate::bom::BomWindow,
    /// Plans & sheets › Bill of materials › Parts (roadmap O31).
    pub parts: crate::parts_bill::PartsWindow,
    /// Project › Structures › Staking table… (2026-11-14).
    pub staking: crate::staking::StakingWindow,
    /// Project › Structures › Spot structures.
    pub spot: crate::spot::SpotWindow,
    /// Project › Sections › Stringing chart… (roadmap O30.1).
    pub stringing_chart: crate::stringing_chart::StringingChartWindow,
    /// Project › Sections › Clipping offsets of a pull… (roadmap O30.2).
    pub clipping_offsets: crate::clipping_offsets::ClippingOffsetsWindow,
    /// Plans & sheets › Reports… (roadmap O34).
    pub reports: crate::reports::ReportsWindow,
    /// Project › Structures › String builder (2026-10-31).
    pub string_builder: crate::string_builder::StringBuilder,
    /// Edit › Tools › New pylon from a template…, when open.
    pub pylon_builder: Option<crate::pylon_builder::PylonBuilder>,
    /// Checks › Galloping ellipses.
    pub galloping: crate::galloping::GallopingWindow,
    /// Checks › Wire tensions (2026-10-22).
    pub wire_tensions: crate::wire_tensions::WireTensionsWindow,
    /// A section's **Sag to these limits…** and the Sections table's
    /// **Sag to the limits…** (roadmap O22 item 3).
    pub sag_limits: crate::sag_limits::SagToLimitsWindow,
    /// Checks › Electrical › Lightning shielding (2026-10-31).
    pub lightning: crate::lightning::LightningWindow,
    /// Checks › Analyses › Ice shedding (2026-11-02, roadmap O13).
    pub ice_shedding: crate::ice_shedding::IceSheddingWindow,
    /// Checks › Electrical › Buildings (fields) (2026-11-02).
    pub building_fields: crate::building_fields::BuildingFieldsWindow,
    /// Checks › Electrical › Line parameters (2026-10-27).
    pub line_parameters: crate::line_parameters::LineParametersWindow,
    /// Checks › Electrical › Magnetic field (2026-10-27).
    pub magnetic_field: crate::magnetic_field::MagneticFieldWindow,
    /// Checks › Electrical › Electric field (2026-10-29).
    pub electric_field: crate::electric_field::ElectricFieldWindow,
    /// Checks › String checks….
    pub string_checks: crate::string_checks::StringChecksWindow,
    /// Checks › Internal clearances….
    pub internal_clearances: crate::internal_clearances::InternalClearancesWindow,
    /// Plans & sheets › Route plan, Situation plans, Phase plan, Plan set:
    /// each its own window.
    pub plans: crate::plans_window::PlanWindows,
    /// Project › Criteria › Weather case groups….
    pub case_groups: crate::case_groups::GroupsWindow,
    /// The measuring tools: picks, the point under the cursor, the
    /// measurements made (Edit › Tools › Measure).
    pub measuring: crate::measure::Measuring,
    /// The kept measurement or note under the last tool click (its
    /// annotation's id): the Edit tool opens it.
    pub clicked_annotation: Option<String>,
    /// What a view found under the cursor while a measuring tool is held
    /// (the last frame's), taken each frame.
    pub measure_hover: Option<crate::selection::Use>,
    /// A tool's click waiting for its ground to be made.
    click_waits: Option<click_ground::Waiting>,
    /// What is said of the click being used, on no ground
    /// ([`click_ground`]).
    no_ground_said: Option<String>,
    /// Checks › Distance between conductors (LeV).
    pub phase_distance: crate::phase_distance::PhaseDistanceWindow,
    /// The distance between conductors under unequal wind (the same
    /// window, its own check).
    pub unequal_wind: crate::phase_distance::PhaseDistanceWindow,
    /// Checks › Performed checks: the library of saved reports.
    pub check_library: crate::check_library::CheckLibraryWindow,
    /// Checks › Vegetation.
    pub vegetation: crate::vegetation::VegetationWindow,
    /// Checks › Safety volumes.
    pub safety_volume: crate::safety_volume::SafetyVolumeWindow,
    /// Checks › As-built wires.
    pub wirefit: crate::wirefit::WireFitWindow,
    /// The ground built again from the LiDAR ground classes after their
    /// points changed ([`crate::lidar_edit::frame`]).
    pub lidar_ground: crate::job::Job<crate::lidar_edit::GroundMade>,
    /// The routes the ground's pieces are there for, and the pieces that
    /// could not be made by then ([`crate::lidar_edit::frame`]).
    pub lidar_ground_for: crate::lidar_edit::GroundFor,
    /// The point cloud read again after a LiDAR import
    /// ([`crate::cloud_reload`]).
    pub cloud_reload: crate::job::Job<crate::cloud_reload::Read>,
    /// The points per class of a large cloud, read after the opening
    /// ([`crate::cloud_counts`]).
    pub cloud_counts: crate::cloud_counts::Reading,
    /// Imports by another program looked for ([`crate::cloud_watch`]).
    pub cloud_watch: crate::cloud_watch::Watch,
    /// The check whose clearance violations the views draw.
    pub marks_from: MarksFrom,
    /// The Clearances window's violations drawn (the window open with a
    /// report); `None` before the first frame.
    pub clearances_drawn: Option<bool>,
    /// The ground is to be built again from the LiDAR ground classes
    /// (their points changed).
    pub lidar_ground_again: bool,
    /// An action on many LiDAR points applied in the background, with
    /// its progress and Stop ([`crate::lidar_edit::PointsRun`], O41).
    pub points_run: Option<crate::lidar_edit::PointsRun>,
    /// The LiDAR editing window (O41 phase 2): open, or its first area's
    /// corners being clicked before Enter opens it
    /// ([`crate::lidar_window::LidarWindow::open`]).
    pub lidar_window: Option<crate::lidar_window::LidarWindow>,
    /// The tool Edit LiDAR points was held last frame (taking it says on
    /// the status line what to do; it opens nothing, the camera stays).
    pub lidar_tool_was: bool,
    /// With no ground: what the ground was last built from the LiDAR for
    /// (the ground points' revision, the ground classes; none while there
    /// is a ground). With no ground (the active surface deleted, the
    /// class scheme changed) it is built once for each
    /// ([`crate::lidar_edit::frame`]).
    pub lidar_ground_tried: Option<(u64, Vec<u8>)>,
    /// Checks › Ground clearances › Vertical clearances.
    pub vertical_clearances: crate::clearance_zones::ZoneWindow,
    /// Checks › Ground clearances › Radial clearances.
    pub radial_clearances: crate::clearance_zones::ZoneWindow,
    /// Project › Terrain › Terrain surfaces (TIN).
    pub surfaces: crate::surfaces::SurfacesWindow,
    /// Project › Terrain › Survey data › Class colours, when open.
    pub class_window: Option<crate::class_colors::ClassWindow>,
    /// Project › Terrain › Survey points (O37), when open.
    pub survey_points: Option<crate::survey_points::SurveyPointsWindow>,
    /// Project › Terrain › Contour lines (O37 part 2), when open.
    pub contours_window: Option<crate::contours::ContoursWindow>,
    /// The contour lines' settings (this user's, for the session).
    pub contour_settings: crate::contours::Settings,
    /// The contour lines made for the plan.
    pub contours: crate::contours::Contours,
    /// Project › Terrain › Profile between two points (O37 part 2), when
    /// open.
    pub profile_window: Option<crate::profile_cut::ProfileWindow>,
    /// Help › Controls: the window of a view's controls, when open.
    pub controls_window: Option<ControlsPage>,
    /// Project › Criteria › Creep-Stretch, when open: the weather cases chosen.
    pub creep_stretch_window: Option<ohl_line::condition::CreepStretch>,
    /// Project › Structures › Load cases per group… (2026-11-15).
    pub structure_groups: crate::structure_groups::GroupsWindow,
    /// Project › Criteria › Merge duplicate weather cases….
    pub merge_cases: crate::merge_cases::MergeCasesWindow,
    /// Project › Criteria › Bimetallic conductor model, when open: the choice.
    pub bimetallic_window: Option<ohl_cables::BimetallicModel>,
    /// Project › Criteria › Parameters per route (O17, C3).
    pub route_parameters: crate::route_parameters::Window,
    /// Project › Criteria › Calculation options (a draft while open).
    pub solver_window: Option<ohl_line::SolverOptions>,
    /// The line's reference state of the structures: its solve, its
    /// deflected bodies ([`crate::structure_reference`]).
    pub structure_reference: crate::structure_reference::ReferenceTool,
    /// A jumper joining two different circuits, waiting for the user
    /// ([`crate::circuit_join`]).
    pub circuit_join: Option<crate::circuit_join::CircuitJoin>,
    /// Project › Criteria › Default values: the values being changed, and what the
    /// last export or import said (an error: true).
    pub defaults_window: Option<(ohl_line::Defaults, Option<(String, bool)>)>,
    /// Project › Terrain › Coordinate system: its windows and the reprojection.
    pub crs: crate::crs::Windows,
    /// Project › Terrain › Backgrounds: its windows and the import running.
    pub backgrounds: crate::backgrounds::Windows,
    /// The height model's windows (File › Import › Height model…).
    pub height: crate::height_model::State,
    /// A project to open next (a reprojected copy).
    pub open_project: Option<std::path::PathBuf>,
    /// Project › Criteria › Design code.
    pub design_code: crate::codes::DesignCodeWindow,
    /// Project › Structures › Load cases of every structure by a design
    /// code….
    pub line_cases: crate::line_cases_window::LineCasesWindow,
    pub line_foundations: crate::line_foundations::LineFoundations,
    /// The Clearances window's rule editor and its rule presets.
    pub rule_editor: crate::rule_editor::RuleEditor,
    /// Plugin manager › Presets…: a plugin's presets edited in the project.
    pub preset_editor: crate::preset_edits::PresetEditor,
    /// File › Import › Another project into this one.
    pub import_into: crate::import_into::ImportInto,
    /// File › Join routes from another project.
    pub join_routes: crate::join_routes::JoinWindow,
    /// Project › Sections › Wire colours from a plugin.
    pub wire_colours: crate::wire_colours::WireColours,
    /// Add jumper: the first string clicked.
    pub jumper_from: Option<ohl_line::SectionPoint>,
    /// Add jumper: the first end clicked when it is a tap (a clamp
    /// on a span point or a jumper point).
    pub jumper_tap: Option<ohl_line::Tap>,
    /// Add string: the first span point clicked (a spacer).
    pub spacer_from: Option<ohl_line::SpanPointRef>,
    /// Link tool: the attachment point chosen (structure, label), waiting
    /// for its joint ([`crate::link_tool`]).
    pub link_from: Option<(String, String)>,
    /// The Link or Move attachment point window (the point not on the
    /// joint: onto it or its position kept; a move: this structure or the
    /// type) — [`crate::link_tool::LinkWindow`].
    pub link_window: Option<crate::link_tool::LinkWindow>,
    /// Move attachment point: several points at the place clicked, one
    /// to choose.
    pub point_chooser: Option<crate::link_tool::PointChooser>,
    /// Add jumper: the helping strings clicked after it, in order
    /// (structure, wire point).
    pub jumper_via: Vec<(String, String)>,
    /// A page to bring to the front (with a table filter), from a tool.
    pub open_page: Option<(Tab, Option<String>)>,
    /// A structure without a type in the pylon editor.
    pub placed: Option<crate::placed_editor::PlacedEditor>,
    /// Put the project's strings in a library…: its preview window.
    pub string_library: Option<crate::string_library_window::Window>,
    /// Structure files open in the structure application (Edit), watched.
    pub structure_apps: crate::structure_app::StructureApps,
    /// The types' files the drawn bodies were made from, looked at
    /// ([`crate::model_files`]).
    pub model_files: crate::model_files::Watch,
    /// When the structure types there were last looked at, to let them go
    /// when they are many ([`crate::model::Model::let_types_go`]).
    pub types_looked: Option<std::time::Instant>,
    /// Why the working copies of the libraries could not be written, when
    /// last looked at ([`Ready::library_copies_frame`]).
    pub copies_failed: Option<String>,
    /// What other programs saved after the project was closed.
    pub left_behind: crate::left_behind::Offered,
    /// The model's weather cases when what is ticked last followed them
    /// ([`crate::case_ticks::follow`]).
    pub cases_followed: Vec<ohl_weather::WeatherCase>,
    /// A menu was open last frame.
    pub menu_open: bool,
    /// Table pages opened.
    pub tables: std::collections::BTreeMap<crate::tables::TableKind, crate::tables::TablePage>,
    /// The line had structures when the plan last fitted: the first ones
    /// of an empty line fit it again (the 3D view does the same).
    plan_on_line: bool,
    /// Pages moved with their tab's context menu, done after the frame.
    pub dock_moves: Vec<(Tab, Place)>,
    /// View › Lines on the ground beside the line: the lines of the
    /// weather case shown (kept per case).
    pub ground_lines: crate::ground_lines::GroundLines,
}

impl Ready {
    /// A model ready to show.
    pub fn new(model: Model) -> Self {
        let mut view3d = View3d::default();
        view3d.rebuild_all();
        let mut visible: HashSet<Layer> = Layer::ALL.into_iter().collect();
        visible.remove(&Layer::OtherCases);
        // Contour lines are made only when asked for (O37 part 2).
        visible.remove(&Layer::Contours);
        // The photos in the 3D view cost each frame a little (measured:
        // docs/development/performance.md): shown when asked for.
        visible.remove(&Layer::ServerGround);
        Self {
            case: 0,
            selection: Selection::None,
            snaps: crate::selection::Snaps::default(),
            visible,
            view3d,
            views: Default::default(),
            look: Default::default(),
            plan: PlanView::default(),
            profile: ProfileView::default(),
            xsections: crate::xsection::CrossSections::default(),
            goto: None,
            goto_search: String::new(),
            status: None,
            confirm: None,
            editor: None,
            chain: Vec::new(),
            restring: None,
            new_alignment: Vec::new(),
            reroute: false,
            circuit_warned: None,
            structure_preview: Default::default(),
            structure_picker: None,
            picker_preview: Default::default(),
            angles_window: None,
            hotbar: crate::tools::Hotbar::default(),
            solve_all: false,
            context_menu: None,
            captured_before: false,
            escape_busy: false,
            inventory: false,
            move_dialog: None,
            station: None,
            station_drawn: None,
            station_joining: None,
            wheel: Default::default(),
            popup_at: egui::pos2(400.0, 200.0),
            popup_serial: 0,
            popup_open: false,
            release_mouse: false,
            replace: None,
            point_delete: None,
            spread_delete: None,
            cataloguing: false,
            popup_opened: None,
            popup_fresh: false,
            popup_from: egui::pos2(400.0, 200.0),
            popup_moved: None,

            edit_position: None,
            libraries: Default::default(),
            tables: Default::default(),
            display_window: None,
            lines_window: None,
            working_on: None,
            working_tree: Default::default(),
            survey_window: None,
            survey_paint: None,
            survey_import: None,
            survey_export: None,
            survey_job: None,
            // The drawing settings kept in the project.
            drawings: crate::drawings::Drawings::loaded(&model),
            reopen: false,
            plugin_request: None,
            console: Default::default(),
            history_open: false,
            versions: Default::default(),
            line_status: Default::default(),
            bundle_import: None,
            network_offline: None,
            loads: Default::default(),
            thermal: Default::default(),
            bom: Default::default(),
            parts: Default::default(),
            staking: Default::default(),
            spot: Default::default(),
            stringing_chart: Default::default(),
            clipping_offsets: Default::default(),
            reports: Default::default(),
            string_builder: Default::default(),
            pylon_builder: None,
            galloping: Default::default(),
            wire_tensions: Default::default(),
            sag_limits: Default::default(),
            lightning: Default::default(),
            ice_shedding: Default::default(),
            building_fields: Default::default(),
            line_parameters: Default::default(),
            magnetic_field: Default::default(),
            electric_field: Default::default(),
            string_checks: Default::default(),
            internal_clearances: Default::default(),
            plans: Default::default(),
            measuring: Default::default(),
            case_groups: Default::default(),
            measure_hover: None,
            click_waits: None,
            no_ground_said: None,
            clicked_annotation: None,
            phase_distance: Default::default(),
            unequal_wind: crate::phase_distance::PhaseDistanceWindow::new(
                crate::phase_distance::Kind::UnequalWind,
            ),
            check_library: Default::default(),
            vegetation: Default::default(),
            safety_volume: Default::default(),
            wirefit: Default::default(),
            lidar_ground: Default::default(),
            lidar_ground_for: Default::default(),
            cloud_reload: Default::default(),
            cloud_counts: Default::default(),
            cloud_watch: Default::default(),
            lidar_ground_again: false,
            points_run: None,
            lidar_window: None,
            lidar_tool_was: false,
            marks_from: MarksFrom::Clearances,
            clearances_drawn: None,
            // Tried when the project was read.
            // (Not while it is left to be made after the opening.)
            lidar_ground_tried: (model.ground.is_none() && model.ground_wait.is_none()).then(
                || {
                    (
                        model.revisions.ground_points,
                        model.scheme.codes_with_role("ground"),
                    )
                },
            ),
            vertical_clearances: crate::clearance_zones::ZoneWindow::new(
                ohl_clearance::Measure::Vertical,
            ),
            radial_clearances: crate::clearance_zones::ZoneWindow::new(
                ohl_clearance::Measure::Radial,
            ),
            surfaces: Default::default(),
            class_window: None,
            survey_points: None,
            contours_window: None,
            contour_settings: Default::default(),
            contours: Default::default(),
            profile_window: None,
            controls_window: None,
            creep_stretch_window: None,
            structure_groups: Default::default(),
            merge_cases: Default::default(),
            bimetallic_window: None,
            route_parameters: Default::default(),
            solver_window: None,
            structure_reference: Default::default(),
            circuit_join: None,
            defaults_window: None,
            crs: Default::default(),
            backgrounds: Default::default(),
            height: Default::default(),
            open_project: None,
            design_code: Default::default(),
            line_cases: Default::default(),
            line_foundations: Default::default(),
            rule_editor: Default::default(),
            preset_editor: Default::default(),
            import_into: Default::default(),
            join_routes: Default::default(),
            wire_colours: Default::default(),
            jumper_from: None,
            spacer_from: None,
            link_from: None,
            link_window: None,
            point_chooser: None,
            jumper_tap: None,
            jumper_via: Vec::new(),
            open_page: None,
            placed: None,
            string_library: None,
            structure_apps: Default::default(),
            model_files: Default::default(),
            types_looked: None,
            copies_failed: None,
            left_behind: Default::default(),
            cases_followed: Vec::new(),
            ground_lines: Default::default(),
            coord_dialog: None,
            coord_ground: None,
            route_choice: None,
            // Step 1 of a new project: its route (then its alignment).
            first_steps: (model.line.routes.is_empty()
                && model.line.alignments.is_empty()
                && model.can_edit().is_ok())
            .then(|| ("route 1".to_owned(), String::new())),
            menu_open: false,
            plan_on_line: !model.line.structures.is_empty(),
            dock_moves: Vec::new(),
            rule_file_taken: None,
            clearances: crate::clearance::Clearances::new(&model, model.sources.rules.as_deref()),
            model,
        }
    }
}

/// The menu of a right-click in a view (OHL-Design UI review,
/// 2026-10-26): on the object the click selected — Properties, Edit…,
/// Delete…, Zoom to and the tools that apply to it —, in the profile also
/// Cross-section here.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextMenu {
    /// Where it opens (the click).
    pub at: egui::Pos2,
    /// What it acts on.
    pub target: Selection,
    /// A click in the profile: the alignment and station there.
    pub cut: Option<(String, f64)>,
    /// The frame it opened in (the click's release closes nothing).
    pub opened: u64,
}

enum State {
    /// No file open: the start page.
    Empty,
    Loading {
        rx: Receiver<Message>,
        progress: Vec<String>,
    },
    Ready(Box<Ready>),
    Failed(String),
    /// A structure type file opened on its own.
    Structure(Box<crate::structure_desk::StructureDesk>),
}

/// The OHL-Design application (the line application of OpenOHL).
pub struct App {
    sources: Sources,
    /// Navigation scheme to start with.
    pub controls: crate::controls::Controls,
    /// What can be clicked, to start with.
    pub snaps: crate::selection::Snaps,
    /// Hotbar to start with.
    pub hotbar: crate::tools::Hotbar,
    /// The quick bar under the menus.
    pub quickbar: crate::menu::QuickBar,
    /// Level of detail of the 3D view.
    pub lod: crate::lod::LodSettings,
    /// The colour tool's palette (this user's, remembered).
    pub palette: crate::color_tool::Palette,
    /// The angle that means ahead for structure types opened on their own
    /// (a project has its own), remembered on this computer.
    pub ahead_alone: f64,
    /// Files opened recently.
    pub recent: crate::files::Recent,
    /// What this user shows of each project (remembered locally).
    pub view_prefs: crate::model::ViewPrefsStore,
    /// The LiDAR class scheme (.ohlc) used for every project (remembered).
    pub default_class_scheme: Option<PathBuf>,
    /// The plugin manager, and the formats of File › Import / Export.
    pub plugins: crate::plugins::Plugins,
    /// The server this application hosts.
    pub hosting: Option<ohl_server::server::Server>,
    /// The project hosted, as it was open: its file, the survey file that is
    /// its ground and what this user shows of it (opened so again when
    /// hosting stops).
    hosted: Option<Sources>,
    /// File › Host this project.
    pub host_window: Option<crate::remote::HostWindow>,
    /// File › Connect to….
    pub connect_window: Option<crate::connect::ConnectWindow>,
    /// File › New project from another program.
    pub import_project: Option<crate::files::ImportProjectWindow>,
    /// What the reader said of the project it created.
    pub import_notes: Option<(PathBuf, Vec<String>)>,
    /// Hosting: joining its own server.
    hosting_join: Option<crate::remote::Joining<crate::remote::JoinEvent>>,
    /// Joined: given to the model once it is loaded.
    pub pending_remote: Option<Box<crate::remote::Remote>>,
    /// Where joined projects are kept.
    pub joined_dir: PathBuf,
    /// Options for files opened from the File menu (point budget, user…).
    pub template: Sources,
    /// What the File menu asked for, done after the frame.
    pub file_action: Option<crate::files::FileAction>,
    /// The New project window.
    new_project: Option<crate::files::NewProject>,
    /// An action waiting for "discard the unsaved changes?".
    pub(crate) confirm_discard: Option<crate::files::FileAction>,
    /// An action waiting for "stop hosting?" (V1-1: hosting is never
    /// stopped without asking), with whether its unsaved changes may go.
    pub(crate) confirm_stop_hosting: Option<(crate::files::FileAction, bool)>,
    /// The next file action was confirmed in the Stop hosting window.
    stop_hosting_confirmed: bool,
    /// File › Quit (or the window's ✕ through it) asked for nothing more:
    /// the window closes, its close request no longer held back.
    pub(crate) quitting: bool,
    /// The "Customize the quick bar" window is open.
    customize: bool,
    /// Help › About is open.
    pub about: bool,
    /// What the Help menu said without a project (a page not opened).
    help_status: Option<(String, bool)>,
    /// The UI scale (View › UI scale, kept between runs; 1: 100 %).
    pub ui_scale: f32,
    /// The snap marker's settings in force (View menu), copied from the
    /// context each frame to be kept between runs.
    snap_marker: ohl_ui::snap_marker::Settings,
    /// The scale the window is drawn at (none: the style not set yet).
    applied_scale: Option<f32>,
    /// The messages also as notices at the bottom right (errors stay
    /// until closed).
    pub notices: crate::notices::Notices,
    /// The groups of the Layers list folded (kept between runs).
    pub layer_groups: crate::scene::LayerGroups,
    state: State,
    dock: DockState<Tab>,
    render_state: Option<egui_wgpu::RenderState>,
}

/// The default arrangement: 3D and plan in the middle, properties right,
/// model and layers left, profile below.
pub fn default_dock() -> DockState<Tab> {
    let mut dock = DockState::new(vec![Tab::View3d, Tab::Plan]);
    let tree = dock.main_surface_mut();
    let [centre, _] = tree.split_right(NodeIndex::root(), 0.74, vec![Tab::Properties]);
    // The left column wide enough for Next steps' titles beside their
    // links (2026-10-25: at 0.2 they broke every few letters).
    let [centre, _] = tree.split_left(centre, 0.28, vec![Tab::Model, Tab::NextSteps]);
    tree.split_below(centre, 0.66, vec![Tab::Profile]);
    dock
}

impl App {
    /// No file open (the start page); files opened later take `template`'s
    /// options (point budget, corridor, user).
    pub fn empty(template: Sources, render_state: Option<egui_wgpu::RenderState>) -> Self {
        Self {
            sources: template.clone(),
            state: State::Empty,
            dock: default_dock(),
            render_state,
            controls: crate::controls::Controls::default(),
            snaps: crate::selection::Snaps::default(),
            hotbar: crate::tools::Hotbar::default(),
            quickbar: Default::default(),
            lod: Default::default(),
            palette: Default::default(),
            ahead_alone: 0.0,
            recent: Default::default(),
            view_prefs: Default::default(),
            default_class_scheme: None,
            plugins: Default::default(),
            hosting: None,
            hosted: None,
            host_window: None,
            connect_window: None,
            import_project: None,
            import_notes: None,
            hosting_join: None,
            pending_remote: None,
            joined_dir: crate::remote::default_joined_dir(),
            template: Sources {
                file: PathBuf::new(),
                library: None,
                structures: None,
                insulators: None,
                weather: None,
                terrain: None,
                pointcloud: None,
                cloud: None,
                rules: None,
                ..template
            },
            file_action: None,
            new_project: None,
            confirm_discard: None,
            confirm_stop_hosting: None,
            stop_hosting_confirmed: false,
            quitting: false,
            customize: false,
            about: false,
            help_status: None,
            ui_scale: 1.0,
            snap_marker: Default::default(),
            applied_scale: None,
            notices: Default::default(),
            layer_groups: Default::default(),
        }
    }

    /// Loads `sources` in the background (the file open is closed first).
    pub fn start(&mut self, mut sources: Sources, ctx: &egui::Context) {
        self.close();
        if self.hosting.is_none() {
            self.hosted = None;
        }
        if sources.view.is_none() {
            sources.view = self.view_prefs.get(&sources.file);
        }
        // A large project opens on one route or the user's editable ones
        // where nothing was chosen yet.
        sources.first_routes = true;
        // The window does not wait for the ground of a large point cloud.
        sources.ground_later = Some(crate::model::SAMPLED_ABOVE);
        // Nor for the points of one: drawn and worked out by place.
        sources.streamed_above = Some(crate::model::SAMPLED_ABOVE);
        // The class scheme: given, else this project's choice (an empty
        // path: the point cloud's own), else the one for every project.
        if sources.class_scheme.is_none() {
            sources.class_scheme = sources
                .view
                .as_ref()
                .and_then(|v| v.class_scheme.clone())
                .or_else(|| self.default_class_scheme.clone());
        }
        if !sources.file.as_os_str().is_empty() {
            self.recent.add(&sources.file);
        }
        // A structure type: its editor, on its own.
        if ohl_core::files::has_extension(
            &sources.file,
            ohl_structures::structures::STRUCTURE_FILE_EXTENSION,
        ) {
            self.state = match crate::structure_desk::StructureDesk::open(&sources.file) {
                Ok(d) => State::Structure(Box::new(d)),
                Err(e) => State::Failed(e),
            };
            let name = sources
                .file
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
                "{} — {name}",
                crate::APP_NAME
            )));
            self.sources = sources;
            return;
        }
        let (tx, rx) = channel();
        let s = sources.clone();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let report = |m: String| {
                let _ = tx.send(Message::Progress(m));
                c.request_repaint();
            };
            let result = model::load(s, &report).map(Box::new);
            let _ = tx.send(Message::Done(result));
            c.request_repaint();
        });
        let name = sources
            .file
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "{} — {name}",
            crate::APP_NAME
        )));
        self.sources = sources;
        self.state = State::Loading {
            rx,
            progress: Vec::new(),
        };
    }

    /// Closes the file open: the project is written through, the view
    /// settings are kept for the next file; the start page shows.
    pub fn close(&mut self) {
        // The LiDAR points being counted: stopped first (it may be writing
        // the index of the blocks, which the checkpoint would wait for).
        if let State::Ready(r) = &mut self.state {
            r.cloud_counts.stop();
            r.cloud_watch = Default::default();
        }
        if let State::Ready(r) = &self.state {
            note_joined(r);
            if let Ok(e) = &r.model.editing
                && let Err(err) = e.session.checkpoint()
            {
                log::warn!("closing: {err}");
            }
            self.view_prefs
                .set(&r.model.sources.file, r.model.view_prefs());
            // (The copy of the project hosted here: what is shown of it is
            // what is shown of the project.)
            if r.model.sources.joined
                && let Some(h) = self.hosted.take()
            {
                self.view_prefs.set(&h.file, r.model.view_prefs());
            }
            self.controls = r.view3d.controls.clone();
            self.snaps = r.snaps.clone();
            self.hotbar = r.hotbar.clone();
        }
        self.state = State::Empty;
    }

    /// Whether the file open has changes not saved yet (library pages,
    /// table edits waiting for Apply).
    /// Tests: the angle ahead the structure editor opened alone draws its
    /// compass with.
    #[cfg(test)]
    pub fn library_ahead_for_tests(&mut self) -> Option<f64> {
        match &self.state {
            State::Structure(d) => Some(d.page.workspace.ahead),
            _ => None,
        }
    }

    pub(crate) fn unsaved(&self) -> Vec<String> {
        if let State::Structure(d) = &self.state {
            return if d.dirty() {
                vec![format!("{} (structure type)", d.path.display())]
            } else {
                Vec::new()
            };
        }
        let State::Ready(r) = &self.state else {
            return Vec::new();
        };
        let mut out: Vec<String> = r
            .libraries
            .iter()
            .filter(|(_, p)| p.dirty())
            .map(|(k, _)| format!("{} page", k.library_name()))
            .collect();
        out.extend(
            r.tables
                .iter()
                .filter(|(_, p)| p.pending() > 0)
                .map(|(k, p)| format!("{} table: {} changes not applied", k.title(), p.pending())),
        );
        // (Saved during an action on LiDAR points: put in the project when it
        // ends, [`crate::lidar_edit::take_libraries_owed`].)
        if r.model.store_owed {
            out.push("libraries saved while an action on LiDAR points runs".to_owned());
        }
        // (The structure's own points, strings and members edited in place.)
        if let Some(p) = r.placed.as_ref().filter(|p| p.dirty()) {
            out.push(format!("structure {}: changes not applied", p.id));
        }
        out
    }

    /// Does what the File menu asked for; `confirmed`: unsaved changes may
    /// go.
    fn file_action(
        &mut self,
        ctx: &egui::Context,
        action: crate::files::FileAction,
        confirmed: bool,
    ) {
        use crate::files::FileAction;
        let leaves = matches!(
            action,
            FileAction::Open(_) | FileAction::Close | FileAction::Quit | FileAction::Leave
        );
        if leaves && !confirmed && !self.unsaved().is_empty() {
            self.confirm_discard = Some(action);
            return;
        }
        // Hosting: asked first, naming who is connected (Escape keeps
        // hosting). Connecting to another stops it once joined.
        let asked = std::mem::take(&mut self.stop_hosting_confirmed);
        if stop_hosting::stops_hosting(&action) && self.hosting.is_some() && !asked {
            self.confirm_stop_hosting = Some((action, confirmed));
            return;
        }
        if matches!(
            action,
            FileAction::Open(_)
                | FileAction::Close
                | FileAction::Quit
                | FileAction::New
                | FileAction::NewStarter
                | FileAction::OpenExample
        ) {
            self.stop_hosting();
        }
        match action {
            FileAction::Connect => {
                self.connect_window =
                    Some(crate::connect::ConnectWindow::new(crate::files::user()));
            }
            FileAction::Host => {
                self.host_window = Some(crate::remote::HostWindow {
                    ground: match &self.state {
                        State::Ready(r) => crate::surfaces::for_who_joins(&r.model),
                        _ => None,
                    },
                    ..Default::default()
                });
            }
            FileAction::ImportProject => {
                self.import_project = Some(Default::default());
            }
            FileAction::Plugins => {
                self.plugins.open = true;
                self.plugins.refresh();
            }
            FileAction::Leave => {
                let mut hosted = self.hosted.clone();
                if let (Some(h), State::Ready(r)) = (&mut hosted, &self.state) {
                    h.ground_of_view = r.model.ground_of_view();
                }
                self.stop_hosting();
                // (What is shown of the project now is kept for it.)
                self.close();
                self.hosted = None;
                match hosted {
                    Some(h) => self.start(
                        Sources {
                            file: h.file,
                            terrain: h.terrain,
                            ground_of_view: h.ground_of_view,
                            ..self.template.clone()
                        },
                        ctx,
                    ),
                    None => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(crate::APP_NAME.into()));
                    }
                }
            }
            FileAction::New => self.new_project = Some(Default::default()),
            FileAction::NewStarter => self.new_project = Some(crate::files::NewProject::starter()),
            FileAction::OpenExample => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Folder for a copy of the example")
                    .pick_folder()
                {
                    match crate::files::copy_example(&dir) {
                        Ok(s) => self.start(
                            Sources {
                                file: s.file,
                                terrain: s.terrain,
                                weather: s.weather,
                                ..self.template.clone()
                            },
                            ctx,
                        ),
                        Err(e) => self.state = State::Failed(e),
                    }
                }
            }
            FileAction::Open(path) => {
                if let Some(file) = path.or_else(crate::files::pick_file) {
                    self.start(
                        Sources {
                            file,
                            ..self.template.clone()
                        },
                        ctx,
                    );
                }
            }
            FileAction::Close => {
                self.close();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(crate::APP_NAME.into()));
            }
            FileAction::Quit => {
                self.close();
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// The window's ✕ (or the system's quit): asked as File › Quit is —
    /// the unsaved changes first, then, while hosting, Stop hosting — and
    /// closed at once when there is nothing to ask. Before (help review
    /// follow-ups, round 6), the ✕ asked only while hosting: unsaved
    /// changes went without a word.
    fn close_requested(&mut self, ctx: &egui::Context) {
        if self.quitting || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.hosting.is_none() && self.unsaved().is_empty() {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if self.confirm_stop_hosting.is_none() && self.confirm_discard.is_none() {
            self.file_action = Some(crate::files::FileAction::Quit);
        }
    }

    /// Stops the server this application hosts (if it does).
    fn stop_hosting(&mut self) {
        self.hosting_join = None;
        if let Some(s) = self.hosting.take() {
            // The replica's connection goes first.
            if let State::Ready(r) = &mut self.state {
                note_joined(r);
                r.model.remote = None;
            }
            s.stop();
        }
    }

    /// Hosts the project open: a server on its file, joined by this
    /// application like any client.
    fn start_hosting(&mut self, ctx: &egui::Context) {
        let Some(w) = &mut self.host_window else {
            return;
        };
        let State::Ready(r) = &self.state else {
            return;
        };
        if let Some(why) = r.model.index_being_made() {
            w.error = Some(why);
            return;
        }
        let hosted = Sources {
            view: Some(r.model.view_prefs()),
            ground_of_view: r.model.ground_of_view(),
            ..r.model.sources.clone()
        };
        let file = hosted.file.clone();
        let user = r
            .model
            .editing
            .as_ref()
            .map(|e| e.user.clone())
            .unwrap_or_else(|_| crate::files::user());
        if let Ok(e) = &r.model.editing {
            let _ = e.session.checkpoint();
        }
        let options = ohl_server::server::Options {
            bind: std::net::SocketAddr::new(w.bind, w.port),
            advertise: None,
            code: None,
            keys: None,
            newcomers: w.newcomers,
            web: w.web.then(|| std::net::SocketAddr::new(w.bind, w.web_port)),
            max_connections: w.max_connections,
            max_per_address: w.max_per_address,
        };
        match ohl_server::server::Server::start(&file, options) {
            Ok(server) => {
                // 2026-12-08: the plugin set proposed from what the project
                // names, at the versions installed here.
                let _ = self.plugins.publish_haves();
                if let Err(e) = server.plugin_set(
                    None,
                    None,
                    ohl_server::PluginChange::Propose {
                        have: crate::plugins::local_plugins().unwrap_or_default(),
                    },
                ) {
                    log::warn!("the plugin set: {e}");
                }
                let mut own = server.invitation_for(&user);
                own.address = format!("127.0.0.1:{}", server.local_addr.port());
                self.hosting_join = Some(crate::remote::start_join(
                    own,
                    user,
                    self.joined_dir.clone(),
                    true,
                    ctx.clone(),
                ));
                self.hosting = Some(server);
                self.hosted = Some(hosted);
                self.host_window = None;
            }
            Err(e) => w.error = Some(e),
        }
    }

    /// Joined (from File › Connect to…, or hosting): the replica opens,
    /// the connection is given to it once loaded.
    fn joined(
        &mut self,
        file: PathBuf,
        mut remote: Box<crate::remote::Remote>,
        ctx: &egui::Context,
    ) {
        if let Some(s) = &self.hosting {
            remote.invitation = s.invitation.clone();
            remote.secret = Some(s.keys().clone());
            remote.web = s
                .web_link(None)
                .and_then(|l| l.split_once('#').map(|(base, _)| base.to_owned()));
        }
        let user = remote.link.user.clone();
        let mut sources = Sources {
            file,
            user: Some(user),
            joined: true,
            ..self.template.clone()
        };
        // The project hosted here, shown as it was: its ground, its branch.
        if self.hosting.is_some()
            && let Some(h) = &self.hosted
        {
            sources.terrain.clone_from(&h.terrain);
            sources.ground_of_view = h.ground_of_view;
            sources.view.clone_from(&h.view);
        }
        // Opening closes the file open (not the server).
        self.start(sources, ctx);
        self.pending_remote = Some(remote);
    }

    /// File › New project from another program: the window, the job on
    /// the format worker, the project opened with the reader's notes.
    fn import_project_windows(&mut self, ctx: &egui::Context) {
        if self.import_project.is_some() {
            self.plugins.want_formats();
            // The worker answers between frames (also without a project).
            if !matches!(self.state, State::Ready(_)) {
                let _ = self.plugins.poll(ctx);
            }
            let formats = self
                .plugins
                .formats
                .as_ref()
                .map(|f| f.projects.clone())
                .unwrap_or_default();
            let busy = self.plugins.creating;
            let mut open = true;
            let job = self
                .import_project
                .as_mut()
                .and_then(|w| w.ui(ctx, &mut open, &formats, busy));
            if let Some(job) = job {
                self.plugins.create_project(job);
            }
            match self.plugins.project_created.take() {
                Some(Ok((file, notes))) => {
                    self.import_project = None;
                    self.import_notes = Some((file.clone(), notes));
                    self.file_action = Some(crate::files::FileAction::Open(Some(file)));
                }
                Some(Err(e)) => {
                    if let Some(w) = &mut self.import_project {
                        w.error = Some(e);
                    }
                }
                None if !open => self.import_project = None,
                None => {}
            }
        }
        if let Some((file, notes)) = &self.import_notes {
            let mut open = true;
            crate::menu::window("Project created")
                .open(&mut open)
                .default_width(640.0)
                .show(ctx, |ui| {
                    crate::help::guide_button(
                        ui,
                        "Project created",
                        crate::files::FROM_ANOTHER_PROGRAM_HELP,
                    );
                    ui.label(format!(
                        "{} — what was read, left out or assumed:",
                        file.display()
                    ));
                    use crate::check_help as help;
                    // (The faults an import went past: "warning: …".)
                    let tone = |n: &str| match n.starts_with("• warning:") {
                        true => help::Tone::Warning,
                        false => help::tone(n),
                    };
                    let list = help::toned(notes.iter().map(|n| format!("• {n}")), tone);
                    help::notes(ui, "import-notes", 400.0, &list);
                });
            if !open {
                self.import_notes = None;
            }
        }
    }

    /// The server-mode windows: Host, Connect to…, hosting's own join.
    fn share_windows(&mut self, ctx: &egui::Context) {
        if self.host_window.is_some() {
            let mut open = true;
            let start = self
                .host_window
                .as_mut()
                .is_some_and(|w| w.ui(ctx, &mut open));
            if start {
                self.start_hosting(ctx);
            } else if !open {
                self.host_window = None;
            }
        }
        if let Some(w) = &mut self.connect_window {
            let mut open = true;
            let done = w.ui(ctx, &mut open, &self.joined_dir.clone());
            if !open {
                // Closed: what was joined in this moment is let go too.
                self.connect_window = None;
            } else if let Some((file, remote)) = done {
                self.connect_window = None;
                self.stop_hosting();
                self.joined(file, remote, ctx);
            }
        }
        if let Some(j) = &self.hosting_join {
            match crate::remote::join_events(&j.rx, &mut None) {
                Some(Ok((file, remote))) => {
                    self.hosting_join = None;
                    self.joined(file, remote, ctx);
                }
                Some(Err(e)) => {
                    self.hosting_join = None;
                    self.hosted = None;
                    if let Some(s) = self.hosting.take() {
                        s.stop();
                    }
                    self.host_window = Some(crate::remote::HostWindow {
                        error: Some(format!("joining the server: {e}")),
                        ..Default::default()
                    });
                }
                None => {
                    crate::menu::window("Starting the server")
                        .collapsible(false)
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("copying the project for this application…");
                            });
                        });
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
            }
        }
    }

    /// An app showing an already loaded model (tests).
    #[cfg(test)]
    pub fn with_model(model: Model, render_state: Option<egui_wgpu::RenderState>) -> Self {
        Self {
            sources: model.sources.clone(),
            state: State::Ready(Box::new(Ready::new(model))),
            dock: default_dock(),
            render_state,
            controls: crate::controls::Controls::default(),
            snaps: crate::selection::Snaps::default(),
            hotbar: crate::tools::Hotbar::default(),
            quickbar: Default::default(),
            lod: Default::default(),
            palette: Default::default(),
            ahead_alone: 0.0,
            recent: Default::default(),
            view_prefs: Default::default(),
            default_class_scheme: None,
            plugins: Default::default(),
            hosting: None,
            hosted: None,
            host_window: None,
            connect_window: None,
            import_project: None,
            import_notes: None,
            hosting_join: None,
            pending_remote: None,
            joined_dir: crate::remote::default_joined_dir(),
            template: Sources::default(),
            file_action: None,
            new_project: None,
            confirm_discard: None,
            confirm_stop_hosting: None,
            stop_hosting_confirmed: false,
            quitting: false,
            customize: false,
            about: false,
            help_status: None,
            ui_scale: 1.0,
            snap_marker: Default::default(),
            applied_scale: None,
            notices: crate::notices::Notices::hidden(),
            layer_groups: Default::default(),
        }
    }

    /// Brings a page to the front (tests).
    #[cfg(test)]
    pub fn show_tab(&mut self, tab: Tab) {
        if let Some(path) = self.dock.find_tab(&tab) {
            let _ = self.dock.set_active_tab(path);
        }
    }

    /// The plan in a page of its own right of the 3D view (benchmarks).
    #[cfg(test)]
    pub fn plan_beside(&mut self) {
        self.close_tab(Tab::Plan);
        if let Some(at) = self.dock.find_tab(&Tab::View3d) {
            let tree = self.dock.main_surface_mut();
            tree.split_right(at.node, 0.55, vec![Tab::Plan]);
        }
    }

    /// Closes a page, as its tab's × does (tests).
    #[cfg(test)]
    pub fn close_tab(&mut self, tab: Tab) {
        viewer::close_page(&mut self.dock, tab);
    }

    /// Asks for a File menu action (tests).
    #[cfg(test)]
    pub fn file_action_for_test(&mut self, action: crate::files::FileAction) {
        self.file_action = Some(action);
    }

    /// The New project window's values, when it is open (tests: what
    /// "Choose where to save it and create…" would create; `None` closes
    /// it, as creating does).
    #[cfg(test)]
    pub fn new_project_for_test(&mut self) -> &mut Option<crate::files::NewProject> {
        &mut self.new_project
    }

    /// Asks whether to drop the changes not saved before `action`, as
    /// the File menu does (tests: the Unsaved changes window).
    #[cfg(test)]
    pub fn confirm_discard_for_test(&mut self, action: crate::files::FileAction) {
        self.confirm_discard = Some(action);
    }

    /// Opens Customize the quick bar, as its ⚙ does (tests).
    #[cfg(test)]
    pub fn customize_for_test(&mut self) {
        self.customize = true;
    }

    /// Why loading failed, if it did (tests).
    #[cfg(test)]
    pub fn failure(&self) -> Option<&str> {
        match &self.state {
            State::Failed(e) => Some(e),
            _ => None,
        }
    }

    /// Whether no file is open (tests).
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        matches!(self.state, State::Empty)
    }

    /// The state in words (a test's report of where it waits).
    #[cfg(test)]
    pub fn state_words(&self) -> String {
        match &self.state {
            State::Empty => "no project".into(),
            State::Loading { progress, .. } => {
                format!("loading: {:?}", progress.last())
            }
            State::Ready(r) => format!(
                "ready: remote {}, closed {:?}, {} case(s)",
                r.model.remote.is_some(),
                r.model.remote.as_ref().and_then(|x| x.closed.clone()),
                r.model.cases.len()
            ),
            State::Failed(why) => format!("failed: {why}"),
            State::Structure(_) => "a structure type".into(),
        }
    }

    /// Why the file did not open, if it did not.
    #[cfg(test)]
    pub fn failed(&self) -> Option<&str> {
        match &self.state {
            State::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// The shown model, once loaded.
    #[cfg(test)]
    pub fn ready(&mut self) -> Option<&mut Ready> {
        match &mut self.state {
            State::Ready(r) => Some(r),
            _ => None,
        }
    }

    /// The pages and where they are.
    #[cfg(test)]
    pub fn dock(&mut self) -> &mut DockState<Tab> {
        &mut self.dock
    }
}

impl Ready {
    /// After a library page saved a file (or chose the weather cases): the
    /// model reads its libraries again and solves.
    pub fn library_saved(
        &mut self,
        kind: crate::library::LibraryKind,
        action: crate::library::PageAction,
    ) {
        use crate::library::PageAction;
        // The load case form's Applies to (2026-11-15): which structures
        // take the case, one command of the line (the file unchanged).
        if let PageAction::GiveCase(give) = &action {
            match crate::load_case_sets::give_command(
                &self.model,
                &give.case,
                &give.take,
                &give.drop,
            ) {
                Ok(Some((what, command))) => {
                    if self.perform(crate::edit::Action::Command {
                        what: what.clone(),
                        command,
                    }) {
                        self.status = Some((what, false));
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    self.status = Some((format!("load case \"{}\": {e}", give.case), true));
                }
            }
            return;
        }
        // The default cases' own lists (the 60 N/m ice only at or above
        // 1000 m, 2026-11-15): one command of the line.
        if matches!(action, PageAction::DefaultGroups) {
            match crate::default_cases::groups_command(&self.model) {
                Ok(Some((what, command))) => {
                    if self.perform(crate::edit::Action::Command {
                        what: what.clone(),
                        command,
                    }) {
                        self.status = Some((what, false));
                    }
                }
                Ok(None) => {}
                Err(e) => self.status = Some((format!("default cases: {e}"), true)),
            }
            return;
        }
        // The default weather cases the default load cases name
        // (2026-11-15): the weather case file written, its own change.
        if let PageAction::DefaultWeather(names) = &action {
            match crate::default_cases::weather_with(&self.model, names) {
                Ok((path, text, added)) => {
                    if added.is_empty() {
                        return;
                    }
                    if self.write_table_file(&path, &text) {
                        self.status = Some((
                            format!("default weather cases added: {}", added.join(", ")),
                            false,
                        ));
                    }
                }
                Err(e) => self.status = Some((format!("default weather cases: {e}"), true)),
            }
            return;
        }
        // A load case renamed (2026-11-14): one command, the structures'
        // sets with it; the page reads the file again.
        if let PageAction::RenameLoadCase { old, new } = &action {
            match crate::load_case_sets::rename_command(&self.model, old, new) {
                Ok((what, command)) => {
                    if self.perform(crate::edit::Action::Command {
                        what: what.clone(),
                        command,
                    }) {
                        self.status = Some((what, false));
                    }
                }
                Err(e) => self.status = Some((format!("renaming load case \"{old}\": {e}"), true)),
            }
            if let Some(page) = self.libraries.get_mut(&kind)
                && let Some(f) = page.file.clone()
            {
                page.open(&f);
            }
            return;
        }
        // Edit… on a structure file: the structure application, nothing
        // saved yet.
        if let PageAction::EditInStructureApp(p) = &action {
            let id = self
                .model
                .types
                .as_ref()
                .and_then(|(t, _)| t.ids().find(|id| t.path(id) == Some(p.as_path())))
                .map_or_else(
                    || {
                        p.file_stem()
                            .map_or(String::new(), |s| s.to_string_lossy().into_owned())
                    },
                    str::to_owned,
                );
            // Opened from a structure of the line (the Edit tool) and that
            // asked: the structure with the line's loads.
            let placed = self
                .libraries
                .get(&kind)
                .filter(|p| p.workspace.open_placed)
                .and_then(|p| p.workspace.placed.clone())
                .filter(|s| {
                    self.model
                        .line
                        .structure(s)
                        .and_then(|x| x.structure_type.as_deref())
                        == Some(id.as_str())
                });
            match placed {
                Some(s) => self.edit_in_structure_app(&id, Some(&s)),
                None => self.edit_file_in_structure_app(&p.clone(), &id),
            }
            return;
        }
        // The project keeps its libraries: the working copy saved goes in.
        let in_project = match self.model.store_libraries() {
            Ok(n) => n > 0,
            Err(e) => {
                self.status = Some((format!("keeping the libraries in the project: {e}"), true));
                return;
            }
        };
        let (what, previous) = match action {
            PageAction::Saved(p) if in_project => (
                format!(
                    "saved {} in the project",
                    p.file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                ),
                None,
            ),
            PageAction::Saved(p) | PageAction::EditInStructureApp(p) => {
                (format!("saved {}", p.display()), None)
            }
            PageAction::UseForModel(p) => {
                let before = self.model.sources.clone();
                kind.use_for(&mut self.model.sources, &p);
                (
                    format!("{} from {}", kind.title().to_lowercase(), p.display()),
                    Some(before),
                )
            }
            // Taken above.
            PageAction::RenameLoadCase { .. }
            | PageAction::GiveCase(_)
            | PageAction::DefaultGroups
            | PageAction::DefaultWeather(_) => return,
        };
        // A library chosen for the model must have the line's cables.
        let reloaded = self.model.reload_libraries().and_then(|report| {
            let line = &self.model.line;
            // C3's question 24: the routes' own versions too.
            let route = line.route_wires();
            let mut missing: Vec<&str> = line
                .sections
                .iter()
                .map(|s| s.cable.as_str())
                .chain(line.jumpers.iter().map(|j| j.cable.as_str()))
                .chain(
                    route
                        .sections
                        .iter()
                        .chain(&route.jumpers)
                        .map(String::as_str),
                )
                .filter(|c| self.model.library.get(c).is_none())
                .collect();
            missing.sort_unstable();
            missing.dedup();
            match (&previous, missing.is_empty()) {
                (Some(_), false) => Err(format!(
                    "the line's wire types {} are not in it",
                    missing.join(", ")
                )),
                _ => Ok(report),
            }
        });
        match reloaded {
            Ok(report) => {
                log::info!("{what}: {report}");
                if let (Ok(e), Some(p)) = (&self.model.editing, &self.model.sources.weather) {
                    crate::model::remember_weather(&e.session, p);
                }
                // The other pages list the files the model now reads.
                let sources = self.model.sources.clone();
                for (k, page) in self.libraries.iter_mut() {
                    if *k != kind {
                        page.files = k.files(&sources);
                    }
                }
                if let Some(page) = self.libraries.get_mut(&kind) {
                    page.message = Some((format!("{what}; {report}"), false));
                }
                self.status = Some((format!("{what}; {report}"), false));
                crate::case_ticks::follow(self);
            }
            Err(e) => {
                if let Some(before) = previous {
                    self.model.sources = before;
                    // Back to the libraries it had.
                    if let Err(e) = self.model.reload_libraries() {
                        log::warn!("reading the previous libraries again: {e}");
                    }
                }
                let m = format!("{what}, but the model does not load with it: {e}");
                log::warn!("{m}");
                if let Some(page) = self.libraries.get_mut(&kind) {
                    page.message = Some((m.clone(), true));
                }
                self.status = Some((m, true));
            }
        }
        self.drop_gone_selection();
        self.clearances.stale = true;
        self.refresh_views();
        self.follow_renamed_cases(kind);
    }

    /// The weather cases the page just saved renamed: what names them in the
    /// project names them by their new names (its own step for Undo).
    fn follow_renamed_cases(&mut self, kind: crate::library::LibraryKind) {
        let Some(page) = self.libraries.get_mut(&kind) else {
            return;
        };
        let renamed = page.take_renamed();
        let in_use = page.file.is_some() && page.file == self.model.sources.weather;
        if renamed.is_empty() || !in_use || self.model.editing.is_err() {
            return;
        }
        // From the files as they are before the change.
        let patterns = crate::merge_cases::pattern_notes(&self.model, &renamed, false);
        let saved = self.status.take();
        let said = match crate::merge_cases::rename_command(&self.model, &renamed) {
            Ok(None) => None,
            Ok(Some((what, command, _))) => {
                let done = self.perform(crate::edit::Action::Command {
                    what: what.clone(),
                    command,
                });
                let failed = self.status.take().map_or(String::new(), |s| s.0);
                Some(if done { (what, false) } else { (failed, true) })
            }
            Err(e) => Some((e, true)),
        };
        let said = if patterns.is_empty() {
            said
        } else {
            let (what, bad) = said.unzip();
            let all: Vec<String> = what.into_iter().chain(patterns).collect();
            Some((all.join("; "), bad.unwrap_or(false)))
        };
        self.status = match (saved, said) {
            (saved, None) => saved,
            (saved, Some((said, bad))) => {
                let (text, was_bad) = saved.unwrap_or_default();
                let all = format!("{text}; {said}");
                Some((all, bad || was_bad))
            }
        };
        if let Some(page) = self.libraries.get_mut(&kind) {
            page.message = self.status.clone();
        }
    }

    /// Selects `target` and brings the views to it.
    pub fn go_to(&mut self, target: Selection) {
        self.select(target);
        if let Some(f) = self.selection.focus(&self.model, self.case) {
            if let Some(cam) = self.view3d.camera.as_mut() {
                cam.target = f;
                cam.distance = cam.distance.min(150.0);
            }
            self.plan.centre_on(f);
        }
    }

    /// Brings the views to the box `lo`–`hi` (a work site of the
    /// vegetation check, or one point) with some room round it; the
    /// selection stays.
    pub fn show_box(&mut self, lo: [f64; 3], hi: [f64; 3]) {
        const ROOM: f64 = 15.0;
        let centre = [0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k]));
        if let Some(cam) = self.view3d.camera.as_mut() {
            cam.target = centre;
            cam.distance = 1.1 * ohl_core::geometry::vec3::dist(lo, hi) + 4.0 * ROOM;
        }
        self.plan.frame(lo.map(|v| v - ROOM), hi.map(|v| v + ROOM));
    }

    /// Selects every one of `targets` (a check's result row about several
    /// objects: a circuit's or a section's spans; a table's conductor path
    /// or circuit), the views brought to the first and widened to show
    /// them all (decided 2026-12-11); nothing when empty.
    pub fn go_to_all(&mut self, targets: Vec<Selection>) {
        let mut it = targets.into_iter();
        let Some(first) = it.next() else {
            return;
        };
        self.go_to(first);
        self.model.selected_also = it.collect();
        if self.model.selected_also.is_empty() {
            return;
        }
        let all = crate::selection::all_selected(&self.selection, &self.model);
        if let Some([lo, hi]) = crate::selection::extent(&self.model, self.case, all) {
            let centre = [0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k]));
            if let Some(cam) = self.view3d.camera.as_mut() {
                cam.target = centre;
                cam.distance = cam
                    .distance
                    .max(1.1 * ohl_core::geometry::vec3::dist(lo, hi));
            }
            self.plan.frame(lo, hi);
        }
    }

    /// Shift (`toggle` false: adds) or Cmd/Ctrl (`toggle`) + a table row's
    /// ⤴ about several objects ([`Ready::select_more`] for one): all
    /// added, or all taken out when Cmd/Ctrl and the first is selected.
    pub fn select_more_all(&mut self, picked: Vec<Selection>, toggle: bool) {
        let out = toggle
            && picked
                .first()
                .is_some_and(|p| crate::selection::is_selected(&self.selection, &self.model, p));
        // In reverse: the first ends as the selection.
        for p in picked.into_iter().rev() {
            if out == crate::selection::is_selected(&self.selection, &self.model, &p) {
                self.select_more(p, out);
            }
        }
    }

    /// Makes a table's changes: the sections' display cases, the session
    /// commands as one, the file written; its pending changes go when done.
    pub fn apply_table(&mut self, kind: crate::tables::TableKind, changes: crate::tables::Changes) {
        let crate::tables::Changes {
            mut commands,
            file,
            display,
            library,
            project_library,
            targets,
            notes,
            ..
        } = changes;
        let mut done = true;
        // A library file of the project (the load types): through the
        // server when joined, as every change of the project. Refused:
        // nothing else of the table is written, its changes stay to apply.
        if let Some((kind, name, text)) = project_library {
            let said = format!("{} saved in the project", kind.replace('-', " "));
            let op = ohl_server::Op::PutLibrary { kind, name, text };
            match self.model.project_op(&said, op) {
                Ok(_) => self.status = Some((said, false)),
                Err(e) => {
                    self.status = Some((e.to_string(), true));
                    return;
                }
            }
        }
        // The string library's files first (the commands use them).
        if !library.is_empty() {
            match self.write_insulator_files(&library) {
                Some(ok) => done = ok,
                None => return,
            }
        }
        let n = commands.len();
        if n > 0 && done {
            let (what, command) = if n == 1 {
                commands.remove(0)
            } else {
                (
                    format!("{} table: {n} changes", kind.title()),
                    ohl_session::Command::Batch {
                        commands: commands.into_iter().map(|c| c.1).collect(),
                    },
                )
            };
            done = self.perform(crate::edit::Action::Command { what, command });
        }
        if done && let Some((path, text)) = file {
            done = self.write_table_file(&path, &text);
        }
        if done && !display.is_empty() {
            // Display settings set in the table (saved with the line, one
            // logged command with the rest): shown as each section's own.
            self.model.cases_shown = crate::model::CasesShown::PerSection;
            self.refresh_views();
        }
        if done && !notes.is_empty() {
            let done_what = (self.status.take()).map_or(String::new(), |s| format!("{}; ", s.0));
            self.status = Some((format!("{done_what}{}", notes.join("; ")), false));
        }
        // A system's circuits should run the same way: said, not refused.
        use crate::tables::TableKind;
        if done
            && matches!(
                kind,
                TableKind::Sections
                    | TableKind::Systems
                    | TableKind::ConductorPaths
                    | TableKind::Circuits
                    | TableKind::Jumpers
            )
        {
            let warnings = self.model.line.system_warnings();
            if !warnings.is_empty() {
                let done_what = self
                    .status
                    .clone()
                    .map_or(String::new(), |s| format!("{}; ", s.0));
                // Done, with a warning (shown yellow).
                self.status = Some((
                    format!("{done_what}warning: {}", warnings.join("; ")),
                    false,
                ));
            }
        }
        // A target typed in the Sections table, reached for the section
        // alone: the value the line's solve reaches, when it differs
        // (help review 2026-12-06, question 22).
        if done && !targets.is_empty() {
            let said = crate::tables::targets_reached(&mut self.model, &targets);
            if !said.is_empty() {
                let done_what = self
                    .status
                    .clone()
                    .map_or(String::new(), |s| format!("{}; ", s.0));
                self.status = Some((format!("{done_what}{}", said.join("; ")), false));
            }
        }
        if let Some(page) = self.tables.get_mut(&kind) {
            if done {
                page.clear();
                page.message = self.status.clone();
            } else {
                page.message = self
                    .status
                    .clone()
                    .map(|(m, _)| (m, true))
                    .or(Some(("not applied".into(), true)));
            }
        }
    }

    /// Writes (path, text) or deletes (path, None) files of the string
    /// library, then saves them as a library page does (into the project,
    /// one undoable change: [`Self::library_saved`]): `Some(true)` done,
    /// `Some(false)` written but not kept, `None` a file not written (said
    /// in the status). Used by the String library tables and the String
    /// builder ([`crate::string_builder`]).
    pub fn write_insulator_files(
        &mut self,
        library: &[(std::path::PathBuf, Option<String>)],
    ) -> Option<bool> {
        let (first, _) = library.first()?;
        for (path, text) in library {
            let result = match text {
                Some(text) => path
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| ohl_structure_edit::write_whole(path, text.as_bytes())),
                None => ohl_structure_edit::working_copy::remove_file(path),
            };
            if let Err(e) = result {
                self.status = Some((format!("{}: {e}", path.display()), true));
                return None;
            }
        }
        self.library_saved(
            crate::library::LibraryKind::Insulators,
            crate::library::PageAction::Saved(first.clone()),
        );
        Some(!self.status.as_ref().is_some_and(|(_, e)| *e))
    }

    /// Writes a table's file (weather cases), then the model reads its
    /// libraries again; an open editor page of that file reads it again.
    /// Whether it worked.
    pub fn write_table_file(&mut self, path: &std::path::Path, text: &str) -> bool {
        use crate::library::LibraryKind;
        // A project's first weather case file: it uses it from now on.
        if self.model.sources.weather.is_none() {
            if let Some(dir) = path.parent()
                && let Err(e) = std::fs::create_dir_all(dir)
            {
                self.status = Some((format!("{}: {e}", dir.display()), true));
                return false;
            }
            self.model.sources.weather = Some(path.to_path_buf());
        }
        if let Err(e) = ohl_structure_edit::write_whole(path, text.as_bytes()) {
            self.status = Some((format!("{}: {e}", path.display()), true));
            return false;
        }
        self.library_saved(
            LibraryKind::WeatherCases,
            crate::library::PageAction::Saved(path.to_path_buf()),
        );
        // (The same cases as before: they followed their names.)
        self.show_cases(self.model.shown_cases.clone());
        if let Some(page) = self.libraries.get_mut(&LibraryKind::WeatherCases)
            && page.file.as_deref() == Some(path)
            && !page.dirty()
        {
            page.open(path);
        }
        !self.status.as_ref().is_some_and(|s| s.1)
    }

    /// ⌘S / Ctrl+S: library pages with changes that read are saved (the
    /// model reads them again), the project file is written through; table
    /// changes stay pending (Apply makes them).
    pub fn save_all(&mut self) {
        let mut parts = Vec::new();
        let mut problems = Vec::new();
        let kinds: Vec<crate::library::LibraryKind> = self
            .libraries
            .iter()
            .filter(|(_, p)| p.dirty())
            .map(|(k, _)| *k)
            .collect();
        self.tell_open_there();
        for k in kinds {
            let page = self.libraries.get_mut(&k).expect("listed");
            match page.save() {
                Ok(path) => {
                    parts.push(format!("{}", path.display()));
                    self.library_saved(k, crate::library::PageAction::Saved(path));
                }
                Err(e) => problems.push(format!("{}: {e}", k.title())),
            }
        }
        match &self.model.editing {
            Ok(e) => match e.session.checkpoint() {
                Ok(()) => parts.insert(0, "project file".into()),
                Err(err) => problems.push(format!("project file: {err}")),
            },
            Err(_) => problems.push("a line file is not saved here (open a project)".into()),
        }
        let pending: usize = self.tables.values().map(|p| p.pending()).sum();
        if pending > 0 {
            problems.push(format!(
                "{pending} table changes still pending — Apply them in their tables"
            ));
        }
        let text = format!(
            "saved: {}{}",
            if parts.is_empty() {
                "nothing".into()
            } else {
                parts.join(", ")
            },
            if problems.is_empty() {
                String::new()
            } else {
                format!(" — {}", problems.join("; "))
            }
        );
        log::info!("{text}");
        self.status = Some((text, !problems.is_empty()));
    }

    /// Shows weather case `k`.
    pub fn set_case(&mut self, k: usize) {
        self.show_cases(vec![k]);
    }

    /// Shows weather cases `cases` for the line (the first one reported
    /// and checked); the sections' own display cases are kept.
    pub fn show_cases(&mut self, cases: Vec<usize>) {
        let cases: Vec<usize> = cases
            .into_iter()
            .filter(|k| *k < self.model.cases.len())
            .collect();
        let Some(&first) = cases.first() else {
            return;
        };
        self.case = first;
        self.model.shown_cases = cases;
        self.clearances.stale = true;
        self.view3d.dirty.extend([
            Layer::Wires,
            Layer::OtherCases,
            Layer::Structures,
            Layer::Selection,
        ]);
        self.profile.invalidate();
        self.xsections.invalidate();
        self.drawings.invalidate_preview();
    }

    /// Selects `target` (only it: the others selected go).
    pub fn select(&mut self, target: Selection) {
        self.selection = target;
        self.model.selected_also.clear();
        // Not a copy clicked in a view: the case shown.
        self.model.selection_case = None;
        self.view3d.dirty.insert(Layer::Selection);
    }

    /// Shift+click (`toggle` false: adds) or Cmd/Ctrl+click (`toggle`:
    /// adds or takes out) on `picked`, in a view or a table
    /// ([`crate::selection::multi_click`]).
    pub fn select_more(&mut self, picked: Selection, toggle: bool) {
        crate::selection::multi_click(
            &mut self.selection,
            &mut self.model.selected_also,
            picked,
            toggle,
        );
        self.view3d.dirty.insert(Layer::Selection);
    }

    /// Deletes the selection and the others selected: one command (one
    /// undo) when several, with the confirmation of what they take with
    /// them; the selection itself alone as before.
    pub fn delete_selected(&mut self) {
        if self.model.selected_also.is_empty() {
            let target = self.selection.clone();
            self.delete_object(&target);
            return;
        }
        let all: Vec<Selection> = crate::selection::all_selected(&self.selection, &self.model)
            .cloned()
            .collect();
        match edits::delete_all_action(&self.model.line, &all) {
            Ok(action) => {
                if self.perform(action) {
                    self.select(Selection::None);
                }
            }
            Err(e) => self.status = Some((e, true)),
        }
    }

    /// A project edit (library, user, project line, rollback…), reported
    /// in the status bar; the views follow.
    /// Works on project line `name` from now on (this user only): the
    /// line is read and solved again, the views redrawn.
    pub fn switch_line(&mut self, name: &str) {
        match self.model.switch_line(name) {
            Ok(m) if !m.is_empty() => self.status = Some((m, false)),
            Ok(_) => {}
            Err(e) => self.status = Some((e, true)),
        }
        self.selection = Selection::None;
        self.clearances.stale = true;
        self.project_files_changed();
        self.view3d.dirty.extend(Layer::ALL);
        self.refresh_views();
    }

    /// The project's files the windows read (clearance rules, galloping,
    /// ambient cases, unit costs) chosen again: each project line has its
    /// own.
    fn project_files_changed(&mut self) {
        let Some(work) = self.model.library_dir.clone() else {
            return;
        };
        let ours =
            |p: &Option<std::path::PathBuf>| p.as_ref().is_some_and(|p| p.starts_with(&work));
        let first = |kind: &str| self.model.project_files(kind).into_iter().next();
        if ours(&self.galloping.file) {
            self.galloping.file = first("galloping");
        }
        if ours(&self.thermal.file) {
            match first("ambient") {
                Some(p) => self.thermal.choose(p),
                None => (self.thermal.file, self.thermal.ambient) = (None, None),
            }
        }
        if ours(&self.bom.cost_path) {
            self.bom.cost_path = first("costs");
        }
        if ours(&self.spot.cost_path) {
            self.spot.cost_path = first("costs");
        }
        self.clearances
            .refresh(&self.model, self.model.sources.rules.as_deref());
        self.vertical_clearances.line_changed(&self.model);
        self.radial_clearances.line_changed(&self.model);
    }

    pub fn project_op(&mut self, what: &str, op: ohl_server::Op) {
        self.status = Some(match self.model.project_op(what, op) {
            Ok(report) => {
                self.clearances.stale = true;
                (report, false)
            }
            Err(e) => (e.to_string(), true),
        });
        self.refresh_views();
    }

    /// Every frame: the weather cases shown (and the sections' own) are
    /// solved in the background when they are not yet; finished ones
    /// replace their placeholder.
    pub fn solving_frame(&mut self, ctx: &egui::Context) {
        let mut need = self.model.shown(self.case);
        need.push(self.case);
        // (The lines on the ground take the cases displayed: these.)
        // Each section's own (per-section view): the case "Each section's
        // own case" solved once for the whole line, and the sections'
        // further display cases (the first is in that one solve).
        if self.model.cases_shown == crate::model::CasesShown::PerSection {
            need.extend(
                self.model
                    .line
                    .sections
                    .iter()
                    .flat_map(|s| self.model.section_cases(&s.id, self.case))
                    .filter(|k| *k != crate::own_case::OWN_CASE),
            );
            self.model.want_own(ctx);
        }
        // Its solve arrived: said in the status bar (solved in how long,
        // the sections not solved, or why not solved).
        let own_said = self.model.poll_own().then(|| {
            self.clearances.stale = true;
            self.refresh_views();
            crate::own_case::arrived_said(&self.model)
        });
        // A check result's case drawn on its spans.
        need.extend(self.model.result_case.as_ref().and_then(|r| r.case));
        // Properties' Solve all: every case, until all are in (for the
        // routes worked on, as the views solve).
        if self.solve_all {
            if (0..self.model.cases.len()).all(|k| self.model.drawn_up(k)) {
                self.solve_all = false;
            } else {
                need.extend(0..self.model.cases.len());
            }
        }
        // The project lines shown, in the same cases (from the line worked
        // on's solutions, only what differs solved again).
        self.model.want_others(&need, ctx);
        if self.model.poll_others() {
            self.view3d.dirty.insert(crate::scene::Layer::OtherLines);
        }
        // On a large line: what the views of the last frame show, solved in
        // these cases once they rest ([`crate::view_solves`]).
        let views = std::mem::take(&mut self.views);
        self.look
            .frame(&mut self.model, &views, &self.selection, ctx);
        self.model.want(need, ctx);
        // The cases an edit left to solve, once the edits have settled.
        self.model.catch_up(ctx);
        let (done, in_view) = self.model.poll_solved();
        if in_view {
            self.solved_in_view();
        }
        if !done.is_empty() {
            self.status = Some((format!("solved: {}", done.join(", ")), false));
            self.clearances.stale = true;
            self.refresh_views();
        }
        if let Some((text, error)) = own_said {
            self.status = Some(match (&self.status, done.is_empty()) {
                (Some((cases, e)), false) => (
                    format!(
                        "{cases}; {}",
                        text.strip_prefix("solved: ").unwrap_or(&text)
                    ),
                    error || *e,
                ),
                _ => (text, error),
            });
        }
    }

    /// A batch solved for the views came ([`crate::view_solves`]): what is
    /// drawn of the wires again. Nothing said in the status bar beside the
    /// count, no check out of date: the line and its cases are the same.
    fn solved_in_view(&mut self) {
        self.view3d.dirty.extend([
            Layer::Structures,
            Layer::Wires,
            Layer::OtherCases,
            Layer::Selection,
        ]);
        // (The profile when some of its spans waited.)
        if self
            .profile
            .not_calculated
            .iter()
            .any(|x| x.why == crate::worked_part::Why::NotYet)
        {
            self.profile.changed();
        }
    }

    /// Every frame: the lines on the ground beside the line round the
    /// weather cases displayed and the project lines displayed (the layer
    /// "Other project lines" shown; View › Lines on the ground beside the
    /// line), made when the cases, the line, its solutions, the project
    /// lines, the ground or the settings change, handed to the views.
    /// Display only. The other wind side of a windy case is solved in the
    /// background (`ctx` repainted when done; none: now).
    pub fn ground_lines_frame(&mut self, ctx: Option<&egui::Context>) {
        let projects = self.visible.contains(&Layer::OtherLines);
        if self.ground_lines.frame(
            &self.model,
            self.case,
            &self.model.ground_lines,
            projects,
            ctx,
        ) {
            self.view3d.ground_lines = self.ground_lines.drawn.clone();
            self.plan.ground_lines = self.ground_lines.drawn.clone();
            self.view3d.dirty.insert(Layer::GroundLines);
        }
        // The profile follows the layer's tick too.
        self.profile.ground_lines = self
            .ground_lines
            .drawn
            .clone()
            .filter(|_| self.visible.contains(&Layer::GroundLines));
    }

    /// On a network (phase 6), every frame: the context's tiles around
    /// `camera` (else the working set's first structure) asked for when
    /// the view moved to other tiles or a change touched them; the
    /// drawing made again when tiles came.
    fn context_frame(&mut self, camera: Option<[f64; 3]>) {
        // Joined again (Working set › Join again): the new connection, then
        // what the replica holds (only what differs comes back).
        let rejoined = self
            .model
            .remote
            .as_mut()
            .and_then(|r| r.network.as_mut())
            .and_then(|n| n.rejoin.as_ref()?.try_recv().ok());
        if let Some(result) = rejoined {
            let hold = self.model.session().map(ohl_server::client::hold);
            if let Some(r) = self.model.remote.as_mut() {
                if let Some(n) = r.network.as_mut() {
                    n.rejoin = None;
                    n.context.reset_asked();
                }
                match result {
                    Ok(j) => {
                        r.link = j.link;
                        self.model.server_tiles.again();
                        r.role = j.role;
                        r.peers = j.peers;
                        r.locks = j.locks;
                        r.closed = None;
                        if let Some(h) = hold
                            && let Err(e) = r.link.send(h)
                        {
                            r.closed = Some(e);
                        }
                    }
                    Err(e) => {
                        if e.contains(ohl_server::NOT_A_USER) {
                            self.model.server_tiles.not_allowed();
                        }
                        if let Some(n) = r.network.as_mut() {
                            n.note = Some((format!("joining again: {e}"), true));
                        }
                    }
                }
            }
        }
        let line = &self.model.line;
        let Some(r) = self.model.remote.as_mut() else {
            return;
        };
        let Some(n) = r.network.as_mut() else {
            return;
        };
        let Some(info) = &n.info else {
            return;
        };
        let at = camera.or_else(|| line.structures.first().map(|s| s.position));
        if let Some(at) = at {
            let want = crate::context_tiles::ContextTiles::around(
                [at[0], at[1]],
                info.grid_size,
                info.tile_level,
            );
            if let Some(tiles) = n.context.interest(want)
                && r.closed.is_none()
                && let Err(e) = r.link.send(ohl_server::ClientMsg::Interest {
                    routes: Vec::new(),
                    tiles,
                })
            {
                r.closed = Some(e);
            }
        }
        if n.context.revision != n.drawn {
            n.drawn = n.context.revision;
            let model = n.model.clone();
            // What the replica holds is drawn as the line, not again as
            // context.
            let own = |m: &str, kind: &str, id: &str| {
                m == model
                    && match kind {
                        "structure" => line.structure(id).is_some(),
                        "section" => line.sections.iter().any(|s| s.id == id),
                        "route" => line.routes.iter().any(|r| r.id == id),
                        _ => false,
                    }
            };
            let drawn = std::sync::Arc::new(n.context.drawn(&own));
            self.view3d.context = Some(drawn.clone());
            self.plan.context = Some(drawn);
            self.view3d.dirty.insert(Layer::Context);
        }
    }

    /// Server mode, every frame: what others did, what this user shows
    /// them, the locks of what they edit.
    pub fn remote_frame(&mut self) {
        if self.model.remote.is_none() {
            return;
        }
        if let Some(report) = self.model.poll_remote() {
            if !report.0.is_empty() {
                self.status = Some(report);
            }
            self.clearances.stale = true;
            self.refresh_views();
        }
        let changed = std::mem::take(&mut self.model.lines_changed);
        if !changed.is_empty() {
            if changed.iter().any(String::is_empty)
                && let Err(e) = self.model.reread_line()
            {
                self.status = Some((e, true));
            }
            self.model.refresh_lines(&changed);
            self.view3d.dirty.insert(Layer::OtherLines);
            self.refresh_views();
        }
        let presence = ohl_server::Presence {
            selection: self.selection.describe(),
            camera: self.view3d.camera.as_ref().map(|c| c.target),
        };
        self.context_frame(presence.camera);
        self.model.show_presence(presence);
        if let Some(r) = &self.model.remote {
            let peers: Vec<(String, [f64; 3])> = r
                .peers
                .iter()
                .filter(|p| p.user != r.link.user)
                .filter_map(|p| Some((p.user.clone(), p.presence.camera?)))
                .collect();
            if peers != self.plan.peers {
                self.plan.peers = peers;
            }
        }
        let line = self.model.project_line();
        let wanted = self
            .move_dialog
            .iter()
            .map(|d| ohl_server::lock_target(&line, ohl_session::Kind::Structure, &d.id))
            .collect();
        self.model.hold(wanted);
    }
}

/// A joined copy closed or let go: what it holds noted beside it — all
/// of it came from the server ([`crate::joined_copy`], V1-3), but for
/// backgrounds added to it.
fn note_joined(r: &Ready) {
    if r.model.remote.is_some()
        && let Ok(e) = &r.model.editing
    {
        match crate::joined_copy::Held::of(&e.session) {
            Ok(h) => crate::joined_copy::note_closed(&r.model.sources.file, h),
            Err(err) => log::warn!("noting the joined copy: {err}"),
        }
    }
}

impl eframe::App for App {
    /// The window closes: the project too (everything written into the
    /// project file, every connection to it closed: no -wal and -shm files
    /// left beside it), the server it hosts stops, and the working copies
    /// of its libraries go.
    fn on_exit(&mut self) {
        self.stop_hosting();
        self.close();
        crate::library_copies::closed(&crate::model::libraries_root());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("ahead-alone", self.ahead_alone.to_string());
        match &self.state {
            State::Ready(r) => {
                r.view3d.controls.save(storage);
                r.snaps.save(storage);
                r.hotbar.save(storage);
            }
            _ => {
                self.controls.save(storage);
                self.snaps.save(storage);
                self.hotbar.save(storage);
            }
        }
        self.quickbar.save(storage);
        crate::memory_limit::save(storage);
        crate::server_tiles::save(storage);
        ohl_io::cut_file::save();
        crate::calc_level::save(storage);
        self.lod.save(storage);
        crate::height_model::save(storage);
        self.palette.save(storage);
        self.recent.save(storage);
        self.plugins.save(storage);
        if let State::Ready(r) = &self.state {
            self.view_prefs
                .set(&r.model.sources.file, r.model.view_prefs());
        }
        self.view_prefs.save(storage);
        crate::style::save_scale(storage, self.ui_scale);
        self.snap_marker.save(storage, SNAP_MARKER_KEY);
        self.layer_groups.save(storage);
        crate::named_files::save(storage);
        storage.set_string("ecw-converter", crate::backgrounds::converter());
        storage.set_string(
            "class-scheme",
            self.default_class_scheme
                .as_ref()
                .map_or(String::new(), |p| p.display().to_string()),
        );
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(test)]
        crate::tests::note_colours::watch(ui.ctx());
        let _timed = crate::perf::span("app ui");
        // A large line's heavy work spread over the frames.
        crate::frame_work::begin(matches!(
            &self.state,
            State::Ready(r) if r.model.line.sections.len() > crate::frame_work::SPREAD_ABOVE
        ));
        // The look (once) and the UI scale (when chosen).
        if self.applied_scale != Some(self.ui_scale) {
            if self.applied_scale.is_none() {
                crate::style::apply(ui.ctx());
            }
            if ui.ctx().zoom_factor() != self.ui_scale {
                ui.ctx().set_zoom_factor(self.ui_scale);
            }
            self.applied_scale = Some(self.ui_scale);
        }
        self.snap_marker = ohl_ui::snap_marker::Settings::get(ui.ctx());
        // The navigation scheme's mouse, for the plan and the profile
        // (the 3D views read their own controls).
        match &self.state {
            State::Ready(r) => r.view3d.controls.mouse.set(ui.ctx()),
            _ => self.controls.mouse.set(ui.ctx()),
        }
        self.loading_frame();
        let file = self.sources.file.display().to_string();
        let ctx = ui.ctx().clone();
        // Escape while a 3D view holds the mouse: only freed, before
        // anything else sees the key.
        if let State::Ready(r) = &mut self.state {
            click_ground::escape_gives_up(&ctx, r);
            escape_frees_mouse(&ctx, r);
        }
        self.close_requested(&ctx);
        crate::files::file_keys(&ctx, &mut self.file_action);
        self.bare_menu(ui);
        match &mut self.state {
            State::Empty => {
                egui::CentralPanel::default().show(ui, |ui| {
                    crate::files::start_page(ui, &self.recent, &mut self.file_action);
                });
            }
            State::Loading { progress, .. } => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.heading(format!("Loading {file}"));
                    ui.spinner();
                    for p in progress.iter() {
                        ui.label(p);
                    }
                });
            }
            State::Failed(e) => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.heading(format!("Could not load {file}"));
                    crate::menu::error_label(ui, e.as_str());
                });
            }
            State::Structure(desk) => {
                desk.ui(ui, self.render_state.as_ref(), &mut self.ahead_alone)
            }
            State::Ready(_) => {
                self.ready_hooks(ui);
                let commands = self.ready_bars(ui, &ctx);
                let windows = crate::perf::span("plugins and windows");
                {
                    let _s = crate::perf::span("windows: plugins");
                    self.plugins_frame(ui, &ctx, commands);
                }
                {
                    let _s = crate::perf::span("windows: checks");
                    self.check_windows(&ctx);
                }
                {
                    let _s = crate::perf::span("windows: fields, strings, settings");
                    self.field_windows(&ctx);
                    self.string_windows(&ctx);
                    self.settings_windows(ui, &ctx);
                }
                drop(windows);
                self.dock_frame(ui, &ctx);
            }
        }
        self.app_windows(&ctx);
        // Every window drawn: one that opened in this frame frees a
        // captured mouse.
        if let State::Ready(r) = &mut self.state {
            free_mouse_for_new_window(&ctx, r);
        }
        // A list whose window is gone opens with Other routes closed.
        crate::object_list::close_gone(&ctx);
    }
}

/// The parts of a frame ([`eframe::App::ui`]). Those of a frame with a
/// model begin by taking it from the state (they are only called with
/// one).
impl App {
    /// A model being loaded: its progress taken, the model shown when it
    /// is there.
    fn loading_frame(&mut self) {
        if let State::Loading { rx, progress } = &mut self.state {
            let mut done = None;
            loop {
                match rx.try_recv() {
                    Ok(Message::Progress(p)) => progress.push(p),
                    Ok(Message::Done(r)) => done = Some(r),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        if done.is_none() {
                            done = Some(Err("loading stopped (see the terminal)".into()));
                        }
                        break;
                    }
                }
            }
            match done {
                Some(Ok(mut model)) => {
                    let mut kept = None;
                    if let Some(remote) = self.pending_remote.take() {
                        kept = remote.kept.clone();
                        model.attach(*remote);
                    }
                    let mut ready = Ready::new(*model);
                    // What the project names and is not read: said, as its
                    // results are others without it.
                    if let Some(said) = &ready.model.not_read {
                        ready.status = Some((said.clone(), true));
                    }
                    // The copy of the last join kept (V1-3): said.
                    if let Some(k) = kept {
                        log::warn!("{}", k.message());
                        ready.status = Some((k.message(), false));
                    }
                    ready.catalogue_strings();
                    // An offline working set notes the plugins it is
                    // worked on with (2026-12-08).
                    let _ = self.plugins.publish_haves();
                    if let Some(s) = ready.model.session()
                        && let Err(e) = crate::network_offline::record_offline_plugins(s)
                    {
                        log::warn!("offline working set's plugins: {e}");
                    }
                    ready.view3d.controls = self.controls.clone();
                    ready.snaps = self.snaps.clone();
                    ready.hotbar = self.hotbar.clone();
                    // A line without structures yet: what it needs next.
                    if ready.model.line.structures.is_empty() {
                        open_page(&mut self.dock, Tab::NextSteps);
                    }
                    self.state = State::Ready(Box::new(ready));
                }
                Some(Err(e)) => self.state = State::Failed(e),
                None => {}
            }
        }
    }

    /// Without a model: only the File and Help menus.
    fn bare_menu(&mut self, ui: &mut egui::Ui) {
        if !matches!(self.state, State::Ready(_)) {
            // Only the File menu without a model.
            let bar = egui::Panel::top("top").show(ui, |ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    crate::files::file_menu(
                        ui,
                        &self.recent,
                        None,
                        crate::files::Shared::No,
                        &mut self.file_action,
                        |_| {},
                    );
                    ui.menu_button("Help", |ui| {
                        crate::help::manual_entries(ui, &mut self.help_status);
                        if ui.button(format!("About {}", crate::APP_NAME)).clicked() {
                            self.about = true;
                            ui.close();
                        }
                    });
                    if let Some((text, error)) = &self.help_status {
                        let t = egui::RichText::new(text).small();
                        if *error {
                            crate::menu::error_label(ui, t);
                        } else {
                            ui.label(t.weak());
                        }
                    }
                });
            });
            crate::menu::bar_drawn(ui.ctx(), bar.response.rect);
        }
    }

    /// A model's per-frame hooks: what is solved, the keys, the popups,
    /// the tool windows.
    fn ready_hooks(&mut self, ui: &egui::Ui) {
        let State::Ready(ready) = &mut self.state else {
            return;
        };
        ready.captured_before = ready.view3d.captured;
        ready.escape_busy = escape_busy(ui.ctx(), ready);
        let hooks = crate::perf::span("frame hooks");
        ready.remote_frame();
        ready.model.server_tiles.frame(&ready.model, ui.ctx());
        crate::case_ticks::follow(ready);
        // The line worked on and its uncommitted changes: counted
        // again only when the project changed.
        {
            let _t = crate::perf::span("hooks: line status");
            ready.line_status.refresh(&ready.model);
        }
        {
            let _t = crate::perf::span("hooks: solving");
            ready.solving_frame(ui.ctx());
        }
        {
            let _t = crate::perf::span("hooks: library copies");
            ready.library_copies_frame();
        }
        {
            let _t = crate::perf::span("hooks: left behind");
            crate::left_behind::frame(ready);
        }
        ready.structure_apps_frame(ui.ctx());
        if ready
            .types_looked
            .is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(30))
        {
            ready.types_looked = Some(std::time::Instant::now());
            ready.model.let_types_go();
        }
        if ready.model_files.frame(&ready.model.model_files, ui.ctx()) {
            ready.model.model_files_changed();
            ready.clearances.stale = true;
            let text = "a structure type's file changed on the disk: its drawn bodies made again";
            log::info!("{text}");
            ready.status = Some((text.to_owned(), false));
        }
        crate::structure_app::report_window(ui.ctx(), &mut ready.structure_apps);
        crate::left_behind::window(ui.ctx(), ready);
        history_window(ui.ctx(), ready);
        crate::versions::window(ui.ctx(), ready);
        goto_key(ui.ctx(), ready);
        cut_key(ui.ctx(), ready);
        edit_keys(ui.ctx(), ready);
        {
            let _t = crate::perf::span("hooks: clearances");
            clearance_frame(ui.ctx(), ready);
            // A result's weather case on its spans: until the
            // selection or its window changes.
            ready.result_case_frame();
        }
        {
            let _t = crate::perf::span("hooks: popups");
            popups(ui.ctx(), ready);
        }
        crate::dockable::begin_frame(ui.ctx());
        {
            let _t = crate::perf::span("hooks: tool windows");
            // The plugins' class schemes, offered beside a file.
            if let Some(d) = &mut ready.survey_import {
                d.plugin_schemes = self.plugins.class_schemes();
            }
            tool_windows(ui.ctx(), ready, self.render_state.as_ref());
        }
        drop(hooks);
    }

    /// The status bar, the notices and the menu bar; the commands the
    /// menus and the quick bar ask for.
    fn ready_bars(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Vec<crate::menu::Command> {
        let State::Ready(ready) = &mut self.state else {
            return Vec::new();
        };
        let bars = crate::perf::span("status and menus");
        status_bar(ui, ready);
        // The message also as a notice (errors stay until closed); not what
        // the small window about a route not ticked says already.
        // One that something is not on the safe side or not checked is red and
        // stays as an error does.
        let said = ready.status.as_ref().filter(|s| !ready.asked_instead(s));
        let said = said.map(|(t, error)| (t.clone(), *error || ohl_document::is_warning(t)));
        self.notices
            .observe_with(&said, ctx.input(|i| i.time), crate::notices::plain);
        self.notices.ui(ctx, crate::notices::TICK);
        let mut commands: Vec<crate::menu::Command> = Vec::new();
        let bar = egui::Panel::top("top").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                let path = ready.model.sources.file.clone();
                let shared = match (&ready.model.remote, &self.hosting) {
                    (None, _) => crate::files::Shared::No,
                    (Some(_), Some(_)) => crate::files::Shared::Hosting,
                    (Some(_), None) => crate::files::Shared::Joined,
                };
                crate::files::file_menu(
                    ui,
                    &self.recent,
                    Some(&path),
                    shared,
                    &mut self.file_action,
                    |ui| file_entries(ui, ready, &mut commands),
                );
                menus(
                    ui,
                    ready,
                    &mut self.dock,
                    &mut commands,
                    &mut self.customize,
                    &mut self.about,
                    &mut self.ui_scale,
                );
                // The quick bar right of the menus (Undo, Redo,
                // Save first), as in OHL-Structure: icon buttons
                // set apart from the menus.
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(4.0);
                if let Some(c) = self.quickbar.ui(ui) {
                    commands.push(c);
                }
                if ui
                    .small_button("⚙")
                    .on_hover_text("Customize the quick bar")
                    .clicked()
                {
                    self.customize = true;
                }
            });
            ui.horizontal(|ui| {
                ui.strong(&ready.model.line.name);
                ui.separator();
                ui.label(ready.selection.describe());
            });
        });
        crate::menu::bar_drawn(ctx, bar.response.rect);
        drop(bars);
        commands
    }

    /// The commands run, what the plugins ask and give, and the windows
    /// that read them.
    fn plugins_frame(
        &mut self,
        ui: &egui::Ui,
        ctx: &egui::Context,
        commands: Vec<crate::menu::Command>,
    ) {
        let State::Ready(ready) = &mut self.state else {
            return;
        };
        for c in commands {
            run_command(ui.ctx(), ready, &mut self.dock, c);
        }
        match ready.plugin_request.take() {
            Some(PluginRequest::Manager) => {
                self.plugins.open = true;
                self.plugins.refresh();
            }
            Some(PluginRequest::Import) => self.plugins.open_window(false),
            Some(PluginRequest::Export) => self.plugins.open_window(true),
            None => {}
        }
        for (what, arg) in ready.console.poll(ctx) {
            let answer = crate::python::serve(ready, &what, &arg);
            crate::python::answer(answer);
        }
        if ready.surfaces.open {
            self.plugins.want_formats();
        }
        if let Some(line) = self.plugins.poll(ctx) {
            ready.perform(crate::edit::Action::Command {
                what: format!("imported {}", line.name),
                command: ohl_session::Command::ReplaceLine { line },
            });
        }
        if let Some(said) = self.plugins.exported.take() {
            ready.status = Some(said);
        }
        self.plugins.manager_ui(ctx);
        // 2026-12-08: the Plugin manager marks what the project joined
        // requires; hosting, the People page's change of the plugin set is
        // carried out on the server.
        self.plugins.required = ready
            .model
            .remote
            .as_ref()
            .and_then(|r| r.plugins.as_ref())
            .map(|s| s.required.clone())
            .unwrap_or_default();
        if let (Some(server), Some(r)) = (&self.hosting, ready.model.remote.as_mut())
            && let Some(change) = r.plugin_change.take()
        {
            match server.plugin_set(None, None, change) {
                Ok(v) => r.plugin_view = Some(v),
                Err(e) => ready.status = Some((format!("the plugin set: {e}"), true)),
            }
        }
        // The plugins' table columns (installed, removed, turned
        // on or off).
        let columns = self.plugins.table_columns();
        if ready.model.plugin_columns != columns {
            ready.model.plugin_columns = columns;
        }
        ready.model.set_check_plugins(self.plugins.check_dirs());
        ready.drawings.set_template_plugins(
            self.plugins.sheet_template_dirs(),
            crate::preset_edits::of_model(&ready.model).0,
        );
        if let Some((plugin, dir)) = self.plugins.edit_presets.take() {
            ready.preset_editor.open_on(&plugin, Some(dir));
        }
        crate::codes::window(ctx, ready, &self.plugins);
        crate::line_cases_window::window(ctx, ready, &self.plugins);
        crate::line_foundations::window(ctx, ready);
        crate::preset_edits::window(ctx, ready, &self.plugins);
        crate::import_into::window(ctx, ready, &mut self.plugins);
        crate::join_routes::window(ctx, ready);
        crate::wire_colours::window(ctx, ready, &self.plugins);
    }

    /// The check windows: galloping and the wire fit, vegetation, the
    /// safety volumes, the checks that were pages, the clearances, the
    /// wire tensions, lightning, ice shedding.
    fn check_windows(&mut self, ctx: &egui::Context) {
        let State::Ready(ready) = &mut self.state else {
            return;
        };
        let galloping = ready.galloping.ui(ctx, &ready.model);
        // Its user guide ↗: the window's own page, at its section.
        if let Some(anchor) = ready.galloping.guide.take() {
            let (page, anchor) = crate::galloping::guide(anchor);
            ready.status = Some(crate::help::section_opened(page, anchor));
        }
        let wirefit = ready.wirefit.ui(ctx, &ready.model);
        ready.wirefit.take_scan_times(&mut ready.model);
        if let Some(target) = galloping {
            // The span drawn in the results' weather case.
            ready.go_to(target.clone());
            if let Some(case) = ready.galloping.result_case() {
                ready.show_check_case(crate::dockable::Panel::Galloping, target, &case);
            }
        } else if let Some(target) = wirefit {
            ready.go_to(target);
        }
        // The vegetation panel (its plugin presets read once).
        if ready.vegetation.open
            || ready.safety_volume.open
            || ready.vertical_clearances.open
            || ready.radial_clearances.open
            || ready.wire_tensions.open
            || ready.lightning.open
            || ready.ice_shedding.open
            || ready.string_checks.open
            || ready.internal_clearances.open
            || ready.clearances.open
        {
            crate::rule_editor::ensure_presets(ctx, ready, &self.plugins);
        }
        let out = ready.vegetation.ui(
            ctx,
            &ready.model,
            &ready.rule_editor.presets.list,
            &mut self.palette,
        );
        crate::vegetation::handle(ready, out);
        // Its report drawn on its layers while the panel is open,
        // taken off once it is closed.
        if let Some(overlay) = ready.vegetation.overlay_change(&ready.model) {
            let lines = ready.vegetation.isoclearance_lines();
            ready.drawings.set_isoclearance(lines);
            ready.view3d.vegetation = overlay.clone();
            ready.plan.vegetation = overlay.clone();
            ready.profile.set_vegetation(overlay);
            ready.view3d.dirty.extend(crate::vegetation::LAYERS);
        }
        // The safety volumes: drawn while the window is open.
        let out = ready
            .safety_volume
            .ui(ctx, &ready.model, &ready.rule_editor.presets.list);
        crate::safety_volume::handle(ready, out);
        if let Some(overlay) = ready.safety_volume.overlay_change() {
            ready.view3d.safety_volume = overlay.clone();
            ready.plan.safety_volume = overlay;
            ready.view3d.dirty.insert(Layer::SafetyVolume);
        }
        // The checks that were pages: windows like every check
        // window (decided 2026-10-27), docked with their 📌.
        check_page_windows(ctx, ready);
        // The line of a result gone with its window (or a new run,
        // a report opened: no result picked).
        let window = match ready.view3d.measure_from {
            crate::phase_distance::Kind::Span => &ready.phase_distance,
            crate::phase_distance::Kind::UnequalWind => &ready.unequal_wind,
        };
        let closed = !window.open;
        if (ready.view3d.measure.is_some() || !ready.view3d.measure_wires.is_empty())
            && (closed || window.picked.is_none())
        {
            ready.view3d.measure = None;
            ready.view3d.measure_wires.clear();
        }
        // Every pair below z gone with its window (given again when it
        // opens).
        for (k, w) in [&mut ready.phase_distance, &mut ready.unequal_wind]
            .into_iter()
            .enumerate()
        {
            if !w.open && !ready.view3d.measure_all[k].is_empty() {
                ready.view3d.measure_all[k] = Default::default();
                w.all_sent = None;
            }
        }
        for (measure, out) in [
            (
                ohl_clearance::Measure::Vertical,
                ready.vertical_clearances.ui(
                    ctx,
                    &mut ready.model,
                    &ready.rule_editor.presets.list,
                ),
            ),
            (
                ohl_clearance::Measure::Radial,
                ready
                    .radial_clearances
                    .ui(ctx, &mut ready.model, &ready.rule_editor.presets.list),
            ),
        ] {
            clearance_zone_out(ready, measure, out);
        }
        let out = ready
            .wire_tensions
            .ui(ctx, &mut ready.model, &ready.rule_editor.presets.list);
        wire_tensions_out(ready, out);
        let out = ready
            .lightning
            .ui(ctx, &mut ready.model, &ready.rule_editor.presets.list);
        crate::lightning::handle(ready, out);
        let out = ready
            .ice_shedding
            .ui(ctx, &mut ready.model, &ready.rule_editor.presets.list);
        crate::ice_shedding::handle(ready, out);
    }

    /// The field windows: what is kept, the windows, the buildings handed
    /// over, the runs saved, what their results ask, the cuts' panels and
    /// the overlays.
    fn field_windows(&mut self, ctx: &egui::Context) {
        let State::Ready(ready) = &mut self.state else {
            return;
        };
        ready.magnetic_field.keep(&mut ready.model, ctx);
        ready.electric_field.keep(&mut ready.model, ctx);
        ready.building_fields.keep(&mut ready.model, ctx);
        ready.galloping.keep(&mut ready.model, ctx);
        ready.wirefit.keep(&mut ready.model, ctx);
        ready.vegetation.keep(&mut ready.model, ctx);
        ready.safety_volume.keep(&mut ready.model, ctx);
        ready.loads.keep(&mut ready.model, ctx);
        ready.phase_distance.keep(&mut ready.model, ctx);
        ready.unequal_wind.keep(&mut ready.model, ctx);
        ready.magnetic_field.ui(ctx, &ready.model);
        ready.electric_field.ui(ctx, &ready.model);
        // A heading's user guide ↗: the window's own page, at its section.
        for (page, anchor) in [
            (
                crate::magnetic_field::GUIDE,
                ready.magnetic_field.common.guide.take(),
            ),
            (
                crate::electric_field::GUIDE,
                ready.electric_field.common.guide.take(),
            ),
        ] {
            if let Some(anchor) = anchor {
                ready.status = Some(crate::help::section_opened(page, anchor));
            }
        }
        ready
            .building_fields
            .ui(ctx, &ready.model, &self.plugins.field_preset_dirs());
        // The buildings' cuts and places handed to the field
        // windows (2026-11-03), run there.
        if let Some(h) = ready.building_fields.hand_over.take() {
            for (w, limit) in [(0, h.limits.0), (1, h.limits.1)] {
                if w == 0 {
                    ready.magnetic_field.set_buildings(Some(h.preset.clone()));
                    if limit.is_some() {
                        ready.magnetic_field.set_limit(limit);
                    }
                    ready.magnetic_field.show(h.case);
                } else {
                    ready.electric_field.set_buildings(Some(h.preset.clone()));
                    if limit.is_some() {
                        ready.electric_field.set_limit(limit);
                    }
                    ready.electric_field.show(h.case);
                }
            }
        }
        // A run saved in Performed checks (2026-11-01).
        for apply in [
            ready.magnetic_field.apply.take(),
            ready.electric_field.apply.take(),
        ]
        .into_iter()
        .flatten()
        {
            let (what, command) = apply;
            ready.perform(crate::edit::Action::Command { what, command });
        }
        // What their Results ask (decided 2026-10-31): a cut opened
        // in a cross-section panel, the 3D view turned to a volume.
        for (requests, layer) in [
            (
                std::mem::take(&mut ready.magnetic_field.requests),
                Layer::MagneticField,
            ),
            (
                std::mem::take(&mut ready.electric_field.requests),
                Layer::ElectricField,
            ),
        ] {
            for r in requests {
                field_request(ready, r, layer);
            }
        }
        // The field in the cross-section panels open, and its
        // drawing in the views while the window is open.
        let panels: Vec<_> = ready
            .xsections
            .views
            .values()
            .filter_map(|v| Some((v.placed.as_ref()?.plane, v.spec.width, v.heights?)))
            .collect();
        ready
            .magnetic_field
            .panel_cuts(panels.clone(), &ready.model, ctx);
        ready.electric_field.panel_cuts(panels, &ready.model, ctx);
        if let Some(overlay) = ready.magnetic_field.overlay_change(&ready.model) {
            ready.view3d.magnetic_field = overlay.clone();
            ready.plan.magnetic_field = overlay;
            ready.view3d.dirty.insert(Layer::MagneticField);
        }
        if let Some(overlay) = ready.electric_field.overlay_change(&ready.model) {
            ready.view3d.electric_field = overlay.clone();
            ready.plan.electric_field = overlay;
            ready.view3d.dirty.insert(Layer::ElectricField);
        }
    }

    /// The line parameters, the string checks and the internal
    /// clearances; the layers of results out of date dimmed.
    fn string_windows(&mut self, ctx: &egui::Context) {
        let State::Ready(ready) = &mut self.state else {
            return;
        };
        let out = ready.line_parameters.ui(ctx, &ready.model);
        if let Some(spans) = out.select {
            ready.go_to_all(spans);
        }
        if let Some(settings) = out.settings {
            let command =
                crate::route_parameters::route_command(&ready.model, |p| p.electrical = settings)
                    .unwrap_or_else(|| {
                        ready
                            .model
                            .editing
                            .as_ref()
                            .map(|e| e.session.electrical_command(settings))
                            .map_err(Clone::clone)
                    });
            if let Ok(command) = command {
                ready.perform(crate::edit::Action::Command {
                    what: "electrical settings".into(),
                    command,
                });
            }
        }
        let out = ready
            .string_checks
            .ui(ctx, &mut ready.model, &ready.rule_editor.presets.list);
        string_checks_out(ready, out);
        let out =
            ready
                .internal_clearances
                .ui(ctx, &mut ready.model, &ready.rule_editor.presets.list);
        internal_clearances_out(ready, out);
        // Layers drawn from results out of date: dimmed.
        crate::revision::frame(ready);
        // The reference state of the structures: a solve kept, its
        // bodies drawn deflected.
        crate::structure_reference::frame(ready, ctx);
    }

    /// The LiDAR classes, the surfaces, the plugins' formats, a project
    /// or a page asked for, the quick bar's customizing.
    fn settings_windows(&mut self, ui: &egui::Ui, ctx: &egui::Context) {
        let State::Ready(ready) = &mut self.state else {
            return;
        };
        // An area drawn in the plan: the Survey points window's (opened on
        // it when the ground keeps survey points).
        if let Some(area) = ready.plan.area_done.take()
            && (ready.survey_points.is_some()
                || ready
                    .model
                    .survey
                    .as_ref()
                    .is_some_and(|s| s.kept.is_some()))
        {
            ready
                .survey_points
                .get_or_insert_with(Default::default)
                .take_area(area);
        }
        // The profile between two points: the plan's two clicks taken, its
        // cut drawn in the plan while open.
        if let Some(ends) = ready.plan.two_done.take()
            && let Some(w) = &mut ready.profile_window
        {
            w.take(ends);
        }
        if let Some(mut w) = ready.profile_window.take() {
            let mut open = true;
            if w.ui(ctx, &mut open, &ready.model, ready.case).is_some() {
                ready.plan.two_points = Some(Vec::new());
            }
            if ready.plan.two_points.is_none() {
                w.picking = false;
            }
            ready.plan.profile_line = w.ends.filter(|_| open);
            if open {
                ready.profile_window = Some(w);
            } else {
                ready.plan.two_points = None;
            }
        }
        if let Some(mut w) = ready.contours_window.take() {
            let mut open = true;
            let shown = ready.visible.contains(&Layer::Contours);
            match w.ui(
                ctx,
                &mut open,
                &ready.model,
                &mut ready.contour_settings,
                &ready.contours,
                shown,
            ) {
                Some(crate::contours::Asked::Show(on)) => {
                    if on {
                        ready.visible.insert(Layer::Contours);
                    } else {
                        ready.visible.remove(&Layer::Contours);
                    }
                }
                Some(crate::contours::Asked::Write(path)) => {
                    if let Some(d) = &ready.contours.drawn {
                        let crs = ohl_lidar::crs::ProjectCrs::of_line(Some(&ready.model.line), "")
                            .horizontal;
                        w.status = Some(match crate::contours::write(d, &path, &crs) {
                            Ok(s) => (s, false),
                            Err(e) => (e, true),
                        });
                    }
                }
                None => {}
            }
            if open {
                ready.contours_window = Some(w);
            }
        }
        if let Some(mut w) = ready.survey_points.take() {
            let mut open = true;
            if let Some((what, command)) = w.ui(ctx, &mut open, &ready.model) {
                let ground_was = ready.model.ground.as_ref().map(std::sync::Arc::as_ptr);
                w.status = Some(match ready.model.apply(&what, command) {
                    Ok(_) => (format!("{what} — one step, Undo takes it back"), false),
                    Err(e) => (e.to_string(), true),
                });
                if ready.model.ground.as_ref().map(std::sync::Arc::as_ptr) != ground_was {
                    ready.view3d.dirty.insert(Layer::Ground);
                    ready.clearances.stale = true;
                }
                ready.xsections.invalidate();
                ready.refresh_views();
            }
            if open {
                ready.survey_points = Some(w);
            }
        }
        if let Some(mut w) = ready.class_window.take() {
            let mut open = true;
            let default = self.default_class_scheme.clone();
            let schemes = self.plugins.class_schemes();
            let classes_was = crate::revision::scheme_hash(&ready.model.scheme);
            let ground_classes_was = ready.model.scheme.codes_with_role("ground");
            let action = w.ui(ctx, &mut open, &mut ready.model, default.as_ref(), &schemes);
            if let Some(a) = action {
                use crate::class_colors::ClassAction;
                let ground_was = ready.model.ground.as_ref().map(std::sync::Arc::as_ptr);
                let chosen = match a {
                    ClassAction::Recolor => None,
                    ClassAction::SurveyCodes => {
                        // A code being typed may match nothing yet: the
                        // survey sorted again on every change (ms).
                        if let Err(e) = ready.model.apply_survey_codes() {
                            w.status = Some((e, true));
                        }
                        None
                    }
                    ClassAction::UseForProject(p) => Some(p),
                    ClassAction::UseForAll(p) => {
                        self.default_class_scheme = p.clone();
                        Some(p)
                    }
                };
                if let Some(p) = chosen {
                    match ready.model.use_class_scheme(p) {
                        Ok(()) => w.dirty = false,
                        Err(e) => w.status = Some((e, true)),
                    }
                }
                ready.view3d.recolor_points();
                crate::lidar_edit::scheme_changed(ready, &ground_classes_was);
                // What the classes and codes mean, not their colours: the
                // rules' targets are others (2026-12-24).
                if crate::revision::scheme_hash(&ready.model.scheme) != classes_was {
                    ready.clearances.stale = true;
                }
                // The survey's ground sorted again by its codes (O28).
                if ready.model.ground.as_ref().map(std::sync::Arc::as_ptr) != ground_was {
                    ready.view3d.dirty.insert(Layer::Ground);
                    ready.clearances.stale = true;
                }
                ready.xsections.invalidate();
                ready.refresh_views();
            }
            if open {
                ready.class_window = Some(w);
            }
        }
        let ground_was = ready.model.ground.as_ref().map(std::sync::Arc::as_ptr);
        let mut ground_shown = ready.visible.contains(&Layer::Ground);
        let shown_before = ground_shown;
        if ready
            .surfaces
            .ui(ctx, &mut ready.model, &mut self.plugins, &mut ground_shown)
        {
            // A new ground is shown; the tick shows or hides it.
            let new_ground = ready.model.ground.as_ref().map(std::sync::Arc::as_ptr) != ground_was;
            if new_ground || (ground_shown && !shown_before) {
                ready.visible.insert(Layer::Ground);
            } else if !ground_shown && shown_before {
                ready.visible.remove(&Layer::Ground);
            }
            if !ready.model.other_surfaces.is_empty() {
                ready.visible.insert(Layer::Surfaces);
            }
            // The surfaces themselves are drawn again (the other
            // layers follow them: draped alignments, clearances).
            ready.view3d.dirty.insert(Layer::Ground);
            ready.view3d.dirty.insert(Layer::Surfaces);
            ready.clearances.stale = true;
            ready.xsections.invalidate();
            ready.refresh_views();
        }
        if ready.model.surface_read.is_some() {
            ready.clearances.stale = true;
        }
        let editable = ready.model.can_edit().map_err(|e| e.to_string());
        self.plugins.format_ui(ctx, &mut ready.model, editable);
        if let Some(path) = ready.open_project.take() {
            self.file_action = Some(crate::files::FileAction::Open(Some(path)));
        } else if std::mem::take(&mut ready.reopen) {
            self.file_action = Some(crate::files::FileAction::Open(Some(
                ready.model.sources.file.clone(),
            )));
        }
        if let Some(tab) = crate::menu::take_page_request(ctx) {
            ready.release_mouse = true;
            open_page(&mut self.dock, tab);
        }
        if let Some((tab, filter)) = ready.open_page.take() {
            open_page(&mut self.dock, tab);
            if let (Tab::Table(k), Some(f)) = (tab, filter) {
                ready.tables.entry(k).or_default().filter = f;
            }
        }
        if self.customize {
            let mut open = true;
            crate::menu::window("Customize the quick bar")
                .open(&mut open)
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    crate::help::guide_button(
                        ui,
                        "Customize the quick bar",
                        crate::menu::CUSTOMIZE_HELP,
                    );
                    self.quickbar.customize_ui(ui);
                });
            self.customize = open;
        }
    }

    /// The dock with its pages, and what follows them: the right-click's
    /// menu, Escape, the pages moved, the cuts' panels.
    fn dock_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let State::Ready(ready) = &mut self.state else {
            return;
        };
        sync_docked(ctx, &mut self.dock);
        // The structure being edited: its handles in the 3D view.
        let dock = &self.dock;
        ready.view3d.handles.target = ready.handle_target(|t| dock.find_tab(t).is_some());
        ready.ground_lines_frame(Some(ctx));
        // Contour lines (O37 part 2): made while shown or their window is
        // open.
        if (ready.visible.contains(&Layer::Contours) || ready.contours_window.is_some())
            && ready
                .contours
                .frame(&ready.model, &ready.contour_settings, ctx)
        {
            ready.plan.contours = ready.contours.drawn.clone();
        }
        // The cuts' panels: what the main view rebuilds, rebuilt;
        // their slabs outlined in the main view.
        ready.xsections.hand_on(&mut ready.view3d);
        ready.view3d.cut_outlines = ready.xsections.outlines();
        let _dock = crate::perf::span("dock");
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                DockArea::new(&mut self.dock)
                    .show_close_buttons(true)
                    .show_leaf_close_all_buttons(false)
                    .show_inside(
                        ui,
                        &mut Viewer {
                            ready,
                            ctx: ctx.clone(),
                            rs: self.render_state.as_ref(),
                            lod: &mut self.lod,
                            palette: &mut self.palette,
                            layer_groups: &mut self.layer_groups,
                            scripts: self.plugins.python_scripts(),
                        },
                    );
            });
        // A right-click's menu; Escape with nothing else to give
        // up: back to Select.
        context_menu_window(ctx, ready);
        escape_to_select(ctx, ready);
        for (tab, place) in std::mem::take(&mut ready.dock_moves) {
            move_page(&mut self.dock, tab, place);
        }
        // Changes made while the pages were drawn: the cuts' panels
        // follow in the next frame.
        if ready.xsections.hand_on(&mut ready.view3d) {
            ctx.request_repaint();
        }
    }

    /// The windows of the application itself: About, the File menu's
    /// windows and actions, the plugin manager without a project.
    fn app_windows(&mut self, ctx: &egui::Context) {
        if self.about {
            let mut open = true;
            crate::menu::window(format!("About {}", crate::APP_NAME))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .show(ctx, crate::help::about_ui);
            self.about = open;
        }
        // 2026-12-08: this program's plugins published for the joins;
        // reported again to the server of the project joined when they
        // changed (installed, turned on, allowed).
        if self.plugins.publish_haves()
            && let State::Ready(r) = &mut self.state
        {
            r.model.report_plugins();
            if let Some(s) = r.model.session()
                && let Err(e) = crate::network_offline::record_offline_plugins(s)
            {
                log::warn!("offline working set's plugins: {e}");
            }
        }
        // The File menu's windows and actions.
        self.share_windows(ctx);
        self.import_project_windows(ctx);
        // The plugin manager without a project (the start screen's
        // Plugins…): with one, it is drawn with the project's windows.
        if !matches!(self.state, State::Ready(_)) && self.plugins.open {
            let _ = self.plugins.poll(ctx);
            self.plugins.manager_ui(ctx);
        }
        if let Some(np) = &mut self.new_project {
            let mut open = true;
            if let Some(path) = np.ui(ctx, &mut open) {
                self.new_project = None;
                self.file_action = Some(crate::files::FileAction::Open(Some(path)));
            } else if !open {
                self.new_project = None;
            }
        }
        if let Some(action) = self.confirm_discard.clone() {
            let lost = self.unsaved();
            let mut choice = None;
            crate::menu::window("Unsaved changes")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    crate::help::guide_button(ui, "Unsaved changes", crate::files::UNSAVED_HELP);
                    ui.label("These changes are not saved:");
                    for l in &lost {
                        ui.label(format!("• {l}"));
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Discard them").clicked() {
                            choice = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            choice = Some(false);
                        }
                    });
                });
            match choice {
                Some(true) => {
                    self.confirm_discard = None;
                    self.file_action(ctx, action, true);
                }
                Some(false) => self.confirm_discard = None,
                None => {}
            }
        }
        self.stop_hosting_window(ctx);
        if let Some(action) = self.file_action.take() {
            self.file_action(ctx, action, false);
            // Its window or the next state shows now, not at the next input.
            ctx.request_repaint();
        }
    }
}

/// The help of the status bar's "Working on route …".
const ROUTES_CHOSEN_HELP: &str = "This project is large, and no choice of yours is kept on this \
     computer: only these routes are calculated, the others are drawn faded, not calculated. \
     Click, and tick the routes you work on (or All): your choice is kept on this \
     computer. A check, sheet, report or export calculates what it covers first, whatever is \
     ticked.";

/// What waits for the ground of the LiDAR points.
const GROUND_WAITS: &str = "The checks, the drawings and the edits wait for the ground: nothing is calculated without it. \
     Moving the views, selecting, and choosing the routes worked on do not wait.";

/// The status bar: who edits, the line's status, what is being solved, a
/// measuring tool's readout, the last message.
fn status_bar(ui: &mut egui::Ui, ready: &mut Ready) {
    egui::Panel::bottom("status").show(ui, |ui| {
        ui.horizontal(|ui| {
            match ready.model.may_write() {
                Ok(()) => ui.label(
                    egui::RichText::new(format!(
                        "editing as {}",
                        ready.model.editing.as_ref().map_or("", |e| e.user.as_str())
                    ))
                    .small(),
                ),
                Err(why) => ui.label(egui::RichText::new(format!("read-only: {why}")).small()),
            };
            if ready.line_status.in_project() {
                ui.separator();
                // (A few named: a network's choice may be long.)
                let ticked = ready.model.working_on().map(|rs| {
                    let word = if rs.len() == 1 { "route" } else { "routes" };
                    format!("{word} {}", crate::first_routes::named(rs))
                });
                match crate::line_status::chip(ui, &ready.line_status, ticked.as_deref()) {
                    Some(crate::line_status::Chip::WorkingOn) => ready.open_working_on(),
                    Some(crate::line_status::Chip::Commit) => ready.versions.open_commit(),
                    None => {}
                }
            }
            // The routes worked on when the program chose them (a large
            // project opened without a choice of this user): until the
            // user chooses.
            let mut open = false;
            if let Some(said) = &ready.model.routes_chosen_for_you {
                ui.separator();
                let label = egui::Label::new(egui::RichText::new(said).small().strong())
                    .sense(egui::Sense::click());
                if ui
                    .add(label)
                    .on_hover_text(ROUTES_CHOSEN_HELP)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    open = true;
                }
            }
            if open {
                ready.open_working_on();
            }
            // The weather cases being solved, and the case "Each
            // section's own case" with its running time (2026-12-09: it
            // was said only in its window, closed by Apply).
            let own = crate::own_case::solving_said(&ready.model);
            if !ready.model.solving.is_empty() || own.is_some() {
                ui.separator();
                ui.spinner();
                let names: Vec<String> = ready
                    .model
                    .solving
                    .iter()
                    .filter_map(|run| ready.model.cases.get(run.case))
                    .map(|c| c.case.name.clone())
                    .chain(own)
                    .collect();
                ui.label(egui::RichText::new(format!("solving {}…", names.join(", "))).small());
            }
            // A large line: how much is solved for the view.
            if let Some(said) = ready.model.view_words(ready.case) {
                ui.separator();
                ui.label(egui::RichText::new(said).small())
                    .on_hover_text(crate::view_solves::HELP);
            }
            // The ground of the LiDAR points being made.
            if ready.model.ground_not_chosen {
                ui.separator();
                let text = egui::RichText::new("no ground chosen")
                    .small()
                    .color(ui.visuals().error_fg_color);
                let why = crate::check_ground::not_chosen(&ready.model).unwrap_or_default();
                if ui.link(text).on_hover_text(why).clicked() {
                    ready.surfaces.show(&ready.model);
                }
            }
            match &ready.model.ground_wait {
                Some(crate::model::GroundWait::Making) => {
                    ui.separator();
                    ui.spinner();
                    ui.label(
                        egui::RichText::new("making the ground from the LiDAR points…").small(),
                    )
                    .on_hover_text(GROUND_WAITS);
                }
                Some(w @ crate::model::GroundWait::Failed(_)) => {
                    ui.separator();
                    crate::menu::error_label(ui, egui::RichText::new("no ground").small())
                        .on_hover_text(format!("{}. {GROUND_WAITS}", w.words()));
                }
                None => {}
            }
            crate::cloud_choice::status(ui, ready);
            crate::cloud_counts::status(ui, ready);
            if ready.hotbar.tool().measuring()
                && let Some(text) = ready.measuring.readout()
            {
                ui.separator();
                ui.label(egui::RichText::new(text).small());
            }
            if let Some((text, error)) = ready.status.as_ref().filter(|s| !ready.asked_instead(s)) {
                ui.separator();
                // In a short sentence, the whole text on
                // hover (an edit's log entry, what was solved).
                let (short, detail) = crate::notices::shown(text);
                let t = egui::RichText::new(short).small();
                let r = if *error || ohl_document::is_warning(text) {
                    crate::menu::error_label(ui, t)
                } else {
                    ui.label(t)
                };
                if let Some(d) = detail {
                    r.on_hover_text(d);
                }
            }
        });
    });
}
