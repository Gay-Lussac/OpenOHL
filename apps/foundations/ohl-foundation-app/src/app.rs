// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The window: the menus, a line with the structure opened, and the panels —
//! the foundation and the ground on the left, the 3D view and the Section on
//! the right, each to be moved as the user likes. With a whole line opened,
//! its table is shown in their place, one click away from the structure
//! opened from it.

use std::path::{Path, PathBuf};

use eframe::{egui, egui_wgpu};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use ohl_foundation_ui::notes::{self, Tone};
use ohl_foundation_ui::{Asked, FoundationPanel, Host, PartsPage, Wanted};
use ohl_structure_link::JointOptions;
use ohl_structure_link::line_file::{is_line_file, name_of};
use ohl_ui::messages::{error_label, message};
use ohl_ui::navigation::Scheme;
use ohl_ui::programs::{Handed, STRUCTURE, Started};
use serde::{Deserialize, Serialize};

use crate::line::kept::Asked as LineAsked;
use crate::line::{LineTable, Wants};
use crate::opened::{Opened, Place};
use crate::view::{Shown, View};

const DOCK_KEY: &str = "ohl-foundations-dock";
const SETTINGS_KEY: &str = "ohl-foundations-panel";
const LINE_KEY: &str = "ohl-foundations-line";
const RECENT_KEY: &str = "ohl-foundations-recent";
const SCALE_KEY: &str = "ohl-foundations-ui-scale";
const NAVIGATION_KEY: &str = "ohl-foundations-navigation";

/// Most files remembered.
const RECENT: usize = 10;

/// The share of the window's width the left side takes by default.
const LEFT_SHARE: f32 = 0.42;

/// The program's page of the user guide.
pub const GUIDE: (&str, &str) = ("user-guide/foundations-app", "ohl-foundations");
/// On what is opened, and what is read again.
pub const OPEN_GUIDE: (&str, &str) = ("user-guide/foundations-app", "the-structure");

/// The tutorial, from an empty window to an answer.
pub const TUTORIAL: (&str, &str) = ("tutorial/foundation", "a-foundation-from-nothing");
const TUTORIAL_NAME: &str = "A foundation from nothing (tutorial)";

/// A panel of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Panel {
    /// What is picked, its pages, Run and its answer.
    Foundation,
    /// The structure and its foundation in 3D.
    View3d,
    /// The cut through the foundation.
    Section,
}

impl Panel {
    const ALL: [Panel; 3] = [Panel::Foundation, Panel::View3d, Panel::Section];

    fn title(self) -> &'static str {
        match self {
            Panel::Foundation => ohl_foundation_ui::TITLE,
            Panel::View3d => "3D view",
            Panel::Section => "Section",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Panel::Foundation => {
                "The foundation and the ground picked, edited, calculated and checked"
            }
            Panel::View3d => "The structure and what it stands on",
            Panel::Section => {
                "A cut through the foundation with the layers of the ground and the water"
            }
        }
    }
}

/// The foundation on the left, the 3D view and the Section on the right.
fn default_dock() -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::Foundation]);
    dock.main_surface_mut().split_right(
        NodeIndex::root(),
        LEFT_SHARE,
        vec![Panel::View3d, Panel::Section],
    );
    dock
}

/// The window's state.
pub struct FoundationsApp {
    rs: Option<egui_wgpu::RenderState>,
    pub panel: FoundationPanel,
    pub opened: Option<Opened>,
    /// The table of a whole line.
    pub table: Option<LineTable>,
    /// It is shown, not the structure opened.
    pub table_shown: bool,
    /// What its runs were asked last.
    line_asked: LineAsked,
    /// The library of foundation parts.
    pub parts: PartsPage,
    /// It is shown, in place of all else.
    pub parts_shown: bool,
    /// The plan angle that means ahead along the line, degrees.
    pub ahead: f64,
    view: View,
    pub dock: DockState<Panel>,
    /// The files opened before, the last one first.
    pub recent: Vec<PathBuf>,
    navigation: Scheme,
    ui_scale: f32,
    applied_scale: Option<f32>,
    /// Said at the bottom of the window (an error).
    pub message: Option<(String, bool)>,
    /// OHL-Structure, as started from here.
    pub started: Started,
    title: String,
    /// The question before the window closes, or another structure is opened.
    leaving: Option<Leaving>,
    close_now: bool,
    /// Brought to the front once the panels are drawn.
    focus: Option<Panel>,
}

