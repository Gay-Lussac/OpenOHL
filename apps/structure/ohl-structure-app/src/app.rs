// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The window of OHL-Structure: the menus at the top (File, Edit, View,
//! then Geometry, Body, Design, Load cases, Results, Line loads, Help),
//! the panels under them (docked, movable, closable: [`crate::layout`]),
//! the last message at the bottom.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use eframe::egui_wgpu;
use ohl_structure_edit::{
    Geometry, Handle, Missing, Need, NotWritten, Place, Removal, StructureFile, missing,
    next_level_of,
};
use ohl_structure_loads::PlacedValues;
use ohl_structures::InsulatorLibrary;
use ohl_ui::tool_window::{self, Keys, Pressed};

/// How often the line-values file is looked at.
const VALUES_POLL: Duration = Duration::from_millis(500);

/// The page and section the Unsaved changes window's **Unsaved changes:
/// user guide ↗** opens.
pub const UNSAVED_GUIDE: (&str, &str) = ("user-guide/structure-app", "unsaved-changes");

/// The page and section the question of a file another program wrote in
/// opens.
pub const CHANGED_GUIDE: (&str, &str) = ("user-guide/structure-app", "the-file-changed");

/// Save found the structure's file written by another program since it was
/// read here, or gone: nothing written, asked first.
#[derive(Debug, Clone)]
pub struct Changed {
    /// What the file says now (none: it is not there, or cannot be read).
    pub theirs: Option<String>,
    /// The window closes once saved.
    pub close: bool,
}

use egui_dock::{DockArea, DockState};

use crate::layout::{Area, Panel};
use crate::load_cases_tab::LoadCasesTab;
use crate::results_tab::ResultsTab;
use crate::view::{View, ViewInput};

/// A table of a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// The file's own fields: name, height, foot, extensions.
    Structure,
    /// Points where insulators hang.
    Points,
    /// Insulators (strings).
    Strings,
    /// Wire points.
    Wires,
    /// Sets on wire points.
    Sets,
    /// Joints.
    Joints,
    /// Members.
    Members,
    /// Body generators.
    Generators,
    /// Member groups: a section and kind per group.
    Groups,
    /// Supports of the joints.
    Supports,
    /// Members' sections, kinds, k.
    Design,
    /// Sections.
    Sections,
    /// Materials.
    Materials,
    /// The section library's sections, typed here.
    Library,
    /// The pole's outline.
    Pole,
    /// The pole's design.
    PoleDesign,
    /// Height extensions, their pieces and legs.
    Extensions,
}

/// What a geometry is kept for: the file's revision, the libraries'
/// stamp, the extension shown.
type GeometryKey = (u64, u64, Option<String>, ohl_structures::LegChoice);

/// What the list of what the next level lacks is kept for: the file's
/// revision, the level.
type MissingKey = (u64, u8);

/// The structure application.
pub struct StructureApp {
    /// The file open.
    pub file: Option<StructureFile>,
    /// Why the last file did not open.
    pub open_error: Option<String>,
    /// Insulator library folder given (else next to the file).
    pub insulators_dir: Option<PathBuf>,
    /// The assemblies strings may take.
    pub insulators: InsulatorLibrary,
    /// The angle that means ahead (the compass).
    pub ahead: f64,
    /// The menu worked in: the one of the panel last focused (the loads
    /// or the results are drawn over the structure while it is theirs).
    pub area: Area,
    /// The table shown in each panel with several.
    pub sheets: HashMap<Panel, Sheet>,
    /// The panels and where they are.
    pub dock: DockState<Panel>,
    /// A panel to bring to the front after the panels are drawn (a link
    /// clicked in one of them).
    pub focus_request: Option<Panel>,
    /// The panels drawn in the last frame.
    pub panels_drawn: Vec<Panel>,
    /// The panels are being drawn: [`Self::dock`] is a copy to read (what
    /// is open, where), a panel brought to the front waits for the end of
    /// the drawing ([`Self::focus_request`]).
    pub drawing_dock: bool,
    /// Help › About is open.
    pub about: bool,
    /// Picked, in order (two joints: a member between them).
    pub selected: Vec<Handle>,
    /// A row to bring into view (an item of the header clicked).
    pub scroll_to: Option<Handle>,
    /// Grid a dragged joint or point snaps to, m (0: none).
    pub grid: f64,
    /// Length of a new insulator, m.
    pub string_length: f64,
    /// A deletion waiting for its confirmation.
    pub confirm: Option<Removal>,
    /// What the last action did (or why not: `true`).
    pub message: Option<(String, bool)>,
    /// Fields being typed (sections, materials), by key.
    pub buffers: std::collections::HashMap<String, String>,
    /// The window asked to close with unsaved changes: the question shown.
    pub closing: bool,
    /// File › Export: another section library or load table chosen.
    pub export: crate::export_menu::ExportSettings,
    /// Closing confirmed.
    close_now: bool,
    /// Save found the file written by another program, or gone: the question
    /// shown.
    pub changed: Option<Changed>,
    /// Fit the view to the structure (Fit clicked).
    pub view_fit: bool,
    /// The Load cases tab.
    pub loads: LoadCasesTab,
    /// The Results tab.
    pub results: ResultsTab,
    /// The section library given (`--sections`: a file or folder; none:
    /// `Sections/` beside the file).
    pub sections_path: Option<PathBuf>,
    /// The line-values file of the placed structure (`--line-values`),
    /// read again when it changes: its time when read, when last looked.
    pub line_values: Option<PathBuf>,
    values_seen: Option<(Option<SystemTime>, Instant)>,
    pub(crate) view: View,
    rs: Option<egui_wgpu::RenderState>,
    /// What the view drew last (drawn again when it changes): the file's
    /// revision, what is picked, the options, the preview.
    drawn: Option<(u64, Vec<Handle>, u64, usize, u64)>,
    /// Changes when the libraries are read again (what is kept from them
    /// is worked out again).
    pub(crate) libs_stamp: u64,
    /// The geometry of the file's revision, the libraries' stamp, the
    /// extension shown and the placed structure's legs (worked out again when one changes, not every
    /// frame: a large lattice took tens of ms).
    geometry: Option<(GeometryKey, std::sync::Arc<Geometry>)>,
    /// What the next level lacks, for the file's revision and that level.
    missing: Option<(MissingKey, std::sync::Arc<Vec<Missing>>)>,
    /// The Design steps panel ([`crate::design_steps`]).
    pub(crate) steps: crate::design_steps::StepsPanel,
    /// What is known of the design ([`crate::design_state`]).
    pub(crate) design_cache: crate::design_state::Cache,
    /// The window's title as set.
    title: String,
    /// The Body tab's tools: generator form, preview, group filter.
    pub body: crate::body_tab::BodyState,
    /// The Pole panels (the section library next to the file).
    pub pole: crate::pole_panel::PoleState,
    /// The Extensions panel (the extension shown in 3D).
    pub ext: crate::extensions_panel::ExtensionsState,
    /// The Libraries panel and File › Import, Export.
    pub libs: crate::libraries::LibrariesState,
    /// The files opened recently (the start page).
    pub recent: crate::start::Recent,
    /// The New structure window.
    pub new_structure: Option<crate::start::NewStructure>,
    /// The plugins (File › Plugins).
    pub plugins: crate::plugins_ui::PluginsState,
    /// The section library's sections typed (Design › Sections &
    /// materials › Section library), their undo and redo.
    pub section_editor: crate::section_editor::SectionEditor,
    /// The Link tool, held (Edit › Tools › Link): [`crate::link_tool`].
    pub link: Option<crate::link_tool::LinkTool>,
    /// A link waiting for its answer (the point not on the joint: onto
    /// it, or its position kept; [`crate::link_tool::LinkAsk`]).
    pub link_ask: Option<crate::link_tool::LinkAsk>,
    /// The placed structure's links the line sent last (the line-values
    /// file), to say what changed when it is read again.
    pub placed_links: Vec<ohl_structure_loads::PlacedLink>,
    /// Where "Insert a joint" puts it on a member: the fraction of its
    /// length from its first joint (the member's menu).
    pub insert_at: f64,
    /// The members cut by an earlier version, asked about (Design › Member
    /// cross-sections): those left as they are, by their first piece
    /// (none: not open; [`crate::cut_lengths`]).
    pub cut_lengths: Option<std::collections::BTreeSet<String>>,
    /// The rigid links drawn in the 3D view (View › Display options › Rigid links).
    pub rigid_links: bool,
    /// The volumes on the strings drawn in the 3D view (View › Display options › Volumes on
    /// the strings; off by default).
    pub string_volumes: bool,
    /// The messages as notices at the bottom right.
    pub notices: crate::notices::Notices,
    /// The UI scale (View › UI scale; kept between runs).
    pub ui_scale: f32,
    /// The scale and style applied to the window (none yet).
    applied_scale: Option<f32>,
    /// The snap marker's settings (View menu; kept): put in force on
    /// the first frame, copied back from the context each frame.
    pub snap_marker: ohl_ui::snap_marker::Settings,
    /// They were put in force.
    snap_marker_applied: bool,
    /// The navigation scheme (View › Navigation; kept): its mouse put in
    /// force each frame for the 3D and Detail views.
    pub navigation: ohl_ui::navigation::Scheme,
    /// The short "No line values" line of the load panels closed (its ×),
    /// until the program is started again.
    pub line_notice_closed: bool,
    /// The hotbar of the 3D view's tools ([`crate::tools`]; kept).
    pub hotbar: crate::tools::Hotbar,
    /// The tool held last frame (the Link tool follows a change).
    pub held: crate::tools::Tool,
    /// The inventory (E) is open.
    pub inventory: bool,
    /// The Joint details panel ([`crate::joint_panel`]).
    pub joints: crate::joint_panel::JointPanel,
    /// Its tools' windows and the presets ([`crate::joint_tools`]).
    pub joint_tools: crate::joint_tools::JointTools,
    /// The Weight & quantities panel ([`crate::quantities_panel`]).
    pub quantities: crate::quantities_panel::QuantitiesTab,
    /// The Lay out joints window ([`crate::layout_window`]).
    pub layout_window: Option<crate::layout_window::LayoutWindow>,
    /// How long its runs took on this computer: the estimate beside Run.
    pub layout_times: crate::layout_estimate::LayoutTimes,
    /// What it stands on, as seen here ([`crate::foundation_tab`]).
    pub foundation: ohl_foundation_ui::Seen,
    /// The foundation drawn in the 3D view (View › Display options ›
    /// Foundation).
    pub foundation_shown: bool,
    /// OHL-Foundations, as started from here.
    pub started: ohl_ui::programs::Started,
    /// Joint details' Solve the clashes window ([`crate::solve_window`]).
    pub solve_window: Option<crate::solve_window::SolveWindow>,
    /// Review the joints left ([`crate::review_window`], O44 L31).
    pub review_window: Option<crate::review_window::ReviewWindow>,
    /// The joints left read from the file, for its revision
    /// ([`StructureApp::review_list`]).
    pub review_cache: crate::review_window::ReviewCache,
    /// The Mirror wind window ([`crate::case_editor`]).
    pub mirror_window: Option<crate::case_editor::MirrorWindow>,
    /// The Orient angles window ([`crate::orient_window`]).
    pub orient_window: Option<crate::orient_window::OrientWindow>,
    /// The Loads without a line window ([`crate::hand_loads`]).
    pub hand_loads: Option<crate::hand_loads::HandLoads>,
    /// The Equipment window ([`crate::equipment_window`]).
    pub equipment: Option<crate::equipment_window::EquipmentWindow>,
    /// The Body from the attachment points window ([`crate::body_window`]).
    pub body_window: Option<crate::body_window::BodyWindow>,
    /// The Choose the members window ([`crate::sizing_window`]).
    pub sizing_window: Option<crate::sizing_window::SizingWindow>,
    /// The Make the load cases window ([`crate::made_window`]).
    pub made_window: Option<crate::made_window::MadeWindow>,
    /// Whether the made load cases are the line's of now.
    pub(crate) followed: crate::made_window::Followed,
    /// The Create the members from the outline window
    /// ([`crate::create_window`]).
    pub create_window: Option<crate::create_window::CreateWindow>,
    /// The Paint a member tool's member painted from (none: the next click).
    pub(crate) painter: Option<crate::clip_ui::Painter>,
    /// What no longer fits after a paste ([`crate::misfits`]).
    pub(crate) misfits: Option<crate::misfits::Misfits>,
    /// The Use this detail at other joints window
    /// ([`crate::apply_window`]).
    pub apply_window: Option<crate::apply_window::ApplyWindow>,
    /// The Paste members window ([`crate::paste_window`]).
    pub(crate) paste_window: Option<crate::paste_window::PasteWindow>,
    /// Keep as a detail… and Use a kept detail… (2026-12-21).
    pub(crate) keep_window: Option<crate::kept_details::KeepWindow>,
    pub(crate) use_window: Option<crate::kept_details::UseWindow>,
    /// The Bolt grade window ([`crate::bolt_grade_window`]).
    pub bolt_grade_window: Option<crate::bolt_grade_window::BoltGradeWindow>,
    /// The Detailing practice window ([`crate::practice_window`], O44 L29).
    pub practice_window: Option<crate::practice_window::PracticeWindow>,
    /// The libraries' stamp the layout's follow of edits was set with.
    pub follow_stamp: Option<u64>,
    /// The joints coloured by how complete their details are (View › Display options ›
    /// Joints by their details; off by default).
    pub joint_colors: bool,
    /// The joints where steel runs into steel coloured red (View ›
    /// Display options › Joints with clashes; off by default, 2026-11-18).
    pub clash_colors: bool,
    /// The usage legend over the 3D view with results shown (View › Display options ›
    /// Display options › Usage legend; on by default).
    pub usage_legend: bool,
    /// File › Export › Export options… is open.
    pub export_options: bool,
    /// The members drawn by their profiles as the joint details place
    /// them (View › Display options › Profiles as placed; on by default).
    pub profiles: bool,
    /// The members' solids for the 3D view ([`crate::solids`]).
    pub solids: crate::solids::Solids,
}