/// What is done with changes not saved.
#[derive(Debug, Clone, PartialEq)]
enum Leaving {
    Close,
    Open(Place),
}

impl FoundationsApp {
    /// The window as the last one was left (`storage`).
    pub fn new(rs: Option<egui_wgpu::RenderState>, storage: Option<&dyn eframe::Storage>) -> Self {
        fn kept<T: serde::de::DeserializeOwned>(
            storage: Option<&dyn eframe::Storage>,
            key: &str,
        ) -> Option<T> {
            eframe::get_value(storage?, key)
        }
        Self {
            rs,
            panel: FoundationPanel::new(kept(storage, SETTINGS_KEY).unwrap_or_default()),
            opened: None,
            table: None,
            table_shown: false,
            line_asked: kept(storage, LINE_KEY).unwrap_or_default(),
            parts: PartsPage::default(),
            parts_shown: false,
            ahead: 0.0,
            view: View::default(),
            dock: kept(storage, DOCK_KEY).unwrap_or_else(default_dock),
            recent: kept(storage, RECENT_KEY).unwrap_or_default(),
            navigation: Scheme::load(storage, NAVIGATION_KEY),
            ui_scale: ohl_ui::style::load_scale(storage, SCALE_KEY),
            applied_scale: None,
            message: None,
            started: Started::default(),
            title: String::new(),
            leaving: None,
            close_now: false,
            focus: None,
        }
    }

    fn remember(&mut self, file: &Path) {
        let file = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
        self.recent.retain(|f| *f != file);
        self.recent.insert(0, file);
        self.recent.truncate(RECENT);
    }

    /// Opens `place`: a structure, or the table of a line.
    pub fn go_to(&mut self, place: Place) {
        if is_line_file(&place.file) {
            self.open_line(place.file);
        } else {
            self.open(place);
        }
    }

    /// Opens structure `place`. The table of a line stays beside a structure
    /// opened from it.
    pub fn open(&mut self, place: Place) {
        let of = place.line_values.as_deref().filter(|_| place.of_a_table());
        if of.is_none() {
            self.remember(&place.file);
        }
        if self.table.as_ref().is_some_and(|t| of != Some(&t.path)) {
            self.close_line();
        }
        self.opened = Some(Opened::new(place));
        (self.table_shown, self.parts_shown) = (false, false);
        self.view = View::default();
        self.message = None;
    }

    /// Opens the table of the line file `file`.
    fn open_line(&mut self, file: PathBuf) {
        self.remember(&file);
        self.close_line();
        self.table = Some(LineTable::new(file, self.line_asked.clone()));
        (self.table_shown, self.parts_shown) = (true, false);
        self.opened = None;
        self.message = None;
    }

    fn close_line(&mut self) {
        if let Some(t) = self.table.take() {
            t.stop();
            self.line_asked = t.asked.clone();
        }
        self.table_shown = false;
    }

    /// Opens `file` on its own, asked first where changes are not saved.
    pub fn open_chosen(&mut self, file: PathBuf) {
        self.ahead = 0.0;
        self.open_asked(Place {
            file,
            ..Place::default()
        });
    }

    fn open_asked(&mut self, place: Place) {
        if self.unsaved().is_empty() {
            self.go_to(place);
        } else {
            self.leaving = Some(Leaving::Open(place));
        }
    }

    /// The table of the line in place of the panels.
    fn table_ui(&mut self, ui: &mut egui::Ui) {
        let Some(t) = &mut self.table else { return };
        let ahead = t.line().map(|f| f.head.ahead_deg);
        if let Some(Wants::Open(place)) = t.ui(ui, self.panel.settings.times()) {
            self.ahead = ahead.unwrap_or_default();
            if self.opened.as_ref().is_some_and(|o| o.place == place) {
                self.table_shown = false;
            } else {
                self.open_asked(place);
            }
        }
    }