impl StructureApp {
    /// No file open yet.
    pub fn new(rs: Option<egui_wgpu::RenderState>) -> Self {
        Self {
            file: None,
            open_error: None,
            insulators_dir: None,
            insulators: InsulatorLibrary::default(),
            ahead: 0.0,
            area: Area::default(),
            sheets: HashMap::new(),
            dock: crate::layout::default_dock(),
            focus_request: None,
            panels_drawn: Vec::new(),
            drawing_dock: false,
            about: false,
            selected: Vec::new(),
            scroll_to: None,
            grid: 0.05,
            string_length: 4.0,
            confirm: None,
            message: None,
            buffers: Default::default(),
            closing: false,
            export: Default::default(),
            close_now: false,
            changed: None,
            view_fit: false,
            loads: LoadCasesTab::default(),
            results: ResultsTab::default(),
            sections_path: None,
            line_values: None,
            values_seen: None,
            view: View::default(),
            rs,
            drawn: None,
            libs_stamp: 0,
            geometry: None,
            missing: None,
            steps: Default::default(),
            design_cache: Default::default(),
            title: String::new(),
            body: Default::default(),
            pole: Default::default(),
            ext: Default::default(),
            libs: Default::default(),
            recent: Default::default(),
            new_structure: None,
            plugins: Default::default(),
            section_editor: Default::default(),
            link: None,
            link_ask: None,
            placed_links: Vec::new(),
            insert_at: 0.5,
            cut_lengths: None,
            rigid_links: true,
            string_volumes: false,
            notices: Default::default(),
            ui_scale: 1.0,
            applied_scale: None,
            snap_marker: Default::default(),
            snap_marker_applied: false,
            navigation: Default::default(),
            line_notice_closed: false,
            hotbar: Default::default(),
            held: crate::tools::Tool::Select,
            inventory: false,
            joints: Default::default(),
            joint_tools: Default::default(),
            quantities: Default::default(),
            layout_window: None,
            layout_times: Default::default(),
            foundation: Default::default(),
            foundation_shown: true,
            started: Default::default(),
            solve_window: None,
            review_window: None,
            review_cache: None,
            mirror_window: None,
            orient_window: None,
            hand_loads: None,
            equipment: None,
            body_window: None,
            sizing_window: None,
            made_window: None,
            followed: Default::default(),
            create_window: None,
            painter: None,
            misfits: None,
            apply_window: None,
            paste_window: None,
            keep_window: None,
            use_window: None,
            bolt_grade_window: None,
            practice_window: None,
            follow_stamp: None,
            joint_colors: false,
            clash_colors: false,
            usage_legend: true,
            export_options: false,
            profiles: true,
            solids: Default::default(),
        }
    }

    /// Opens `path` (what was open is dropped), with the insulator
    /// assemblies of the folder given, else of its folder and its
    /// Insulators folder.
    pub fn open(&mut self, path: &Path) {
        match StructureFile::open(path) {
            Ok(f) => {
                // The level decides the panel in front: where the work is.
                let area = match f.structure().detail().level() {
                    1 => Area::Geometry,
                    2 => Area::Body,
                    _ => Area::Design,
                };
                // Where this structure's plugins are looked for
                // (`Plugins/` beside it), remembered for the joint tools.
                ohl_structure_link::plugin_check::roots(path.parent());
                self.file = Some(f);
                self.open_error = None;
                self.selected.clear();
                self.confirm = None;
                self.changed = None;
                self.message = None;
                self.link = None;
                self.link_ask = None;
                self.buffers.clear();
                self.view = View::default();
                self.drawn = None;
                self.results = ResultsTab::default();
                self.followed = Default::default();
                self.load_libraries(path);
                self.libs.listing = None;
                self.recent.add(path);
                // (New before the line's values are read: they say the
                // extension it stands on.)
                self.ext = Default::default();
                self.values_seen = None;
                self.poll_line_values();
                if let Err(e) = self.loads.opened(path) {
                    self.message = Some((format!("typed loads not read: {e}"), true));
                }
                self.body = Default::default();
                self.pole = Default::default();
                // A pole: its own panels.
                let pole = self
                    .file
                    .as_ref()
                    .is_some_and(|f| crate::pole_panel::has_pole(f.structure()));
                self.focus(match area {
                    Area::Body if pole => Panel::Pole,
                    Area::Design if pole => Panel::PoleDesign,
                    _ => area.first_panel(),
                });
            }
            Err(e) => self.open_error = Some(e),
        }
    }

    /// The insulator assemblies (of the folder given, else of the file's
    /// folder and its Insulators folder) and the section library (given,
    /// else `Sections/` beside the file) of structure file `path`.
    pub fn load_libraries(&mut self, path: &Path) {
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let dirs = match &self.insulators_dir {
            Some(d) => vec![d.clone()],
            None => vec![dir.clone(), dir.join("Insulators")],
        };
        self.insulators = InsulatorLibrary::default();
        self.libs_stamp += 1;
        for d in dirs {
            match InsulatorLibrary::load_dir(&d) {
                Ok(lib) => {
                    for a in lib.iter() {
                        let p = lib.path(&a.id).map(Path::to_path_buf).unwrap_or_default();
                        let _ = self.insulators.insert(&p, a.clone());
                    }
                }
                Err(e) => log::warn!("insulators: {e}"),
            }
        }
        let sections = self
            .sections_path
            .clone()
            .unwrap_or_else(|| dir.join("Sections"));
        self.loads
            .set_sections(ohl_structure_link::section_library(&sections), &sections);
        self.pole = Default::default();
    }

    /// File › Open: another structure file, on its own (a placed
    /// structure's loads do not go with it).
    pub fn open_chosen(&mut self, path: &Path) {
        if self.file.as_ref().and_then(StructureFile::path) != Some(path) {
            self.line_values = None;
            self.values_seen = None;
            self.loads.placed = None;
            self.loads.info = None;
            self.loads.values_error = None;
            self.loads.line = Default::default();
            // The placed structure's links go with its loads, not to
            // another file.
            self.placed_links.clear();
        }
        self.open(path);
    }

    /// The line-values file (`--line-values`) read again when its time
    /// changed (looked at twice a second at most: the line application
    /// rewrites it when the line is solved again).
    pub fn poll_line_values(&mut self) {
        let Some(path) = &self.line_values else {
            return;
        };
        if self
            .values_seen
            .is_some_and(|(_, at)| at.elapsed() < VALUES_POLL)
        {
            return;
        }
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let before = self.values_seen.and_then(|(m, _)| m);
        let first = self.values_seen.is_none();
        self.values_seen = Some((modified, Instant::now()));
        if !first && modified == before {
            return;
        }
        if modified.is_none() {
            self.loads.values_error = Some(format!(
                "{}: not there (yet): OHL-Design writes it",
                path.display()
            ));
            return;
        }
        match PlacedValues::load(path) {
            Ok(v) => {
                self.placed_links_read(&v);
                self.follow_extension(&v);
                self.loads.set_line_values(v);
            }
            Err(e) => self.loads.values_error = Some(e),
        }
    }

    /// Standing as in the line: the extension of its values `v` taken when
    /// they come first and whenever the line changes it, to none too (said
    /// when it changes under the user). One chosen here stays as long as the
    /// line's is the same. Values not there yet say nothing of it.
    fn follow_extension(&mut self, v: &PlacedValues) {
        if v.extension.is_none() && v.wire_ends.is_empty() && v.values.values.is_empty() {
            return;
        }
        if self.ext.of_line.as_ref() == Some(&v.extension) {
            return;
        }
        let known = self.ext.of_line.replace(v.extension.clone()).is_some();
        if (known || v.extension.is_some()) && self.ext.shown != v.extension {
            let words = |e: &Option<String>| match e {
                Some(e) => format!("on extension {e}"),
                None => "without an extension".to_owned(),
            };
            let text = format!(
                "the line has {} {} now: it stands so here too (it stood {}) (from OHL-Design)",
                v.structure,
                words(&v.extension),
                words(&self.ext.shown)
            );
            self.ext.shown.clone_from(&v.extension);
            if known {
                self.say_from_line(text);
            }
        }
    }

    /// `text` in the message line, after what was just said of the line.
    pub(crate) fn say_from_line(&mut self, text: String) {
        let before = (self.message.take())
            .filter(|(t, error)| !error && t.ends_with("(from OHL-Design)"))
            .map_or_else(String::new, |(t, _)| format!("{t}; "));
        self.message = Some((before + &text, false));
    }

    /// Loads › Read the line's values again: now.
    pub fn reload_line_values(&mut self) {
        self.values_seen = None;
        self.poll_line_values();
    }

    /// Unsaved changes (of the file, or loads typed in the load table).
    pub fn dirty(&self) -> bool {
        self.file.as_ref().is_some_and(StructureFile::dirty) || self.loads.overrides_dirty
    }

    /// Saves (to `to`: Save as). Where another program wrote in the file
    /// since, or it is gone, nothing is written and it is asked first
    /// ([`Changed`]).
    pub fn save(&mut self, to: Option<&Path>) -> bool {
        self.save_over(to, false)
    }

    /// [`Self::save`]; `over`: the question is answered, whatever the file
    /// says now.
    fn save_over(&mut self, to: Option<&Path>, over: bool) -> bool {
        let Some(f) = &mut self.file else {
            return false;
        };
        match f.save(to, over) {
            Ok(p) => {
                self.changed = None;
                self.message = Some(match self.loads.saved(&p) {
                    Ok(()) => (format!("saved {}", p.display()), false),
                    Err(e) => (
                        format!("saved {}, but not the typed loads: {e}", p.display()),
                        true,
                    ),
                });
                true
            }
            Err(e) => {
                self.message = Some((format!("not saved: {e}"), true));
                let theirs = match e {
                    NotWritten::Changed(t) => Some(t),
                    NotWritten::Gone => None,
                    NotWritten::Failed(_) => return false,
                };
                self.changed = Some(Changed {
                    theirs,
                    close: false,
                });
                false
            }
        }
    }