    /// Which of the two is shown: the line's table or the structure opened
    /// from it.
    fn switch(&mut self, ui: &mut egui::Ui) {
        let Some(t) = &self.table else { return };
        let line = t
            .line()
            .map_or_else(|| name_of(&t.path), |f| f.head.line.clone());
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.table_shown, true, format!("Line {line}"))
                .on_hover_text("The foundations of every structure of the line");
            match &self.opened {
                Some(o) => {
                    ui.selectable_value(&mut self.table_shown, false, o.title())
                        .on_hover_text("The structure opened from the table");
                }
                None => {
                    ui.weak("Double-click a structure to open it");
                }
            }
            if t.running() && !self.table_shown {
                ui.spinner().on_hover_text("The line's run goes on");
            }
        });
    }

    /// The library of foundation parts beside the structures in the folder
    /// `dir`, at the entry `id`.
    pub fn open_parts(&mut self, dir: &Path, id: Option<&str>) {
        use ohl_foundation_ui::Shipped;
        let start = ohl_ui::manual::shipped("libraries/start/foundation-parts");
        let examples = ohl_ui::manual::shipped("examples/foundations/FoundationParts");
        let shipped = [
            start.map(Shipped::ToStartWith),
            examples.map(Shipped::Examples),
        ];
        self.parts
            .open(dir, shipped.into_iter().flatten().collect());
        if let Some(id) = id {
            self.parts.show(id);
        }
        self.parts_shown = true;
    }

    /// The folder of the structures shown (none: nothing is opened).
    fn structures(&self) -> Option<PathBuf> {
        let of_line = || self.table.as_ref()?.path.parent().map(Path::to_path_buf);
        (self.opened.as_ref().map(|o| o.place.dir().to_path_buf())).or_else(of_line)
    }

    /// The library of what is opened, else of a folder asked for.
    fn parts_of_opened(&mut self) {
        let dir = self.structures().or_else(|| {
            let dialog = rfd::FileDialog::new().set_title("The folder of the structures");
            dialog.pick_folder()
        });
        if let Some(d) = dir {
            self.open_parts(&d, None);
        }
    }

    fn open_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Structure, or a line's structures", &["ohls", "jsonl"]);
        if let Some(o) = &self.opened {
            dialog = dialog.set_directory(o.place.dir());
        }
        if let Some(f) = dialog.pick_file() {
            self.open_chosen(f);
        }
    }

    /// Runs `with` on the panel and what it is handed (none: nothing read).
    fn with_host<R>(&mut self, with: impl FnOnce(&mut FoundationPanel, &Host) -> R) -> Option<R> {
        let o = self.opened.as_ref()?;
        o.read()?;
        let (loads, loads_warning) = o.loads_words();
        let host = Host {
            title: o.title(),
            place: format!(
                "{} {}",
                o.place.file.display(),
                o.place.placed.as_deref().unwrap_or_default()
            ),
            dir: Some(o.place.dir()),
            feet: o.feet(),
            profiles: o.profiles(),
            pole: o.pole(),
            key: o.key(),
            size: o.size(),
            loads,
            moved: o.moved(),
            loads_warning,
            of_line: o.of_line(),
            choice: Some(o.choice()),
            stands: Box::new(|| {
                let line = self.table.as_ref().and_then(LineTable::line);
                let all = line.iter().flat_map(|l| &l.places);
                let own = o.place.placed.as_deref();
                all.filter(|p| Some(p.structure.as_str()) != own)
                    .filter_map(|p| {
                        let id = p.foundation.as_ref()?.foundation_type.clone()?;
                        Some((p.structure.clone(), id))
                    })
                    .collect()
            }),
            not_ready: o.not_ready(),
            take: Box::new(|| o.taken().expect("read above")),
            guide: &crate::help::open_section,
            open: &crate::help::open,
        };
        Some(with(&mut self.panel, &host))
    }

    fn foundation_ui(&mut self, ui: &mut egui::Ui) {
        let tool = |p: &FoundationPanel| p.is_copying() || p.is_piling();
        let before = tool(&self.panel);
        let asked = self.with_host(|panel, host| panel.ui(ui, host)).flatten();
        if tool(&self.panel) && !before {
            self.view.look_at_foundation();
        }
        match asked {
            // (Once the panels are drawn.)
            Some(Asked::Section) => self.focus = Some(Panel::Section),
            Some(Asked::LoadCases) => self.open_structure(),
            Some(Asked::Parts) => {
                let near = self.structures();
                let (dir, id) = self.panel.library_wanted(near.as_deref());
                if let Some(d) = dir.or(near) {
                    self.open_parts(&d, id.as_deref());
                }
            }
            None => {}
        }
    }

    fn view_ui(&mut self, ui: &mut egui::Ui) {
        let drawn = self.view.foundation_key();
        let ctx = ui.ctx().clone();
        let foundation = (self.with_host(|panel, host| panel.scene(host, &ctx, drawn))).flatten();
        let types = (self.with_host(|panel, host| panel.types(host))).unwrap_or_default();
        let Some(o) = &self.opened else { return };
        let Some(r) = o.read() else { return };
        let feet = o.feet();
        let shown = Shown {
            geometry: &r.geometry,
            stamp: o.stamp,
            foot: r.structure.foot_level(),
            feet: &feet,
            ahead: self.ahead,
            foundation,
        };
        let mut steel = self.panel.steel_shown();
        let seen = (self.view).ui(ui, self.rs.as_ref(), shown, &mut steel, &types);
        if let Some(on) = steel {
            self.panel.show_steel(on);
        }
        if let Some(k) = seen.as_ref().and_then(|s| s.kind) {
            self.panel.make_type(k);
        }
        if seen.as_ref().is_some_and(|s| s.add) {
            self.view.look_at_foundation();
            self.with_host(FoundationPanel::add_foundation);
        }
        if seen.as_ref().is_some_and(|s| s.bars) {
            self.view.look_at_foundation();
            self.with_host(FoundationPanel::set_bars);
        }
        if seen.as_ref().is_some_and(|s| s.holes) {
            self.view.look_at_ground();
            self.with_host(FoundationPanel::set_boreholes);
        }
        self.view.taken = seen
            .and_then(|s| {
                self.with_host(|panel, host| panel.drag_in_space(ui, host, &s.response, &s.camera))
            })
            .unwrap_or(false);
    }

    /// Opens the structure in OHL-Structure, at its place in the line.
    pub fn open_structure(&mut self) {
        let Some(o) = &self.opened else { return };
        let p = &o.place;
        if p.of_a_table() {
            let id = p.placed.as_deref().unwrap_or_default();
            let words = format!(
                "Open {id} in OHL-Structure from OHL-Design: that hands it this structure's loads, \
                 the table of the line does not"
            );
            self.message = Some((words, true));
            return;
        }
        let handed = Handed {
            file: &p.file,
            insulators: p.insulators.as_deref(),
            ahead: self.ahead,
            sections: p.sections.as_deref(),
            placed: p.placed.as_deref().zip(p.line_values.as_deref()),
        };
        self.message = Some(match self.started.open(&STRUCTURE, &handed) {
            Ok(m) => (
                format!("{m}: what is saved there is read here again by itself"),
                false,
            ),
            Err(e) => (e, true),
        });
    }

    /// Brings `panel` to the front.
    pub fn show(&mut self, panel: Panel) {
        if self.dock.find_tab(&panel).is_none() {
            match self.dock.find_tab(&Panel::View3d) {
                Some(beside) if panel == Panel::Section => {
                    let _ = self.dock.set_active_tab(beside);
                    self.dock.set_focused_node_and_surface(beside.node_path());
                    self.dock.push_to_focused_leaf(panel);
                }
                _ if panel == Panel::Foundation => {
                    let tabs = vec![panel];
                    let root = NodeIndex::root();
                    (self.dock.main_surface_mut()).split_left(root, 1.0 - LEFT_SHARE, tabs);
                }
                _ => self.dock.push_to_first_leaf(panel),
            }
        }
        if let Some(at) = self.dock.find_tab(&panel) {
            let _ = self.dock.set_active_tab(at);
            self.dock.set_focused_node_and_surface(at.node_path());
        }
    }

    fn tick(&mut self, ui: &mut egui::Ui, panel: Panel) {
        let mut on = self.dock.find_tab(&panel).is_some();
        if ui
            .checkbox(&mut on, panel.title())
            .on_hover_text(panel.tip())
            .changed()
        {
            match self.dock.find_tab(&panel) {
                Some(at) if !on => {
                    self.dock.remove_tab(at);
                }
                _ => self.show(panel),
            }
        }
    }

    fn quit(&self, ui: &mut egui::Ui) {
        if ui.button("Quit").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Undo of what is shown.
    fn undo(&mut self) {
        if self.parts_shown {
            self.parts.undo();
        } else {
            self.panel.undo();
        }
    }

    /// Redo of what is shown.
    fn redo(&mut self) {
        if self.parts_shown {
            self.parts.redo();
        } else {
            self.panel.redo();
        }
    }

    /// The files with changes not saved, the library's too.
    fn unsaved(&self) -> Vec<String> {
        let mut out = self.panel.unsaved();
        out.extend(self.parts.unsaved());
        out
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let is_open = self.opened.is_some();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let open = ui.button("Open a structure\u{2026}");
                if open.on_hover_text(OPEN_A_LINE).clicked() {
                    self.open_dialog();
                }
                ui.menu_button("Open recent", |ui| {
                    for f in self.recent.clone() {
                        let name = f.file_name().unwrap_or_default().to_string_lossy();
                        let r = ui.button(name).on_hover_text(f.display().to_string());
                        if r.clicked() {
                            self.open_chosen(f);
                        }
                    }
                    if self.recent.is_empty() {
                        ui.weak("None yet");
                    }
                });
                if ui
                    .add_enabled(is_open, egui::Button::new("Open in OHL-Structure\u{2026}"))
                    .on_hover_text(OPEN_IN_STRUCTURE)
                    .clicked()
                {
                    self.open_structure();
                }
                if ui
                    .button("Foundation parts\u{2026}")
                    .on_hover_text(
                        "The library of concretes, reinforcing steels, micropiles and anchor \
                         bolts the foundations name",
                    )
                    .clicked()
                {
                    self.parts_of_opened();
                }
                ui.separator();
                if self.parts_shown {
                    let there = !self.parts.unsaved().is_empty();
                    if ui
                        .add_enabled(there, egui::Button::new("Save"))
                        .on_hover_text("The library of foundation parts")
                        .on_disabled_hover_text("Nothing to save in the library")
                        .clicked()
                    {
                        self.parts.save();
                    }
                    ui.separator();
                    self.quit(ui);
                    return;
                }
                let page = self.panel.page_unsaved();
                if ui
                    .add_enabled(page, egui::Button::new("Save"))
                    .on_hover_text("The foundation or the ground on the page shown")
                    .on_disabled_hover_text("Nothing to save on the page shown")
                    .clicked()
                {
                    self.panel.save_page();
                }
                if ui
                    .add_enabled(self.panel.editing(), egui::Button::new("Save as\u{2026}"))
                    .on_hover_text("The foundation or the ground on the page shown")
                    .on_disabled_hover_text("Open the page of the foundation or the ground first")
                    .clicked()
                {
                    self.panel.save_page_elsewhere();
                }
                ui.separator();
                self.quit(ui);
            });
            ui.menu_button("Edit", |ui| {
                let (undo, redo) = if self.parts_shown {
                    (self.parts.undo_name(), self.parts.redo_name())
                } else {
                    (self.panel.undo_name(), self.panel.redo_name())
                };
                let named = |what: &str, name: &Option<String>| match name {
                    Some(n) => format!("{what}: {n}"),
                    None => what.to_owned(),
                };
                let b = egui::Button::new(named("Undo", &undo));
                if ui.add_enabled(undo.is_some(), b).clicked() {
                    self.undo();
                }
                let b = egui::Button::new(named("Redo", &redo));
                if ui.add_enabled(redo.is_some(), b).clicked() {
                    self.redo();
                }
            });
            // (A tick menu stays open.)
            let stays = egui::containers::menu::MenuConfig::new()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
            egui::containers::menu::MenuButton::new("View")
                .config(stays)
                .ui(ui, |ui| self.view_menu(ui));
            ui.menu_button("Help", |ui| {
                if ui.button("User guide\u{2026}").clicked()
                    && let Err(e) = crate::help::open_section(GUIDE)
                {
                    self.message = Some((e, true));
                }
                let r = ui.button(format!("{TUTORIAL_NAME}\u{2026}"));
                let r = r.on_hover_text(
                    "Step by step with the example pylon: ground, foundation, bars, Run, the answer",
                );
                if r.clicked()
                    && let Err(e) = crate::help::open_section(TUTORIAL)
                {
                    self.message = Some((e, true));
                }
                let notices = ohl_ui::manual::shipped(ohl_ui::manual::NOTICES);
                if let Some(Err(e)) = ohl_ui::manual::notices_button(ui, notices, crate::help::open)
                {
                    self.message = Some((e, true));
                }
                ui.separator();
                ui.weak(format!("OHL-Foundations {}", crate::VERSION));
                ui.weak("In active development (not approved yet)");
                ui.weak("AGPL-3.0-or-later");
            });
        });
    }

    fn view_menu(&mut self, ui: &mut egui::Ui) {
        for p in Panel::ALL {
            self.tick(ui, p);
        }
        ui.separator();
        ui.menu_button("Navigation", |ui| {
            Scheme::menu(ui, &mut self.navigation);
        });
        ui.menu_button("UI scale", |ui| {
            let tip = "The size of the whole window's text and controls (kept)";
            ohl_ui::style::scale_menu(ui, &mut self.ui_scale, Some(tip));
        });
        if ui
            .button("Reset layout")
            .on_hover_text("The foundation on the left, the 3D view and the Section on the right")
            .clicked()
        {
            self.dock = default_dock();
        }
    }

    /// The structure opened, over the panels.
    fn header(&mut self, ui: &mut egui::Ui) {
        let Some(o) = &mut self.opened else { return };
        let mut structure = false;
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(o.title())
                .on_hover_text(o.place.file.display().to_string());
            if let Some(r) = o.read() {
                let d = r.structure.detail();
                ui.label(format!("Level {} \u{2014} {}", d.level(), d.name()));
                let names: Vec<&String> = r.structure.extensions.iter().map(|e| &e.name).collect();
                if !names.is_empty() {
                    ui.separator();
                    ui.label("Extension").on_hover_text(
                        "The height extension it stands on: the line's, taken again whenever the \
                         line changes it",
                    );
                    let now = o.extension().unwrap_or("none").to_owned();
                    egui::ComboBox::from_id_salt("extension")
                        .selected_text(&now)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(o.extension().is_none(), "none")
                                .clicked()
                            {
                                chosen = Some(None);
                            }
                            for n in names {
                                let on = o.extension() == Some(n);
                                if ui.selectable_label(on, n).clicked() {
                                    chosen = Some(Some(n.clone()));
                                }
                            }
                        });
                }
                if d.level() >= 4 {
                    ui.separator();
                    joint_options(ui, &mut o.options);
                }
            }
            ui.separator();
            structure = ui
                .button("Open in OHL-Structure\u{2026}")
                .on_hover_text(OPEN_IN_STRUCTURE)
                .clicked();
            if o.is_reading() {
                ui.spinner().on_hover_text("Reading its files");
            }
        });
        if let Some(e) = &o.error {
            error_label(ui, format!("It does not read now: {e}"));
        }
        let problems = o.read().map_or(&[][..], |r| &r.problems);
        notes::show(ui, "structure-problems", 90.0, problems, Tone::Warning);
        if let Some(e) = chosen {
            o.stand_on(e);
        }
        if structure {
            self.open_structure();
        }
    }

    fn start_page(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.add(ohl_ui::icons::mark(ui.ctx(), 72.0));
            ui.heading("OHL-Foundations");
            ui.label("What a structure stands on: picked, edited, calculated and checked.");
            ui.weak("In active development (not approved yet)");
            ui.add_space(12.0);
            if ui.button("Open a structure\u{2026}").clicked() {
                self.open_dialog();
            }
            if ui
                .button("Foundation parts\u{2026}")
                .on_hover_text("The library of concretes, bars, micropiles and anchor bolts")
                .clicked()
            {
                self.parts_of_opened();
            }
            ui.add_space(6.0);
            ui.weak(
                "With its loads from the line: pick a structure in OHL-Design, then Open in \
                 OHL-Foundations\u{2026}",
            );
            ui.weak(
                "Of a whole line in a table: in OHL-Design, Structures \u{203a} Foundations of every \
                 structure\u{2026}",
            );
            for (words, page) in [
                ("How it gets the loads: user guide \u{2197}".to_owned(), OPEN_GUIDE),
                (format!("New here? {TUTORIAL_NAME} \u{2197}"), TUTORIAL),
            ] {
                if ui.link(words).clicked()
                    && let Err(e) = crate::help::open_section(page)
                {
                    self.message = Some((e, true));
                }
            }
            ui.add_space(12.0);
            for f in self.recent.clone() {
                let name = f.file_name().unwrap_or_default().to_string_lossy();
                let r = ui.link(name).on_hover_text(f.display().to_string());
                if r.clicked() {
                    self.open_chosen(f);
                }
            }
        });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let key = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        // (Save from within a field too: it is written as it is typed.)
        if self.parts_shown {
            if key(Modifiers::COMMAND, Key::S) && !self.parts.unsaved().is_empty() {
                self.parts.save();
            }
        } else if key(shift, Key::S) {
            self.panel.save_page_elsewhere();
        } else if key(Modifiers::COMMAND, Key::S) && self.panel.page_unsaved() {
            self.panel.save_page();
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if key(shift, Key::Z) || key(Modifiers::COMMAND, Key::Y) {
            self.redo();
        } else if key(Modifiers::COMMAND, Key::Z) {
            self.undo();
        }
        if key(Modifiers::COMMAND, Key::O) {
            self.open_dialog();
        }
        if key(Modifiers::COMMAND, Key::Q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let popup = egui::Popup::is_any_open(ctx);
        if self.parts_shown && self.parts.asking() {
            if !popup && key(Modifiers::NONE, Key::Escape) {
                self.parts.cancel_question();
            }
            return;
        }
        if self.panel.asking() && !popup && key(Modifiers::NONE, Key::Escape) {
            self.panel.cancel_question();
        }
    }

    /// Changes not saved are asked about before the window closes or another
    /// structure is opened.
    fn leaving_question(&mut self, ctx: &egui::Context) {
        let unsaved = self.unsaved();
        if ctx.input(|i| i.viewport().close_requested()) && !unsaved.is_empty() && !self.close_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leaving = Some(Leaving::Close);
        }
        let Some(leaving) = self.leaving.clone() else {
            return;
        };
        let (mut go, mut stay) = (false, false);
        egui::Window::new("Changes not saved")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                let text = format!("Not saved: {}. Save first?", unsaved.join(", "));
                let guide = ohl_foundation_ui::SAVE_GUIDE;
                ohl_ui::tool_window::intro(ui, &text, "", "leaving", || {
                    crate::help::open_section(guide)
                });
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        // (Its question or why not is in the panel.)
                        go = self.panel.save_all();
                        if go && !self.parts.unsaved().is_empty() {
                            go = self.parts.save();
                            self.parts_shown = !go;
                        }
                        stay = !go;
                    }
                    go |= ui.button("Don't save").clicked();
                    stay |= ui.button("Cancel").clicked();
                });
            });
        if stay {
            self.leaving = None;
        }
        if !go {
            return;
        }
        self.leaving = None;
        match leaving {
            Leaving::Close => {
                self.close_now = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Leaving::Open(place) => {
                self.panel.drop_changes();
                self.parts.drop_changes();
                self.go_to(place);
            }
        }
    }

    fn name_window(&mut self, ctx: &egui::Context) {
        let star = if self.unsaved().is_empty() { "" } else { "* " };
        let line = self.table.as_ref().filter(|_| self.table_shown);
        let title = match &self.opened {
            _ if self.parts_shown => {
                format!("{} \u{2014} {star}foundation parts", crate::APP_NAME)
            }
            _ if line.is_some() => {
                let t = line.expect("just seen");
                let line = t
                    .line()
                    .map_or_else(|| name_of(&t.path), |f| f.head.line.clone());
                format!("{} \u{2014} {star}line {line}", crate::APP_NAME)
            }
            Some(o) => format!("{} \u{2014} {star}{}", crate::APP_NAME, o.title()),
            None => crate::APP_NAME.to_owned(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn status(&mut self, ui: &mut egui::Ui) {
        let Some((text, error)) = &self.message else {
            return;
        };
        egui::Panel::bottom("status").show(ui, |ui| {
            if *error {
                error_label(ui, text);
            } else {
                message(ui, egui::RichText::new(text).weak(), None);
            }
        });
    }
}

#[cfg(test)]
impl FoundationsApp {
    /// What the 3D view draws of the foundation, as a number.
    pub fn foundation_drawn(&mut self) -> Option<u64> {
        let ctx = egui::Context::default();
        let drawn = self.with_host(|panel, host| panel.scene(host, &ctx, None));
        drawn.flatten().map(|d| d.0)
    }

    /// The 3D view close to the foundation: `half` m to all sides.
    pub fn look_at_the_feet(&mut self, half: f64) {
        let feet = self.opened.as_ref().map(Opened::feet).unwrap_or_default();
        self.view.look_at(&feet, half);
    }

    /// `panel` is open.
    pub fn is_open(&self, panel: Panel) -> bool {
        self.dock.find_tab(&panel).is_some()
    }
}

/// On the button that opens a file.
const OPEN_A_LINE: &str = "A structure file, or the file of a whole line's structures that \
     OHL-Design writes (Structures \u{203a} Foundations of every structure\u{2026})";

/// On the buttons that lead to OHL-Structure.
const OPEN_IN_STRUCTURE: &str = "The structure itself and its load cases are changed there; what \
     is saved is read here again by itself. If it is open there already, go on in that window";

/// The level 4 options the structure is solved with, as OHL-Structure's
/// Results.
fn joint_options(ui: &mut egui::Ui, options: &mut JointOptions) {
    ui.checkbox(&mut options.end_releases, "End releases")
        .on_hover_text(
            "Each load case solved with and without the ends released as the joints' bolts hold \
             them; both load the foundation. About twice the time",
        );
    ui.checkbox(&mut options.bolt_slip, "Bolt slip")
        .on_hover_text(
            "Each load case solved with and without the slip in the bolts' holes; both load the \
             foundation. About twice the time",
        );
}

struct Tabs<'a>(&'a mut FoundationsApp);

impl TabViewer for Tabs<'_> {
    type Tab = Panel;

    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::new(("ohl-foundations-panel", *tab))
    }

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        tab.title().into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        if self.0.opened.as_ref().is_none_or(|o| o.read().is_none()) {
            ui.weak("The structure is being read");
            return;
        }
        match tab {
            Panel::Foundation => self.0.foundation_ui(ui),
            Panel::View3d => self.0.view_ui(ui),
            Panel::Section => {
                self.0.with_host(|panel, host| panel.section(ui, host));
            }
        }
    }

    fn scroll_bars(&self, _: &Panel) -> [bool; 2] {
        [false, false]
    }
}