    /// The question of a file another program wrote in ([`Changed`]).
    fn changed_question(&mut self, ctx: &egui::Context) {
        let (Some(c), Some(f)) = (self.changed.clone(), &self.file) else {
            return;
        };
        let name = f.path().and_then(Path::file_name).unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        let (text, action) = match c.theirs {
            Some(_) => (
                format!(
                    "{name} was written by another program since it was read here. \
                     Overwriting it loses what was written there."
                ),
                "Overwrite",
            ),
            None => (
                format!("{name} is not there any more, or cannot be read. Write it anew?"),
                "Write it anew",
            ),
        };
        let (mut take, mut other) = (false, false);
        let mut pressed = None;
        egui::Window::new("The file changed")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                tool_window::intro(ui, &text, "", "file-changed", || {
                    crate::help::open_section(CHANGED_GUIDE.0, CHANGED_GUIDE.1)
                });
                pressed = tool_window::buttons_with(ui, action, true, None, Keys::Escape, |ui| {
                    take = c.theirs.is_some()
                        && ui
                            .button("Take the file's")
                            .on_hover_text("What the file says now; Undo brings your changes back")
                            .clicked();
                    other = ui.button("Save as\u{2026}").clicked();
                })
                .0;
            });
        let saved = match pressed {
            Some(Pressed::Action) => self.save_over(None, true),
            Some(Pressed::Cancel) => {
                self.changed = None;
                false
            }
            None if other => self.save_as(),
            None if take => {
                self.take_disk();
                false
            }
            None => false,
        };
        if saved && c.close {
            self.close_now = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// What the file says now instead of the structure here ([`Changed`]).
    fn take_disk(&mut self) {
        let theirs = self.changed.take().and_then(|c| c.theirs);
        if let (Some(t), Some(f)) = (theirs, &mut self.file) {
            self.message = Some(match f.take(&t) {
                Ok(()) => (
                    "the file read again; Undo brings your changes back".into(),
                    false,
                ),
                Err(e) => (format!("the file as it is now does not read: {e}"), true),
            });
            self.buffers.clear();
        }
    }

    /// Save as: a file chosen.
    pub(crate) fn save_as(&mut self) -> bool {
        let name = self
            .file
            .as_ref()
            .and_then(|f| f.path())
            .and_then(Path::file_name)
            .map_or("structure.ohls".into(), |n| {
                n.to_string_lossy().into_owned()
            });
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Structure", &["ohls"])
            .set_file_name(name)
            .save_file()
        {
            return self.save(Some(&p.with_extension("ohls")));
        }
        false
    }

    /// Undo: the last edit, of the structure file or of the section
    /// library (in the order they were made).
    pub fn undo(&mut self) {
        let steps = self.file.as_ref().map(|f| f.undo_steps());
        if self.section_editor.undo_first(steps) {
            self.message = Some(match self.undo_library() {
                Ok(m) => (m, false),
                Err(e) => (e, true),
            });
            return;
        }
        if let Some(f) = &mut self.file {
            self.message = Some(match f.undo() {
                Some(w) => (format!("undone: {w}"), false),
                None => ("nothing to undo".into(), true),
            });
            self.buffers.clear();
        }
    }

    /// What undo would take back.
    pub fn undo_name(&self) -> Option<String> {
        let steps = self.file.as_ref().map(|f| f.undo_steps());
        if self.section_editor.undo_first(steps) {
            return self.section_editor.undo_name();
        }
        self.file
            .as_ref()
            .and_then(|f| f.undo_name())
            .map(str::to_owned)
    }

    /// What redo would make again.
    pub fn redo_name(&mut self) -> Option<String> {
        let (steps, redo) = self
            .file
            .as_ref()
            .map_or((None, 0), |f| (Some(f.undo_steps()), f.redo_steps()));
        if self.section_editor.redo_first(steps, redo) {
            return self.section_editor.redo_name();
        }
        self.file
            .as_ref()
            .and_then(|f| f.redo_name())
            .map(str::to_owned)
    }

    /// Redo: what was undone last, of the structure file or the section
    /// library.
    pub fn redo(&mut self) {
        let (steps, redo) = self
            .file
            .as_ref()
            .map_or((None, 0), |f| (Some(f.undo_steps()), f.redo_steps()));
        if self.section_editor.redo_first(steps, redo) {
            self.message = Some(match self.redo_library() {
                Ok(m) => (m, false),
                Err(e) => (e, true),
            });
            return;
        }
        if let Some(f) = &mut self.file {
            self.message = Some(match f.redo() {
                Some(w) => (format!("made again: {w}"), false),
                None => ("nothing to redo".into(), true),
            });
            self.buffers.clear();
        }
    }

    /// The keys: undo, redo, save, save as, new, open, quit, Delete (not
    /// while typing in a field, which has its own undo and its own
    /// Delete).
    /// Escape on a tool's window (Delete, Open in the Detail view?, New
    /// gauge line?, Continuous members, Lay out joints), the form of the same
    /// profiles in another steel or the inventory: closed, nothing done. Review the joints left only when no other is open (the windows
    /// it opens close first). False: none was open.
    fn close_tool_window(&mut self) -> bool {
        // The question of a file written meanwhile: nothing is written.
        if self.changed.take().is_some() {
            return true;
        }
        // The link question, or the Move attachment point chooser: closed
        // first, the tool still held.
        if self.link_ask.is_some() || self.link.as_ref().is_some_and(|l| l.choose.is_some()) {
            self.cancel_link();
            return true;
        }
        // A layout being worked out: the first Escape stops the run, the
        // window stays (as its Cancel the run).
        if let Some(r) = self.layout_window.as_ref().and_then(|w| w.running.as_ref())
            && !r.progress.cancelled()
        {
            r.progress.cancel();
            return true;
        }
        let open = self.confirm.is_some()
            || self.joints.ask_open.is_some()
            || self.joint_tools.offer.is_some()
            || self.joint_tools.continuous.is_some()
            || self.layout_window.is_some()
            || self.solve_window.is_some()
            || self.mirror_window.is_some()
            || self.orient_window.is_some()
            || self.body_window.is_some()
            || self.hand_loads.is_some()
            || self.equipment.is_some()
            || self.sizing_window.is_some()
            || self.made_window.is_some()
            || self.create_window.is_some()
            || self.apply_window.is_some()
            || self.paste_window.is_some()
            || self.bolt_grade_window.is_some()
            || self.practice_window.is_some()
            || self.section_editor.steel.is_some()
            || self.inventory;
        self.section_editor.steel = None;
        self.confirm = None;
        self.layout_window = None;
        self.solve_window = None;
        self.mirror_window = None;
        self.orient_window = None;
        self.hand_loads = None;
        self.equipment = None;
        self.made_window = None;
        if self.body_window.take().is_some() {
            self.body.preview.clear();
        }
        if let Some(w) = self.sizing_window.take() {
            w.cancel();
        }
        if let Some(w) = self.create_window.take() {
            w.cancel();
        }
        self.apply_window = None;
        self.paste_window = None;
        self.bolt_grade_window = None;
        self.practice_window = None;
        self.joints.ask_open = None;
        self.joint_tools.offer = None;
        self.joint_tools.continuous = None;
        self.inventory = false;
        if !open && self.review_window.is_some() {
            self.review_window = None;
            return true;
        }
        open
    }

    fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let (redo, undo, save_as, save) = ctx.input_mut(|i| {
            (
                i.consume_key(shift, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y),
                i.consume_key(Modifiers::COMMAND, Key::Z),
                i.consume_key(shift, Key::S),
                i.consume_key(Modifiers::COMMAND, Key::S),
            )
        });
        let (new, open, quit) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::N),
                i.consume_key(Modifiers::COMMAND, Key::O),
                i.consume_key(Modifiers::COMMAND, Key::Q),
            )
        });
        if new {
            self.new_structure_asked();
        }
        if open {
            self.open_asked();
        }
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.clip_keys(ctx);
        // Delete (or Backspace): what is selected, asked first (Edit ›
        // Delete selected…).
        if !self.selected.is_empty()
            && self.file.is_some()
            && ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Delete)
                    || i.consume_key(Modifiers::NONE, Key::Backspace)
            })
        {
            self.ask_delete();
        }
        if self.file.is_some() {
            // Escape: the tool let go (with the Link tool, the point
            // chosen dropped first); 1-9: a slot of the hotbar; E: the
            // inventory.
            // With a menu or a list open the key is its: it closes.
            if !egui::Popup::is_any_open(ctx)
                && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                // A tool's window open (or the inventory): it is closed,
                // nothing done (decided 2026-11-14). Else over the Detail
                // view (or with it in front): back from a member to its
                // joint first.
                if !self.close_tool_window() && !self.detail_escape(ctx) {
                    self.let_go_of_tool();
                }
            }
            const SLOTS: [Key; 9] = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ];
            if let Some(k) = ctx.input_mut(|i| {
                SLOTS
                    .iter()
                    .position(|key| i.consume_key(Modifiers::NONE, *key))
            }) {
                self.hotbar.active = k;
                self.tool_changed();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::E)) {
                self.inventory = !self.inventory;
            }
        }
        if redo {
            self.redo();
        } else if undo {
            self.undo();
        }
        if save_as {
            self.save_as();
        } else if save && self.dirty() {
            self.save(None);
        }
    }

    /// The window closing with unsaved changes: asked first.
    fn close_question(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty() && !self.close_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = true;
        }
        if !self.closing {
            return;
        }
        let mut open = true;
        egui::Window::new("Unsaved changes")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Unsaved changes", UNSAVED_GUIDE);
                ui.label("The structure has changes not saved. Save them before closing?");
                if let Some((m, true)) = &self.message {
                    error_label(ui, m.as_str());
                }
                ui.horizontal(|ui| {
                    if ui.button("Save and close").clicked() {
                        self.close_now = self.save(None);
                        // (Asked over the file first: that question's window.)
                        if let Some(c) = &mut self.changed {
                            c.close = true;
                            self.closing = false;
                        }
                    }
                    if ui.button("Close without saving").clicked() {
                        self.close_now = true;
                    }
                    if ui.button("Cancel").clicked() {
                        self.closing = false;
                    }
                });
            });
        if !open {
            self.closing = false;
        }
        if self.close_now {
            self.closing = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// What the next level lacks and the advice, for the file's revision
    /// (kept until it changes): the level they are for (none: level 3
    /// reached), the items.
    pub(crate) fn open_items(&mut self) -> Option<(Option<u8>, std::sync::Arc<Vec<Missing>>)> {
        let f = self.file.as_ref()?;
        let next = next_level_of(f.structure());
        let level = next.unwrap_or(3);
        let key = (f.revision(), level);
        let items = match &self.missing {
            Some((k, items)) if *k == key => std::sync::Arc::clone(items),
            _ => {
                let items = std::sync::Arc::new(missing(f.structure(), level));
                self.missing = Some((key, std::sync::Arc::clone(&items)));
                items
            }
        };
        Some((next, items))
    }

    /// The header above the panels (UI review step 1, 2026-10-26):
    /// the file's name (its full path on hover), the level, unsaved, what
    /// is known of the design ([`crate::design_state`]) and the next step
    /// as a button ([`crate::design_steps`]); the placed structure's
    /// loads; a file that does not read.
    pub(crate) fn header(&mut self, ui: &mut egui::Ui) {
        let steps = self.design_steps(ui.ctx());
        let next = crate::design_steps::next(&steps)
            .map(|k| &steps[k])
            .filter(|s| s.status.calls())
            .and_then(|s| Some((s.buttons.first()?, s)));
        let state = self.design_state();
        let mut go_state = None;
        let mut take = None;
        let Some(f) = &self.file else {
            return;
        };
        let t = f.structure();
        let d = t.detail();
        let mut open_tab = false;
        ui.horizontal_wrapped(|ui| {
            let name = f
                .path()
                .and_then(Path::file_name)
                .map_or(t.id.clone(), |n| n.to_string_lossy().into_owned());
            let r = ui.strong(name);
            match f.path() {
                Some(p) => r.on_hover_text(format!("{} — {}\n{}", t.id, t.name, p.display())),
                None => r.on_hover_text(format!("{} — {}", t.id, t.name)),
            };
            if f.dirty() {
                ui.colored_label(ui.visuals().warn_fg_color, "* unsaved");
            }
            ui.separator();
            // Level 4 by what it adds (decided 2026-11-11); with provisional bolts
            // (the joint layout's, not chosen yet) level 3 for the joint
            // details (decided 2026-11-18; the core's level since the third
            // round, said here as everywhere the level is shown).
            // (A pole without its elasticity: never "ready", its usage is
            // too low.)
            let pole_lacks = d.is_design()
                && ohl_structure_edit::missing(t, 3)
                    .iter()
                    .any(|m| m.need == ohl_structure_edit::Need::Level && m.place == Place::Pole);
            let provisional = t.level_note().map(|_| t.provisional_bolts().len());
            let (level, chip) = match (d, provisional) {
                (_, Some(n)) => (
                    d.level(),
                    format!("full design ({n} provisional bolts: level 4 once none is)"),
                ),
                (ohl_structures::Detail::Joints, None) => (4, "joint details".to_owned()),
                (d, None) if pole_lacks => (
                    d.level(),
                    format!("{}, without the pole's elasticity", d.name()),
                ),
                (d, None) => (d.level(), d.name().to_owned()),
            };
            let badge = egui::RichText::new(format!("Level {level} — {chip}"))
                .strong()
                .color(ui.visuals().strong_text_color());
            ohl_ui::in_row::whole(ui, "level", |ui| {
                egui::Frame::new()
                    .fill(ui.visuals().selection.bg_fill.gamma_multiply(0.5))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(badge).on_hover_text(
                            "1 drawing, 2 outline, 3 full design, 4 with joint details: what is \
                         missing is in the Design steps",
                        );
                    });
            });
            // Never "ready" (2026-12-21): what is known of the design, and
            // the step to go on with.
            use crate::design_state::Tone;
            let color = match state.tone() {
                Tone::Open => ui.visuals().warn_fg_color,
                Tone::Bad => {
                    let [r, g, b, _] = crate::results_tab::DOES_NOT_FIT_COLOUR;
                    egui::Color32::from_rgb(r, g, b)
                }
                Tone::Doubt => {
                    let [r, g, b, _] = crate::results_tab::NOT_SAFE_COLOUR;
                    egui::Color32::from_rgb(r, g, b)
                }
                Tone::Good => ok_color(ui),
            };
            if ui
                .button(egui::RichText::new(state.words()).color(color))
                .on_hover_text(state.tip())
                .clicked()
            {
                go_state = Some(state.panel());
            }
            if let Some(((text, tip, go), step)) = next
                && ui
                    .button(egui::RichText::new(format!("Next: {text}")).strong())
                    .on_hover_text(format!("{}: {}\n{tip}", step.title, step.detail))
                    .clicked()
            {
                take = Some(go.clone());
            }
            if let Some(text) = self.loads.placed_title() {
                ui.separator();
                open_tab = ui
                    .link(egui::RichText::new(text).strong())
                    .on_hover_text("The line's values at this placed structure: Line loads")
                    .clicked();
                if let Some(note) = self.loads.info.as_ref().and_then(|i| i.note.as_ref()) {
                    ui.label(egui::RichText::new(note).weak());
                }
            }
        });
        if self.loads.placed_title().is_some()
            && let Some(e) = &self.loads.values_error
        {
            error_label(ui, e.as_str());
        }
        if let Some(e) = f.error() {
            error_label(ui, format!("the file as edited does not read: {e}"));
        }
        if open_tab {
            self.focus_request = Some(Panel::InTheLine);
        }
        if let Some(p) = go_state {
            self.focus_request = Some(p);
        }
        if let Some(g) = take {
            self.take_step(ui.ctx(), &g);
        }
    }

    /// An item of the Design steps clicked: its panel (opened if closed) and
    /// table, its row picked.
    pub fn go_to(&mut self, m: &Missing) {
        // A joint's details (level 4): the Joint details panel, on it.
        if m.place == Place::JointDetails {
            if let Some(h) = &m.target {
                self.selected = vec![h.clone()];
            }
            self.focus_request = Some(Panel::JointDetails);
            return;
        }
        if m.place == Place::Equipment {
            self.open_equipment();
            return;
        }
        // Members to create: the window that proposes them all.
        if m.place == Place::CreateMembers {
            self.open_create_window();
            return;
        }
        let sheet = match (m.need, m.place) {
            (_, Place::Body | Place::CreateMembers) => Sheet::Generators,
            (Need::Level, Place::Members) if m.target.is_some() => Sheet::Design,
            (_, Place::Members) => Sheet::Members,
            (Need::Level, Place::Joints) => Sheet::Supports,
            (_, Place::Joints) => Sheet::Joints,
            (_, Place::Points) => Sheet::Points,
            (_, Place::Sections) => Sheet::Sections,
            (Need::Level, Place::Pole)
                if self
                    .file
                    .as_ref()
                    .is_some_and(|f| f.structure().detail().level() >= 2) =>
            {
                Sheet::PoleDesign
            }
            (_, Place::Pole) => Sheet::Pole,
            (_, Place::Extensions | Place::JointDetails | Place::Equipment) => Sheet::Extensions,
        };
        let panel = Panel::of_sheet(sheet);
        self.sheets.insert(panel, sheet);
        self.focus_request = Some(panel);
        if let Some(h) = &m.target {
            self.selected = vec![h.clone()];
            self.scroll_to = Some(h.clone());
        }
    }

    /// Brings `panel` to the front (opened where it belongs if closed);
    /// its menu becomes the one worked in.
    pub fn focus(&mut self, panel: Panel) {
        // While the panels are drawn: once they are.
        if self.drawing_dock {
            self.focus_request = Some(panel);
            return;
        }
        // Joint or Member details bring their drawing, the Detail view, to
        // the front (a tab on top of the 3D view by default); the details
        // themselves on the left, not over a view.
        if matches!(panel, Panel::JointDetails | Panel::MemberDetails) {
            crate::layout::open_panel(&mut self.dock, Panel::JointView);
            crate::layout::settle_details(&mut self.dock, panel);
        }
        crate::layout::open_panel(&mut self.dock, panel);
        if let Some(a) = panel.area() {
            self.area = a;
        }
    }

    /// `panel` is open (in front or behind another).
    pub fn is_open(&self, panel: Panel) -> bool {
        self.dock.find_tab(&panel).is_some()
    }

    /// The panel in front in the leaf last clicked or opened.
    pub fn focused(&mut self) -> Option<Panel> {
        crate::layout::focused(&mut self.dock)
    }

    /// The table shown in `panel` (its first when none was chosen).
    pub fn sheet(&self, panel: Panel) -> Option<Sheet> {
        let sheets = panel.sheets();
        self.sheets
            .get(&panel)
            .copied()
            .filter(|s| sheets.iter().any(|x| x.0 == *s))
            .or(sheets.first().map(|s| s.0))
    }

    /// The panels as kept from the last run (none kept, or not read: the
    /// default arrangement).
    pub fn restore(&mut self, storage: Option<&dyn eframe::Storage>) {
        // An arrangement of version 1 gives way to the default once; one of
        // version 2 only when it is that version's default (one the user
        // changed is theirs, kept); one that does not read too.
        let version = storage
            .and_then(|s| eframe::get_value::<u32>(s, crate::layout::DOCK_VERSION_KEY))
            .unwrap_or(1);
        if version >= 2
            && let Some(dock) = storage
                .and_then(|s| eframe::get_value::<DockState<Panel>>(s, crate::layout::DOCK_KEY))
            && (version >= crate::layout::DOCK_VERSION || !crate::layout::is_old_default(&dock))
        {
            self.dock = dock;
            crate::layout::settle_foundation(&mut self.dock);
        }
        self.recent = crate::start::Recent::load(storage);
        self.ui_scale = crate::style::load_scale(storage);
        self.snap_marker =
            ohl_ui::snap_marker::Settings::load(storage, crate::style::SNAP_MARKER_KEY);
        self.snap_marker_applied = false;
        self.navigation = ohl_ui::navigation::Scheme::load(storage, crate::style::NAVIGATION_KEY);
        self.hotbar = crate::tools::Hotbar::load(storage);
        self.joints.steps = crate::detail_tools::ToolSteps::load(storage);
        self.layout_times = crate::layout_estimate::LayoutTimes::load(storage);
        self.held = self.hotbar.tool();
        if self.held == crate::tools::Tool::Link {
            // The Link tool is not taken up at the start.
            self.hotbar.hold(crate::tools::Tool::Select);
            self.held = crate::tools::Tool::Select;
        }
    }

    /// View › Reset layout: the default arrangement.
    pub fn reset_layout(&mut self) {
        self.dock = crate::layout::default_dock();
        let panel = self.area.first_panel();
        crate::layout::open_panel(&mut self.dock, panel);
    }

    /// Where `p` (local axes) was drawn in the 3D view last (tests).
    #[cfg(test)]
    pub fn view_screen(&self, p: [f64; 3]) -> Option<egui::Pos2> {
        self.view.screen_of(p)
    }

    /// Where the 3D view was drawn last (tests).
    #[cfg(test)]
    pub fn view_rect(&self) -> Option<egui::Rect> {
        self.view.rect()
    }

    /// The 3D view's camera (tests).
    #[cfg(test)]
    pub fn view_camera(&self) -> Option<ohl_render::Camera> {
        self.view.camera()
    }

    /// The 3D view's camera set (tests).
    #[cfg(test)]
    pub fn set_view_camera(&mut self, c: ohl_render::Camera) {
        self.view.set_camera(c);
    }

    /// The joint under the pointer with the Link tool (tests).
    #[cfg(test)]
    pub fn view_link_hover(&self) -> Option<String> {
        self.view.link_hover.clone()
    }

    /// Where the 3D view's snap marker is (tests).
    #[cfg(test)]
    pub fn view_snap_marker(&self) -> Option<egui::Pos2> {
        self.view.snap_hover.at
    }

    /// The window's title: the file, starred with unsaved changes.
    fn title(&mut self, ctx: &egui::Context) {
        let title = match &self.file {
            Some(f) => format!(
                "{} — {}{}",
                crate::APP_NAME,
                if f.dirty() { "* " } else { "" },
                f.path()
                    .and_then(Path::file_name)
                    .map_or(f.structure().id.clone(), |n| n
                        .to_string_lossy()
                        .into_owned())
            ),
            None => crate::APP_NAME.into(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

pub(crate) use ohl_ui::messages::{error_label, ok_color};

impl eframe::App for StructureApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, crate::layout::DOCK_KEY, &self.dock);
        eframe::set_value(
            storage,
            crate::layout::DOCK_VERSION_KEY,
            &crate::layout::DOCK_VERSION,
        );
        self.recent.save(storage);
        crate::style::save_scale(storage, self.ui_scale);
        self.snap_marker
            .save(storage, crate::style::SNAP_MARKER_KEY);
        self.navigation.save(storage, crate::style::NAVIGATION_KEY);
        self.hotbar.save(storage);
        self.joints.steps.save(storage);
        self.layout_times.save(storage);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(test)]
        crate::tests::watch_colours(&ctx);
        if self.snap_marker_applied {
            self.snap_marker = ohl_ui::snap_marker::Settings::get(&ctx);
        } else {
            self.snap_marker.set(&ctx);
            self.snap_marker_applied = true;
        }
        self.navigation.mouse().set(&ctx);

        if self.applied_scale != Some(self.ui_scale) {
            if self.applied_scale.is_none() {
                crate::style::apply(&ctx);
            }
            ctx.set_zoom_factor(self.ui_scale);
            self.applied_scale = Some(self.ui_scale);
        }
        self.keys(&ctx);
        self.close_question(&ctx);
        self.changed_question(&ctx);
        self.import_question(&ctx);
        self.title(&ctx);
        if self.line_values.is_some() {
            self.poll_line_values();
            ctx.request_repaint_after(VALUES_POLL);
        }
        // A group of edits (a drag) ends with the pointer let go.
        if !ctx.input(|i| i.pointer.any_down())
            && let Some(f) = &mut self.file
        {
            f.end();
        }
        self.results.poll();
        // The joint layout follows edits (2026-11-18); what it said is the
        // edit's message.
        self.follow_setup();
        if let Some(said) = self.file.as_mut().and_then(|f| f.take_followed()) {
            let misfit = said.contains("no longer fits");
            self.message = Some((said, misfit));
        }
        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        self.follow_link_tool();
        self.inventory_window(&ctx);
        self.continuous_window(&ctx);
        self.layout_window(&ctx);
        self.solve_window(&ctx);
        self.review_window(&ctx);
        self.mirror_window(&ctx);
        self.orient_window(&ctx);
        self.body_window(&ctx);
        self.hand_loads_window(&ctx);
        self.equipment_window(&ctx);
        self.sizing_window(&ctx);
        self.follow_made(&ctx);
        self.made_window(&ctx);
        self.create_window(&ctx);
        self.apply_window(&ctx);
        self.paste_window(&ctx);
        self.keep_window(&ctx);
        self.use_window(&ctx);
        self.bolt_grade_window(&ctx);
        self.practice_window(&ctx);
        self.status_bar(ui);
        self.misfits_bar(ui);
        self.notices.observe(&self.message, ctx.input(|i| i.time));
        // Above the 3D view's hotbar: a notice never covers a tool (the
        // delete tool at its right end, UI review 2026-11-11).
        self.notices
            .ui_lifted(&ctx, crate::notices::TICK, crate::notices::ABOVE_HOTBAR);
        self.windows(&ctx);
        if self.file.is_some() {
            egui::Panel::top("header").show(ui, |ui| self.header(ui));
        }
        if self.file.is_none() {
            egui::CentralPanel::default().show(ui, |ui| self.start_page(ui));
            return;
        }
        // The generator's preview is drawn while its panel is, the proposed
        // body's while its window is open.
        if !self.panels_drawn.contains(&Panel::Generators) && self.body_window.is_none() {
            self.body.preview.clear();
        }
        let before = (self.body.preview_stamp(), self.area);
        // The panels read a copy of the arrangement while it is drawn
        // (what is open, which tab is in front).
        let mut dock = self.dock.clone();
        self.drawing_dock = true;
        let mut viewer = crate::layout::Viewer {
            app: self,
            drawn: Vec::new(),
            moves: Vec::new(),
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                DockArea::new(&mut dock)
                    .show_close_buttons(true)
                    .show_leaf_close_all_buttons(false)
                    .show_inside(ui, &mut viewer);
            });
        let (drawn, moves) = (viewer.drawn, viewer.moves);
        self.panels_drawn = drawn;
        self.dock = dock;
        self.drawing_dock = false;
        for (panel, place) in moves {
            crate::layout::move_panel(&mut self.dock, panel, place);
        }
        if let Some(p) = self.focus_request.take() {
            self.focus(p);
        } else if let Some(a) = self.focused().and_then(Panel::area) {
            self.area = a;
        }
        // The view drew before a panel changed what it shows: again.
        if before != (self.body.preview_stamp(), self.area) {
            ctx.request_repaint();
        }
    }
}