impl eframe::App for FoundationsApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, DOCK_KEY, &self.dock);
        eframe::set_value(storage, SETTINGS_KEY, &self.panel.settings);
        eframe::set_value(storage, RECENT_KEY, &self.recent);
        ohl_ui::style::save_scale(storage, SCALE_KEY, self.ui_scale);
        self.navigation.save(storage, NAVIGATION_KEY);
        let asked = self.table.as_ref().map_or(&self.line_asked, |t| &t.asked);
        eframe::set_value(storage, LINE_KEY, asked);
    }

    fn on_exit(&mut self) {
        // (What a run going on has done is written first.)
        if let Some(t) = &mut self.table {
            t.leave();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(test)]
        crate::tests::watch_colours(&ctx);
        self.navigation.mouse().set(&ctx);
        if self.applied_scale != Some(self.ui_scale) {
            if self.applied_scale.is_none() {
                ohl_ui::style::apply(&ctx);
                ctx.all_styles_mut(|s| s.spacing.interact_size.y = 22.0);
            }
            ctx.set_zoom_factor(self.ui_scale);
            self.applied_scale = Some(self.ui_scale);
        }
        self.keys(&ctx);
        self.leaving_question(&ctx);
        self.name_window(&ctx);
        if let Some(said) = self.opened.as_mut().and_then(|o| o.follow(&ctx)) {
            self.message = Some((said, false));
        }
        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        self.status(ui);
        if self.parts_shown {
            if let Some(t) = &mut self.table {
                t.follow(&ctx);
            }
            let wanted = egui::CentralPanel::default()
                .show(ui, |ui| self.parts.ui(ui, &crate::help::open_section))
                .inner;
            if wanted == Some(Wanted::Back) {
                self.parts_shown = false;
            }
            return;
        }
        if let Some(t) = &mut self.table {
            t.follow(&ctx);
            egui::Panel::top("line-or-structure").show(ui, |ui| self.switch(ui));
            if self.opened.is_none() || self.table_shown {
                egui::CentralPanel::default().show(ui, |ui| self.table_ui(ui));
                return;
            }
        }
        if self.opened.is_none() {
            egui::CentralPanel::default().show(ui, |ui| self.start_page(ui));
            return;
        }
        egui::Panel::top("header").show(ui, |ui| self.header(ui));
        let mut dock = std::mem::replace(&mut self.dock, DockState::new(Vec::new()));
        let mut asked = Tabs(self);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                DockArea::new(&mut dock)
                    .show_close_buttons(true)
                    .show_leaf_close_all_buttons(false)
                    .show_inside(ui, &mut asked);
            });
        self.dock = dock;
        if let Some(p) = self.focus.take() {
            self.show(p);
        }
    }
}