impl StructureApp {
    /// The last message, at the bottom of the window.
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let Some((m, error)) = &self.message else {
            return;
        };
        let (m, error) = (m.clone(), *error);
        egui::Panel::bottom("status").show(ui, |ui| {
            let text = egui::RichText::new(m).small();
            if error {
                error_label(ui, text);
            } else {
                ui.colored_label(crate::app::ok_color(ui), text);
            }
        });
    }

    /// One panel's content.
    pub fn panel_ui(&mut self, ui: &mut egui::Ui, panel: Panel) {
        // Its section of the manual, for the table shown (help pages'
        // pattern § 1).
        if let Some(guide) = panel.guide(self.sheet(panel)) {
            crate::help::guide_button(ui, panel.title(), guide);
        }
        match panel {
            Panel::Level => self.steps_ui(ui),
            Panel::View3d => self.view_ui(ui),
            Panel::LoadRecipes => self.load_recipes_ui(ui),
            Panel::LoadTable => self.load_table_ui(ui),
            Panel::Results => self.results_ui(ui),
            Panel::Foundation => self.foundation_ui(ui),
            Panel::InTheLine => self.in_the_line_ui(ui),
            Panel::Libraries => self.libraries_ui(ui),
            Panel::Inspector => self.inspector_ui(ui),
            Panel::JointDetails => self.joint_panel_ui(ui),
            Panel::JointView => {
                self.detail_header(ui);
                self.joint_view_ui(ui);
            }
            Panel::MemberDetails => self.member_panel_ui(ui),
            Panel::Quantities => self.quantities_ui(ui),
            _ => {
                // A tab left open that is of another kind of structure.
                let why = self
                    .file
                    .as_ref()
                    .and_then(|f| panel.applies(f.structure()).err());
                match why {
                    Some(why) => {
                        ui.label(why);
                        if ui.button("Pole").on_hover_text(Panel::Pole.tip()).clicked() {
                            self.focus(Panel::Pole);
                        }
                    }
                    None => self.sheet_panel(ui, panel),
                }
            }
        }
    }

    /// The legs the placed structure opened from the line chooses one by
    /// one (empty: none, or not opened from the line).
    pub(crate) fn placed_legs(&self) -> ohl_structures::LegChoice {
        self.loads
            .info
            .as_ref()
            .map(|i| i.legs.clone())
            .unwrap_or_default()
    }

    /// The geometry of structure `t` (the file's at `revision`), standing
    /// on extension `shown` with legs `legs` chosen one by one (a placed
    /// structure's, from the line; empty: the type's): kept until one of
    /// them or the libraries change.
    pub(crate) fn geometry_of(
        &mut self,
        t: &ohl_structures::StructureType,
        revision: u64,
        shown: Option<String>,
        legs: ohl_structures::LegChoice,
    ) -> std::sync::Arc<Geometry> {
        let key = (revision, self.libs_stamp, shown, legs);
        if let Some((k, g)) = &self.geometry
            && *k == key
        {
            return std::sync::Arc::clone(g);
        }
        let g = std::sync::Arc::new(ohl_structure_edit::geometry::geometry_placed(
            t,
            &self.insulators,
            key.2.as_deref(),
            &key.3,
        ));
        self.geometry = Some((key, std::sync::Arc::clone(&g)));
        g
    }

    /// The 3D view, with the loads or the results of the menu worked in
    /// drawn over the structure.
    fn view_ui(&mut self, ui: &mut egui::Ui) {
        let Some(f) = &mut self.file else {
            return;
        };
        let t = f.structure_arc();
        let shown = self.ext.shown.clone().filter(|n| t.extension(n).is_some());
        let revision = f.revision();
        // A placed structure's legs chosen one by one (from the line): drawn
        // as its Results solve them (decided 2026-12-13).
        let legs = self.placed_legs();
        let legs_stamp = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            legs.hash(&mut h);
            h.finish()
        };
        let g = self.geometry_of(&t, revision, shown.clone(), legs);
        // The members' steel as the joint details place it, and their
        // colours by usage with results shown.
        let solids = self.member_solids(ui.ctx());
        let plates = self.plate_solids();
        let bolts = self.bolt_solids();
        let mut usage: Vec<(String, [u8; 4])> = if self.area == Area::Results {
            self.results
                .shown()
                .map(|r| {
                    r.members
                        .iter()
                        .map(|m| {
                            (
                                m.id.clone(),
                                crate::results_tab::usage_colour(m.usage, &m.governs),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        // What a paste takes out, in the colour of removal, whatever else is
        // shown.
        usage.extend(
            self.paste_removes()
                .into_iter()
                .map(|m| (m, crate::paste_window::GOES)),
        );
        let usage_key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            usage.hash(&mut h);
            self.solids.generation.hash(&mut h);
            self.profiles.hash(&mut h);
            h.finish()
        };
        // What is not there yet: a generator's members, a part to be pasted.
        let mut preview = self.body.preview.clone();
        preview.extend(self.paste_ghost());
        let Some(f) = &mut self.file else {
            return;
        };
        // Drawn again when the file, what is picked, the compass, the
        // preview, the extension shown, the solids or the usage change.
        let key = (
            f.revision(),
            self.selected.clone(),
            self.ahead.to_bits()
                ^ u64::from(self.rigid_links)
                ^ (u64::from(self.string_volumes) << 1)
                ^ (u64::from(self.joint_colors) << 2)
                ^ (u64::from(self.clash_colors) << 63)
                ^ (self.libs_stamp << 3),
            crate::body_tab::stamp_of(&preview)
                ^ shown.as_ref().map_or(0, |n| n.len() + 1)
                ^ (legs_stamp as usize),
            usage_key,
        );
        if self.drawn.as_ref() != Some(&key) {
            self.view.redraw();
            self.drawn = Some(key);
        }
        if std::mem::take(&mut self.view_fit) {
            self.view.fit();
        }
        // A row double-clicked in a table: the view on it.
        if let Some(h) = crate::tables::take_zoom(ui.ctx()) {
            let ends = match &h {
                ohl_structure_edit::geometry::Handle::Member(id) => {
                    g.members.iter().find(|m| &m.0 == id).map(|m| (m.1, m.2))
                }
                other => ohl_structure_edit::geometry::position(&g, other).map(|p| (p, p)),
            };
            if let Some((a, b)) = ends {
                let min = [0, 1, 2].map(|k| a[k].min(b[k]));
                let max = [0, 1, 2].map(|k| a[k].max(b[k]));
                self.view.zoom_on(min, max);
            }
        }
        let foundation = self.foundation_layer(ui.ctx(), &t, &g, self.view.foundation_key());
        let drawn = self.view.overlay_key();
        let overlay = match self.area {
            Area::LoadCases => self.loads.overlay(&g, drawn),
            Area::Results => self.results.overlay(drawn),
            _ => None,
        };
        let g = if self.rigid_links || g.links.is_empty() {
            g
        } else {
            let mut g = (*g).clone();
            g.links.clear();
            std::sync::Arc::new(g)
        };
        let linkable = crate::link_tool::linkable(&t);
        // The volumes on the strings, in still air (placed by the link
        // crate as the line places them).
        let volumes = if self.string_volumes {
            ohl_structure_link::string_volumes(&t, &g.strings, &self.insulators)
        } else {
            Vec::new()
        };
        // The moments of the points' offsets in the case the results show.
        let moments: Vec<(String, String)> = self
            .results
            .shown()
            .map(|r| {
                r.points
                    .iter()
                    .map(|p| {
                        (
                            p.label.clone(),
                            format!(
                                "{}: M = {:.2} kN·m{}",
                                r.case,
                                p.size() / 1000.0,
                                if p.applied {
                                    ""
                                } else {
                                    " (left out: truss joint)"
                                }
                            ),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let joint_colors = self.joint_color_list();
        let mut action = None;
        let tool = self.tool();
        self.tool_strip(ui);
        let Some(f) = &mut self.file else {
            return;
        };
        let response = self.view.ui(
            ui,
            self.rs.as_ref(),
            f,
            ViewInput {
                g: &g,
                foot: t.foot_level(),
                selected: &mut self.selected,
                grid: self.grid,
                ahead: self.ahead,
                message: &mut self.message,
                overlay,
                foundation,
                preview: &preview,
                link: self.link.as_mut(),
                linkable: &linkable,
                moments: &moments,
                volumes: &volumes,
                solids: &solids,
                plates: &plates,
                bolts: &bolts,
                bolts_generation: self.solids.generation,
                usage: &usage,
                joint_colors: &joint_colors,
                action: &mut action,
                usage_legend: self.usage_legend
                    && self.area == Area::Results
                    && self.results.shown().is_some(),
                tool,
            },
        );
        match action {
            Some(crate::view::ViewAction::LinkClick(h)) => self.link_click(h),
            Some(crate::view::ViewAction::Cancel) => self.cancel_link(),
            Some(crate::view::ViewAction::ToolClick(h, at)) => self.tool_click(h, at),
            None => {}
        }
        // The right-click menu of what was right-clicked
        // ([`crate::context_menu`]).
        if let Some(r) = response
            && let Some(on) = self.view.menu_on.clone()
        {
            r.context_menu(|ui| self.view_menu_ui(ui, &on));
        }
        self.follow_link_tool();
        if let Some(rect) = self.view.rect() {
            self.hotbar_ui(ui, rect);
        }
    }
}
