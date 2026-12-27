// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure screen of the line application (the Edit tool on a
//! structure, Strings and points… in Properties): a structure type
//! (`.ohls`) in its own axes (x right of the line, y ahead, z up, 0;0 at
//! the centre) — the tables on the left, its 3D view on the right (the
//! divider dragged, its place kept for the session). Only the basics are
//! edited here: the attachment points, the strings (insulators) and the
//! wire points with their sets. The body (joints, members, sections,
//! materials, supports, generators, pole, extensions, load cases) is
//! drawn for context and edited in the structure application
//! (`ohl-structure`): **Edit in the structure application…**. Points and
//! wire points are picked and dragged in the view (snapped to a grid or
//! to a joint); strings come from presets. Every change is made in the
//! file as edited (the library page saves it, and every structure of the
//! type follows).
//!
//! **Attachment points and their joints** (2026-10-21): each attachment
//! point is linked to a joint of the type, at an optional offset (a rigid
//! link, drawn as a magenta rod; Show › rigid links). The Attachment
//! points table gives its joint (chosen among the attach joints), where
//! it is, its offset and its length; moving a linked point (typing where
//! it is, or dragging it) keeps it on its joint and changes its offset
//! (decided 2026-10-21), releasing it on another attach joint
//! relinks it there. The **Link** tool (its button, or the hotbar's Link
//! tool held): click a point, then a ringed joint — the point is linked
//! there; a right-click or Escape cancels. A point not on the joint
//! (farther than 1 mm) — with the Link tool or its joint chosen in the
//! table — asks first, as everywhere else (decided 2026-11-16, the shared
//! [`ohl_ui::link_question`]): onto the joint (the default) or its
//! position kept at an offset ([`LinkAsk`]). Only attach joints
//! are ringed and take a link; another joint under the pointer says "not
//! an attach joint: set its kind to attach in OHL-Structure". A row's
//! menu unlinks a point (it keeps its place, standing alone, linked to no
//! joint; the joint it left is no attach joint once nothing is on it).

use eframe::egui;
use eframe::egui_wgpu;
use ohl_render::{Bounds, Camera, GpuScene, Renderer, Scene};
use ohl_structure_edit::{self as edit, StringChange, compass_radius, pick, polar, position};
use ohl_structures::{InsulatorLibrary, LibraryItem, StructureType};
use toml_edit::DocumentMut;

/// The edits are those of the structure application
/// (`ohl-structure-edit`): one implementation for both.
pub use ohl_structure_edit::{Geometry, Handle, Removal, geometry};

/// The page and section the structure screen's **Structure screen: user
/// guide ↗** opens (a type's Structure page and the Structure editor).
pub const HELP: (&str, &str) = ("user-guide/structure-screen", "the-structure-screen");

/// The label of the button opening the structure application.
pub const EDIT_IN_APP: &str = "Open this type in OHL-Structure…";

/// The 3D view's name (for screen readers and tests).
pub const VIEW_LABEL: &str = "Structure in 3D";

/// The table shown left of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sheet {
    /// Attachment points of the structure (where insulators hang).
    #[default]
    Points,
    /// Insulators (strings).
    Strings,
    /// Wire attachment points (where a string ends).
    Wires,
    /// Set points (where a wire is strung).
    Sets,
}

/// What the workspace asks of the application.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Save an insulator assembly (`.ohli` text) into the insulator library.
    SaveInsulator {
        /// Its id.
        id: String,
        /// The file's text.
        text: String,
    },
    /// Open the insulator library (to import, export, edit assemblies).
    OpenInsulators,
    /// Open the structure in the structure application (its body, the
    /// design: what this screen does not edit).
    EditInStructureApp,
    /// Make a library entry from string `0` (no entry yet) and point the
    /// string at it: the Edit window of a placed structure
    /// ([`crate::placed_strings`]), one command.
    MakeStringEntry(String),
}

/// A drag moving a joint or a (wire) point.
#[derive(Debug, Clone)]
struct Move {
    handle: Handle,
    /// A point of the plane it moves in (facing the camera).
    on: [f64; 3],
    /// The plane's normal.
    normal: [f64; 3],
    /// The points, wire points and strings when it started: each frame
    /// puts them from there by the strings' rule ([`crate::string_drag`]),
    /// so the lengths do not wander with the rounding of the file.
    start: crate::string_drag::Net,
}

/// State of the workspace.
pub struct Workspace {
    /// Shown instead of the fields of the file.
    pub on: bool,
    /// The type as last read (kept while the file as edited does not read).
    shown: Option<StructureType>,
    /// The text `shown` was read from.
    read_from: String,
    camera: Option<Camera>,
    renderer: Option<Renderer>,
    gpu: Option<GpuScene>,
    texture: Option<egui::TextureId>,
    /// The scene needs building.
    dirty: bool,
    /// Picked, in order (two joints: a member between them).
    pub selected: Vec<Handle>,
    drag: Option<Move>,
    /// The table shown.
    pub sheet: Sheet,
    /// Grid a dragged joint or point snaps to, m (0: none).
    pub grid: f64,
    /// Length of a new string (presets), m.
    pub string_length: f64,
    /// A deletion waiting for its confirmation.
    pub confirm: Option<Removal>,
    /// The angle that means ahead (the compass), as the project or the
    /// user counts angles.
    pub ahead: f64,
    /// What the last action did (or why not: `true`).
    pub message: Option<(String, bool)>,
    /// What it asks of the application (taken by it).
    pub request: Option<Request>,
    /// Its own **Edit in the structure application…** button (a structure
    /// without a file has its own: make it a file first).
    pub app_button: bool,
    /// The line's structure it was opened from (the Edit tool on a
    /// structure): its button opens that structure in OHL-Structure, with
    /// the loads the line puts on it (decided 2026-10-25), the type alone
    /// beside it.
    pub placed: Option<String>,
    /// The structure application asked for `placed` (else the type alone).
    pub open_placed: bool,
    /// The Link tool: held (`Some`), with the point chosen (`Some(Some)`).
    pub link: Option<Option<String>>,
    /// The hotbar holds the Link tool (set by the application each frame):
    /// the screen's Link tool is held too.
    pub link_held: bool,
    /// The rigid links drawn.
    pub rigid_links: bool,
    /// The joint under the pointer with the Link tool and a point chosen.
    pub link_hover: Option<String>,
    /// Where the view was drawn last and its camera (tests).
    #[cfg_attr(not(test), allow(dead_code))]
    last: Option<(egui::Rect, Camera)>,
    /// [`Workspace::link_held`] in the last frame.
    held_before: bool,
    /// A link waiting for its answer: the point is not on the joint (decided
    /// 2026-11-16: "also in OHL design" — asked as everywhere else).
    pub link_ask: Option<LinkAsk>,
    /// A placed structure's **Edit** window (decided 2026-11-18): the
    /// structure's orientation (its true bearings); its strings' parameters
    /// come from their library entries (read-only), there is no Wire
    /// points table, a string is set by its two angles
    /// ([`crate::placed_strings`]) and positions are written exactly.
    pub library_strings: Option<f64>,
    /// A row to show (a click in the view): its table, scrolled to, its
    /// first value focused.
    pub focus: Option<(Sheet, String)>,
}

/// A link on the structure screen waiting for its answer (the Link tool,
/// or a point's joint chosen in the Attachment points table): the point
/// is farther than [`ohl_structures::ON_JOINT`] from the joint — onto the
/// joint (the default) or its position kept at an offset
/// ([`ohl_ui::link_question`]).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkAsk {
    /// The attachment point.
    pub label: String,
    /// The joint.
    pub joint: String,
    /// From the joint to the point as it is, the type's axes, m.
    pub offset: [f64; 3],
    /// The answer (default: onto the joint).
    pub how: edit::links::LinkHow,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            on: false,
            shown: None,
            read_from: String::new(),
            camera: None,
            renderer: None,
            gpu: None,
            texture: None,
            dirty: true,
            selected: Vec::new(),
            drag: None,
            sheet: Sheet::default(),
            grid: 0.05,
            string_length: 4.0,
            confirm: None,
            message: None,
            ahead: 0.0,
            request: None,
            app_button: true,
            placed: None,
            open_placed: false,
            link: None,
            link_held: false,
            rigid_links: true,
            link_hover: None,
            last: None,
            held_before: false,
            link_ask: None,
            library_strings: None,
            focus: None,
        }
    }
}

const STEEL: [u8; 4] = [215, 215, 220, 255];
const BARE: [u8; 4] = [200, 170, 110, 255];
const STICK: [u8; 4] = [150, 150, 160, 255];
const STRING: [u8; 4] = [120, 180, 255, 255];
const POINT: [u8; 4] = [255, 150, 60, 255];
const WIRE: [u8; 4] = [90, 200, 255, 255];
const PICKED: [u8; 4] = [255, 235, 60, 255];
/// An attach joint (strings hang here).
const ATTACH: [u8; 4] = [255, 170, 40, 255];

impl Workspace {
    /// Reads the file as edited again when it changed (what is drawn
    /// follows).
    fn refresh(&mut self, doc: &DocumentMut) {
        let text = doc.to_string();
        if text == self.read_from && self.shown.is_some() {
            return;
        }
        if let Ok(t) = StructureType::parse(std::path::Path::new("type.ohls"), &text) {
            self.shown = Some(t);
        }
        self.read_from = text;
        self.dirty = true;
    }

    /// Draws its scene again on the next frame.
    pub fn redraw(&mut self) {
        self.dirty = true;
    }

    /// The type as last read.
    pub fn shown(&self) -> Option<&StructureType> {
        self.shown.as_ref()
    }

    /// Where `p` (the type's axes) was drawn in its view last (tests).
    #[cfg(test)]
    pub fn screen_of(&self, p: [f64; 3]) -> Option<egui::Pos2> {
        let (rect, camera) = self.last?;
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        camera.projector(size)(p).map(|(q, _)| rect.min + egui::vec2(q[0] as f32, q[1] as f32))
    }

    fn scene(&self, g: &Geometry, foot: f64) -> Scene {
        let mut s = Scene::new([0.0; 3]);
        // The ground at the feet, a 1 m grid; the axes at the origin.
        let extent = g
            .joints
            .iter()
            .map(|j| j.1)
            .chain(g.points.iter().map(|p| p.1))
            .chain(g.wires.iter().map(|w| w.1))
            .chain(g.sticks.iter().flatten().copied())
            .map(|p| p[0].abs().max(p[1].abs()))
            .fold(5.0_f64, f64::max)
            .ceil()
            + 2.0;
        let n = extent as i64;
        for k in -n..=n {
            let v = k as f64;
            let c = if k % 5 == 0 {
                [70, 74, 82, 255]
            } else {
                [45, 48, 54, 255]
            };
            s.polyline(&[[v, -extent, foot], [v, extent, foot]], c, 1.0);
            s.polyline(&[[-extent, v, foot], [extent, v, foot]], c, 1.0);
        }
        s.polyline(&[[0.0; 3], [3.0, 0.0, 0.0]], [230, 80, 70, 255], 2.5);
        s.polyline(&[[0.0; 3], [0.0, 3.0, 0.0]], [90, 200, 90, 255], 2.5);
        s.polyline(&[[0.0; 3], [0.0, 0.0, 3.0]], [90, 140, 240, 255], 2.5);
        // The compass on the ground at the feet: the angles as counted.
        crate::editors::draw_compass(&mut s, compass_radius(g), self.ahead, None, foot);
        for l in &g.sticks {
            s.polyline(l, STICK, 1.5);
        }
        let picked = |h: Handle| self.selected.contains(&h);
        for (id, a, b, section) in &g.members {
            let c = if picked(Handle::Member(id.clone())) {
                PICKED
            } else if *section {
                STEEL
            } else {
                BARE
            };
            s.polyline(&[*a, *b], c, 1.8);
        }
        for (_, a, b) in &g.strings {
            s.polyline(&[*a, *b], STRING, 2.5);
        }
        // The rigid links: solid rods from the joints to the points.
        if self.rigid_links {
            for l in &g.links {
                let c = if picked(Handle::Point(l.label.clone())) {
                    PICKED
                } else {
                    crate::link_tool::RIGID
                };
                s.polyline(&[l.from, l.to], c, 4.0);
            }
        }
        for (id, p, support) in &g.joints {
            let (c, size) = match (picked(Handle::Joint(id.clone())), support) {
                (true, _) => (PICKED, 11.0),
                _ if g.attach.contains(id) => (ATTACH, 8.0),
                (false, true) => ([110, 220, 120, 255], 9.0),
                (false, false) => (STEEL, 6.0),
            };
            s.point(*p, c, size);
        }
        for (l, p) in &g.points {
            let c = if picked(Handle::Point(l.clone())) {
                PICKED
            } else {
                POINT
            };
            s.point(*p, c, 10.0);
        }
        for (l, p, _) in &g.wires {
            let c = if picked(Handle::Wire(l.clone())) {
                PICKED
            } else {
                WIRE
            };
            s.point(*p, c, 10.0);
        }
        s
    }

    /// The structure screen: its level and what it holds, Edit in the
    /// structure application…, the tools; the tables on the left, the view
    /// on the right. `doc` is the file as edited; `true` when it was
    /// changed. `note`: the structures of the line with this type.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut DocumentMut,
        rs: Option<&egui_wgpu::RenderState>,
        insulators: &InsulatorLibrary,
        note: &str,
    ) -> bool {
        self.refresh(doc);
        let Some(t) = self.shown.clone() else {
            ui.label("The file does not read yet: see the error above (Fields to correct it).");
            return false;
        };
        let mut changed = false;
        // The level, worked out from the content; the basics it holds; the
        // body (drawn only) and the structure application for it.
        ui.horizontal_wrapped(|ui| {
            crate::help::guide_button(ui, "Structure screen", HELP);
            ui.separator();
            let d = t.detail();
            let level = ui.strong(format!("Level {} — {}", d.level(), d.name()));
            // Provisional bolts hold a tower at level 3 (decided
            // 2026-11-18): said.
            if let Some(why) = t.level_note() {
                level.on_hover_text(&why);
                ui.label(egui::RichText::new(why).small().weak());
            }
            ui.separator();
            let sets = t.wires.iter().filter(|w| w.set.is_some()).count();
            ui.label(format!(
                "{} attachment point(s), {} string(s), {} wire point(s), {} set(s)",
                t.points.len(),
                t.strings.len(),
                t.wires.len(),
                sets
            ));
            ui.separator();
            ui.label(note);
            ui.separator();
            // Opened from a structure of the line: that structure, with
            // its loads, first; the type alone beside it.
            if self.app_button
                && let Some(placed) = self.placed.clone()
            {
                if ui
                    .button(format!("Open {placed} in OHL-Structure…"))
                    .on_hover_text(format!(
                        "Structure {placed} in OHL-Structure (its own window) with the loads \
                         the line puts on it — its load cases, to see and edit; the body is \
                         its type's: saved there, every structure of the type follows"
                    ))
                    .clicked()
                {
                    self.open_placed = true;
                    self.request = Some(Request::EditInStructureApp);
                }
                if ui
                    .small_button("the type alone…")
                    .on_hover_text("The structure type in OHL-Structure, without the line's loads")
                    .clicked()
                {
                    self.open_placed = false;
                    self.request = Some(Request::EditInStructureApp);
                }
            } else if self.app_button
                && ui
                    .button(EDIT_IN_APP)
                    .on_hover_text(
                        "The body (joints, members, sections, materials, supports, generators, \
                         pole, extensions) and its design (load cases, analysis) are edited \
                         in OHL-Structure, a window of its own; saved there, the \
                         line follows. The type alone, without loads: for a placed \
                         structure's loads use Open in OHL-Structure… on that structure",
                    )
                    .clicked()
            {
                self.open_placed = false;
                self.request = Some(Request::EditInStructureApp);
            }
        });
        if !t.members.is_empty() || !t.nodes.is_empty() {
            ui.label(
                egui::RichText::new(format!(
                    "Body: {} joint(s), {} member(s) — drawn here, edited in the structure \
                     application",
                    t.nodes.len(),
                    t.members.len()
                ))
                .small()
                .weak(),
            );
        }
        changed |= self.tools(ui, doc, &t);
        if let Some((m, error)) = &self.message {
            let text = egui::RichText::new(m).small();
            if *error {
                crate::menu::error_label(ui, text);
            } else {
                ui.colored_label(crate::menu::ok_color(ui), text);
            }
        }
        changed |= self.confirm_ui(ui, doc, &t);
        let ctx = ui.ctx().clone();
        changed |= self.link_ask_window(&ctx, doc);
        let g = geometry(&t, insulators);
        // Split: the tables left, the view right (the divider is dragged;
        // egui keeps its place for the session).
        let width = ui.available_width();
        egui::Panel::left(egui::Id::new("type-workspace-tables"))
            .resizable(true)
            .default_size((width * 0.45).max(280.0))
            .min_size(220.0)
            .show(ui, |ui| {
                changed |= self.tables(ui, doc, &t, &g, insulators);
            });
        egui::CentralPanel::default().show(ui, |ui| {
            changed |= self.view(ui, doc, rs, &t, &g);
        });
        if changed {
            self.refresh(doc);
        }
        changed
    }

    fn tools(&mut self, ui: &mut egui::Ui, doc: &mut DocumentMut, t: &StructureType) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("snap");
            crate::style::field(
                ui,
                egui::DragValue::new(&mut self.grid)
                    .range(0.0..=5.0)
                    .speed(0.01)
                    .max_decimals(3)
                    .suffix(" m"),
            )
            .on_hover_text("A dragged point snaps to this grid (0: none), or onto a joint");
            ui.separator();
            if ui
                .button("+ Attachment point")
                .on_hover_text(
                    "A point where strings hang, beside the point picked (or at the top of the \
                     centre); drag it in the view or type where it is",
                )
                .clicked()
            {
                let at = match self.selected.last() {
                    Some(Handle::Point(l)) => t
                        .points
                        .iter()
                        .find(|p| &p.label == l)
                        .map(|p| p.position().map(|v| v.si()))
                        .map(|p| [-p[0], p[1], p[2]]),
                    _ => None,
                }
                .unwrap_or_else(|| {
                    let top = t
                        .points
                        .iter()
                        .map(|p| p.position()[2].si())
                        .fold(f64::NAN, f64::max);
                    [0.0, 0.0, if top.is_finite() { top } else { 20.0 }]
                });
                let l = edit::add_point(doc, t, at);
                self.selected = vec![Handle::Point(l.clone())];
                self.message = Some((format!("added attachment point {l}"), false));
                changed = true;
            }
            ui.separator();
            let tops: Vec<String> = self
                .selected
                .iter()
                .filter_map(|h| match h {
                    Handle::Point(l) | Handle::Wire(l) => Some(l.clone()),
                    _ => None,
                })
                .collect();
            // The Edit window's strings come from the library (its Strings
            // table), not of a length typed here.
            let typed = self.library_strings.is_none();
            if typed {
                ui.label("string");
                crate::style::field(
                    ui,
                    egui::DragValue::new(&mut self.string_length)
                        .range(0.05..=50.0)
                        .speed(0.05)
                        .max_decimals(3)
                        .suffix(" m"),
                );
            }
            for (name, n, help) in [
                (
                    "One string",
                    1,
                    "A string from the point picked down to a new wire point (its set: Sets)",
                ),
                (
                    "Two strings to one wire point",
                    2,
                    "Two strings from the two points picked to one wire point below their middle",
                ),
            ]
            .into_iter()
            .filter(|_| typed)
            {
                if ui
                    .add_enabled(tops.len() == n, egui::Button::new(name))
                    .on_hover_text(help)
                    .on_disabled_hover_text(if n == 1 {
                        "Pick one point (or a wire point: a string below it)"
                    } else {
                        "Pick two points (Shift + click the second)"
                    })
                    .clicked()
                {
                    match edit::add_strings(doc, t, &tops, self.string_length) {
                        Ok(w) => {
                            self.message = Some((
                                format!("added the strings to wire point {w}: put its set in Sets"),
                                false,
                            ));
                            self.selected = vec![Handle::Wire(w)];
                            changed = true;
                        }
                        Err(e) => self.message = Some((e, true)),
                    }
                }
            }
            ui.separator();
            let mut held = self.link.is_some() || self.link_held;
            if ui
                .toggle_value(&mut held, "Link")
                .on_hover_text(
                    "The Link tool: click an attachment point, then a ringed joint to link it \
                     there where it is (its distance kept as the offset); right-click or \
                     Escape: cancel",
                )
                .changed()
            {
                self.link = held.then_some(None);
                self.message = Some((
                    if held {
                        "Link: click an attachment point, then the joint to link it to".into()
                    } else {
                        "Link tool let go".into()
                    },
                    false,
                ));
            }
            if ui
                .checkbox(&mut self.rigid_links, "rigid links")
                .on_hover_text(
                    "The rigid links drawn: from a joint to an attachment point at an offset \
                     (magenta; none at zero offset)",
                )
                .changed()
            {
                self.dirty = true;
            }
            ui.separator();
            if ui
                .add_enabled(self.selected.len() == 1, egui::Button::new("Delete…"))
                .on_hover_text("Delete what is picked, with what goes with it (asks first)")
                .clicked()
            {
                self.confirm = Some(edit::removal(t, &self.selected[0]));
            }
            if ui
                .button("Fit")
                .on_hover_text("Show the whole structure")
                .clicked()
            {
                self.camera = None;
            }
            if !self.selected.is_empty() {
                ui.label(
                    egui::RichText::new(
                        self.selected
                            .iter()
                            .map(Handle::describe)
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                    .color(egui::Color32::from_rgb(255, 235, 60)),
                );
            }
        });
        changed
    }

    fn confirm_ui(&mut self, ui: &mut egui::Ui, doc: &mut DocumentMut, _t: &StructureType) -> bool {
        let Some(r) = self.confirm.clone() else {
            return false;
        };
        let mut changed = false;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label("Delete, with everything that goes with it:");
            egui::ScrollArea::vertical()
                .max_height(90.0)
                .id_salt("type-workspace-removal")
                .show(ui, |ui| {
                    for l in r.lines() {
                        ui.label(l);
                    }
                });
            ui.horizontal(|ui| {
                if ui.button("Delete").clicked() {
                    edit::remove(doc, &r);
                    self.selected.clear();
                    self.message = Some((format!("deleted {}", r.lines().join("; ")), false));
                    self.confirm = None;
                    changed = true;
                }
                if ui.button("Cancel").clicked() {
                    self.confirm = None;
                }
            });
        });
        changed
    }

    fn view(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut DocumentMut,
        rs: Option<&egui_wgpu::RenderState>,
        t: &StructureType,
        g: &Geometry,
    ) -> bool {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, VIEW_LABEL));
        let Some(rs) = rs else {
            ui.painter_at(rect).text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "The structure's 3D view needs a GPU (wgpu).",
                egui::FontId::proportional(13.0),
                ui.visuals().text_color(),
            );
            return false;
        };
        let foot = t.foot_level();
        let camera = self.camera.get_or_insert_with(|| {
            let mut b: Option<Bounds> = None;
            for p in g
                .joints
                .iter()
                .map(|j| j.1)
                .chain(g.points.iter().map(|p| p.1))
                .chain(g.wires.iter().map(|w| w.1))
                .chain(g.sticks.iter().flatten().copied())
                .chain([[0.0, 0.0, foot]])
            {
                let b = b.get_or_insert(Bounds { min: p, max: p });
                b.min = [0, 1, 2].map(|k| b.min[k].min(p[k]));
                b.max = [0, 1, 2].map(|k| b.max[k].max(p[k]));
            }
            let b = b.expect("the feet at least");
            let mut c = Camera::fit(&b);
            // The whole pylon in a view wider than high.
            let aspect = f64::from(rect.width() / rect.height().max(1.0));
            c.distance *= 1.3 * (1.0 / aspect.min(1.0)).max(1.0);
            c.pitch = 15f64.to_radians();
            c
        });
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        let local = |p: egui::Pos2| [f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y)];
        let cam = *camera;
        let projector = cam.projector(size);
        let project = |p: [f64; 3]| projector(p).map(|(q, _)| q);
        let mut changed = false;
        // Only the basics are picked: points and wire points (the body is
        // edited in the structure application).
        let basics = Geometry {
            joints: Vec::new(),
            members: Vec::new(),
            ..g.clone()
        };
        // The Link tool (its button, or the hotbar's held): a click on a
        // point chooses it, then a click on a ringed joint links it there;
        // a right-click or Escape cancels.
        if self.link_held != self.held_before {
            // The hotbar took the Link tool, or let go of it.
            self.link = self.link_held.then_some(None);
            self.held_before = self.link_held;
        }
        let linkable: Vec<(String, [f64; 3], bool)> = t
            .linkable_joints()
            .into_iter()
            .map(|j| {
                let attach = j.kind == Some(ohl_structures::JointKind::Attach);
                (j.id, j.position, attach)
            })
            .collect();
        // The joint under the pointer (any but a support joint; only an
        // attach joint takes the link).
        let joint_at = |at: [f64; 2]| -> Option<(String, [f64; 3], bool)> {
            linkable
                .iter()
                .filter_map(|(id, p, attach)| {
                    let q = project(*p)?;
                    let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                    (d <= 12.0).then_some((d, id.clone(), *p, *attach))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id, p, attach)| (id, p, attach))
        };
        let chosen = self.link.clone().flatten();
        let hover = response
            .hover_pos()
            .filter(|_| chosen.is_some())
            .and_then(|p| joint_at(local(p)));
        self.link_hover = hover.as_ref().map(|h| h.0.clone());
        if self.link.is_some() {
            let escape = response.hovered()
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if response.secondary_clicked() || escape {
                if chosen.is_some() {
                    self.link = Some(None);
                    self.message = Some(("Link: cancelled".into(), false));
                } else if !self.link_held {
                    self.link = None;
                    self.message = Some(("Link tool let go".into(), false));
                }
            } else if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let at = local(pos);
                match (pick(&basics, &project, at, 12.0), &chosen) {
                    (Some(Handle::Point(l)), _) => {
                        self.selected = vec![Handle::Point(l.clone())];
                        self.message = Some((
                            format!(
                                "Link {l}: click the ringed joint to link it to (right-click \
                                 or Escape: cancel)"
                            ),
                            false,
                        ));
                        self.link = Some(Some(l));
                    }
                    (_, Some(_)) if joint_at(at).is_some_and(|j| !j.2) => {
                        let j = joint_at(at).map(|j| j.0).unwrap_or_default();
                        self.message =
                            Some((format!("joint {j}: {}", ohl_structures::NOT_ATTACH), true));
                    }
                    (_, Some(l)) => match joint_at(at) {
                        Some((j, _, _)) => {
                            // On the joint: linked; not on it: asked.
                            changed |= self.request_link(doc, t, l, &j);
                            self.link = Some(None);
                        }
                        None => {
                            self.message = Some((
                                "Link: click a ringed joint (a support joint takes no strings)"
                                    .into(),
                                true,
                            ));
                        }
                    },
                    (_, None) => {
                        self.message = Some((
                            "Link: click an attachment point first (where a string hangs)".into(),
                            true,
                        ));
                    }
                }
                self.dirty = true;
            }
        }
        // Picking: a click picks, Shift + click adds.
        if self.link.is_none()
            && response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let shift = ui.input(|i| i.modifiers.shift);
            match pick(&basics, &project, local(pos), 12.0) {
                Some(h) if shift => {
                    if let Some(k) = self.selected.iter().position(|x| *x == h) {
                        self.selected.remove(k);
                    } else {
                        self.selected.push(h);
                    }
                }
                Some(h) => {
                    self.show_row(&h, t);
                    self.selected = vec![h];
                }
                None if !shift => {
                    // A string under the pointer: its row, its wire point
                    // picked.
                    let here = local(pos);
                    let near = g
                        .strings
                        .iter()
                        .filter_map(|(l, a, b)| {
                            let (qa, qb) = (project(*a)?, project(*b)?);
                            Some((segment_distance(here, qa, qb), l))
                        })
                        .filter(|(d, _)| *d <= 8.0)
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, l)| l.clone());
                    match near.and_then(|l| t.strings.iter().find(|x| x.label == l)) {
                        Some(x) => {
                            self.sheet = Sheet::Strings;
                            self.focus = Some((Sheet::Strings, x.label.clone()));
                            self.selected = vec![Handle::Wire(x.wire.clone())];
                        }
                        None => self.selected.clear(),
                    }
                }
                None => {}
            }
            self.dirty = true;
        }
        // A drag from a point or wire point moves it: a point on a joint
        // or member changes its offset from it (released on another joint:
        // relinked there); elsewhere it turns the view.
        let grabbed =
            if self.link.is_none() && response.drag_started_by(egui::PointerButton::Primary) {
                response
                    .interact_pointer_pos()
                    .and_then(|pos| pick(&basics, &project, local(pos), 12.0))
            } else {
                None
            };
        if let Some(h) = grabbed
            && let Some(at) = position(g, &h)
        {
            let eye = cam.eye();
            let n = [0, 1, 2].map(|k| eye[k] - cam.target[k]);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            self.selected = vec![h.clone()];
            self.drag = Some(Move {
                handle: h,
                on: at,
                normal: n.map(|v| v / len),
                start: crate::string_drag::Net::of_type(t, g),
            });
        }
        if let Some(m) = self.drag.clone() {
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(pos) = response.interact_pointer_pos()
                && let Some((a, d)) = cam.ray(local(pos), size)
            {
                let dn: f64 = (0..3).map(|k| d[k] * m.normal[k]).sum();
                if dn.abs() > 1e-9 {
                    let s: f64 = (0..3).map(|k| (m.on[k] - a[k]) * m.normal[k]).sum::<f64>() / dn;
                    let mut at = [0, 1, 2].map(|k| a[k] + s * d[k]);
                    // The strings' rule: lengths kept (a wire point held
                    // by strings turns about their tops, not snapped).
                    let turning = matches!(&m.handle, Handle::Wire(w)
                        if m.start.strings.iter().any(|x| &x.wire == w));
                    if self.grid > 0.0 && !turning {
                        at = at.map(|v| (v / self.grid).round() * self.grid);
                    }
                    // Onto an attach joint near the pointer (a point:
                    // linked there); another joint: snapped to.
                    let here = local(pos);
                    let mut onto: Option<String> = None;
                    if !turning
                        && let Some((id, p, _)) = linkable.iter().find(|j| {
                            Handle::Joint(j.0.clone()) != m.handle
                                && j.2
                                && project(j.1)
                                    .is_some_and(|q| (q[0] - here[0]).hypot(q[1] - here[1]) < 8.0)
                        })
                    {
                        at = *p;
                        onto = Some(id.clone());
                    } else if !turning
                        && let Some((_, p, _)) = g.joints.iter().find(|j| {
                            Handle::Joint(j.0.clone()) != m.handle
                                && project(j.1)
                                    .is_some_and(|q| (q[0] - here[0]).hypot(q[1] - here[1]) < 8.0)
                        })
                    {
                        at = *p;
                    }
                    match drag_strings(
                        doc,
                        t,
                        g,
                        &m.start,
                        &m.handle,
                        at,
                        onto.as_deref(),
                        self.library_strings.is_some(),
                    ) {
                        Ok(Some(words)) => {
                            changed = true;
                            self.message = Some((words, false));
                        }
                        Ok(None) => {}
                        // Cannot move there (lengths kept): said, the drag
                        // goes on.
                        Err((e, false)) => self.message = Some((e, true)),
                        Err((e, true)) => {
                            self.message = Some((e, true));
                            self.drag = None;
                        }
                    }
                }
            }
            if !response.dragged() {
                self.drag = None;
            }
        } else if response.dragged() {
            let d = response.drag_delta();
            let camera = self.camera.as_mut().expect("set above");
            if response.dragged_by(egui::PointerButton::Primary) {
                camera.orbit(f64::from(d.x) * 0.008, f64::from(d.y) * 0.008);
            } else {
                camera.pan(f64::from(d.x), f64::from(d.y), size[1]);
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                let camera = self.camera.as_mut().expect("set above");
                camera.zoom((-f64::from(scroll) * 0.002).exp());
            }
        }
        // Draw.
        let device = &rs.device;
        if self.dirty || changed || self.gpu.is_none() {
            self.gpu = Some(GpuScene::new(device, &self.scene(g, foot)));
            self.dirty = false;
        }
        let camera = *self.camera.as_ref().expect("set above");
        self.last = Some((rect, camera));
        let renderer = self.renderer.get_or_insert_with(|| Renderer::new(device));
        let ppp = ui.ctx().pixels_per_point();
        let px = [
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        ];
        let layers: Vec<&GpuScene> = self.gpu.iter().collect();
        let texture = renderer.render(device, &rs.queue, &layers, &camera, px);
        let view = texture.create_view(&eframe::wgpu::TextureViewDescriptor {
            format: Some(eframe::wgpu::TextureFormat::Rgba8Unorm),
            ..Default::default()
        });
        let mut egui_renderer = rs.renderer.write();
        let id = match self.texture {
            Some(id) => {
                egui_renderer.update_egui_texture_from_wgpu_texture(
                    device,
                    &view,
                    eframe::wgpu::FilterMode::Linear,
                    id,
                );
                id
            }
            None => {
                let id = egui_renderer.register_native_texture(
                    device,
                    &view,
                    eframe::wgpu::FilterMode::Linear,
                );
                self.texture = Some(id);
                id
            }
        };
        drop(egui_renderer);
        let painter = ui.painter_at(rect);
        painter.image(
            id,
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        // Labels: points and wire points (with their set), what is picked.
        let projector = camera.projector(size);
        // Labels outside the dots, away from the middle of the view.
        let screen = |p: [f64; 3]| {
            projector(p).map(|(q, _)| {
                let at = rect.min + egui::vec2(q[0] as f32, q[1] as f32);
                if at.x < rect.center().x {
                    (at + egui::vec2(-7.0, -7.0), egui::Align2::RIGHT_BOTTOM)
                } else {
                    (at + egui::vec2(7.0, -7.0), egui::Align2::LEFT_BOTTOM)
                }
            })
        };
        let font = egui::FontId::proportional(12.0);
        let rgb = |c: [u8; 4]| egui::Color32::from_rgb(c[0], c[1], c[2]);
        for (p, text, color) in
            crate::editors::compass_texts(compass_radius(g), self.ahead, None, foot)
        {
            if let Some((q, _)) = projector(p) {
                painter.text(
                    rect.min + egui::vec2(q[0] as f32, q[1] as f32),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(11.0),
                    color,
                );
            }
        }
        for (l, p) in &g.points {
            if let Some((q, align)) = screen(*p) {
                painter.text(q, align, l, font.clone(), rgb(POINT));
            }
        }
        for (l, p, set) in &g.wires {
            if let Some((q, align)) = screen(*p) {
                let text = set.map_or(l.clone(), |s| format!("{l} (set {s})"));
                painter.text(q, align, text, font.clone(), rgb(WIRE));
            }
        }
        for h in &self.selected {
            if let (Handle::Joint(id) | Handle::Member(id), Some(p)) = (h, position(g, h))
                && let Some((q, align)) = screen(p)
            {
                painter.text(q, align, id, font.clone(), rgb(PICKED));
            }
        }
        let at = |p: [f64; 3]| {
            projector(p).map(|(q, _)| rect.min + egui::vec2(q[0] as f32, q[1] as f32))
        };
        // Attach joints ringed.
        for (id, p, _) in &g.joints {
            if g.attach.contains(id)
                && let Some(q) = at(*p)
            {
                painter.circle_stroke(q, 7.0, egui::Stroke::new(2.0, rgb(ATTACH)));
            }
        }
        // The rigid link picked: its joint, offset and length.
        for h in &self.selected {
            let Handle::Point(l) = h else { continue };
            if let Some(link) = g.links.iter().find(|x| &x.label == l)
                && let Some(q) = at(link.to)
            {
                let o = link.offset();
                note(
                    &painter,
                    q + egui::vec2(12.0, 12.0),
                    format!(
                        "rigid link {l} — joint {}, offset ({:.3}, {:.3}, {:.3}) m, {:.3} m",
                        link.joint,
                        o[0],
                        o[1],
                        o[2],
                        link.length()
                    ),
                );
            }
        }
        // The Link tool with a point chosen: the attach joints ringed, the
        // one under the pointer joined to it with the offset and its
        // moment arm; another joint under the pointer says why not.
        if let Some(l) = &chosen {
            let green = egui::Color32::from_rgb(120, 240, 140);
            for (_, p, _) in linkable.iter().filter(|j| j.2) {
                if let Some(q) = at(*p) {
                    painter.circle_stroke(q, 10.0, egui::Stroke::new(2.0, green));
                }
            }
            if let Some((id, j, false)) = &hover
                && let Some(a) = at(*j)
            {
                note(
                    &painter,
                    a + egui::vec2(14.0, -24.0),
                    format!("joint {id}: {}", ohl_structures::NOT_ATTACH),
                );
            }
            if let Some((id, j, true)) = &hover
                && let Some(from) = g.points.iter().find(|p| &p.0 == l).map(|p| p.1)
                && let (Some(a), Some(b)) = (at(*j), at(from))
            {
                painter.circle_stroke(a, 13.0, egui::Stroke::new(3.0, egui::Color32::WHITE));
                painter.line_segment([a, b], egui::Stroke::new(2.0, egui::Color32::WHITE));
                let o = [0, 1, 2].map(|k| from[k] - j[k]);
                note(
                    &painter,
                    a + egui::vec2(14.0, -24.0),
                    format!(
                        "link {l} to joint {id}: {}",
                        crate::link_tool::offset_words(o)
                    ),
                );
            }
        }
        painter.text(
            rect.left_bottom() + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "x right of the line (red), y ahead (green), z up (blue) — drag: turn, right-drag: pan, \
             wheel: zoom; drag a point or wire point to move it (the strings keep their lengths); \
             Shift + click: pick another",
            egui::FontId::proportional(11.0),
            egui::Color32::GRAY,
        );
        changed
    }

    fn tables(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut DocumentMut,
        t: &StructureType,
        g: &Geometry,
        insulators: &InsulatorLibrary,
    ) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for (s, name, tip) in [
                (
                    Sheet::Points,
                    "Attachment points",
                    "Where strings hang on the structure: part of the structure, moved only here",
                ),
                (
                    Sheet::Strings,
                    "Strings",
                    "The strings: each from an attachment point (or another string's wire point) to its wire point, by its length and direction",
                ),
                (
                    Sheet::Wires,
                    "Wire points",
                    "Where a string ends: placed by its string(s); another string may hang from it, or a set be on it",
                ),
                (
                    Sheet::Sets,
                    "Sets",
                    "Where a wire is strung: a set number on a wire point; suspension or strain from its string",
                ),
            ] {
                if s == Sheet::Wires && self.library_strings.is_some() {
                    continue;
                }
                ui.selectable_value(&mut self.sheet, s, name).on_hover_text(tip);
            }
        });
        if self.sheet == Sheet::Wires && self.library_strings.is_some() {
            self.sheet = Sheet::Strings;
        }
        let coord = |ui: &mut egui::Ui, v: &mut f64| {
            crate::style::field(
                ui,
                egui::DragValue::new(v)
                    .speed(0.01)
                    .max_decimals(3)
                    .suffix(" m"),
            )
            .changed()
        };
        egui::ScrollArea::both()
            .id_salt("type-workspace-sheet")
            .auto_shrink(false)
            .show(ui, |ui| match self.sheet {
                Sheet::Points => {
                    changed |= self.points_sheet(ui, doc, t, g);
                }
                Sheet::Wires => {
                    egui::Grid::new("type-wires").striped(true).show(ui, |ui| {
                        for (h, tip) in [
                            ("wire point", "Its label"),
                            ("x", "Placed by its string(s); typed only for one no string reaches (fixed)"),
                            ("y", ""),
                            ("z", ""),
                            ("held by", "The strings ending here (one, or two to one wire point)"),
                            ("below it", "Strings hanging from it"),
                            ("set", "A set on it: a wire is strung here (Sets)"),
                            ("counterweight", "A weight hanging at it"),
                        ] {
                            ui.strong(h).on_hover_text(tip);
                        }
                        ui.end_row();
                        for w in &t.wires {
                            let h = Handle::Wire(w.label.clone());
                            let r = ui.selectable_label(self.selected.contains(&h), &w.label);
                            if r.clicked() {
                                self.selected = vec![h.clone()];
                                self.dirty = true;
                            }
                            if self.focus.as_ref() == Some(&(Sheet::Wires, w.label.clone())) {
                                r.scroll_to_me(Some(egui::Align::Center));
                                self.focus = None;
                            }
                            let held: Vec<&str> = t
                                .strings
                                .iter()
                                .filter(|x| x.wire == w.label)
                                .map(|x| x.label.as_str())
                                .collect();
                            let mut at = g
                                .wires
                                .iter()
                                .find(|x| x.0 == w.label)
                                .map_or([0.0; 3], |x| x.1);
                            if held.is_empty() {
                                let mut moved = false;
                                for v in &mut at {
                                    moved |= coord(ui, v);
                                }
                                if moved && edit::move_to(doc, t, &h, at).is_ok() {
                                    changed = true;
                                }
                            } else {
                                for v in at {
                                    ui.label(format!("{v:.3} m"))
                                        .on_hover_text("Placed by its string(s): change their length or direction");
                                }
                            }
                            ui.label(if held.is_empty() {
                                "— (fixed)".to_owned()
                            } else {
                                held.join(", ")
                            });
                            let below: Vec<&str> = t
                                .strings
                                .iter()
                                .filter(|x| x.top == w.label)
                                .map(|x| x.label.as_str())
                                .collect();
                            ui.label(below.join(", "));
                            ui.label(w.set.map_or("—".to_owned(), |s| s.to_string()));
                            let mut cw = w.weight.map_or(0.0, |f| f.si());
                            if ui
                                .add(egui::DragValue::new(&mut cw).range(0.0..=1e6).speed(10.0).max_decimals(0).suffix(" N"))
                                .changed()
                            {
                                edit::set_counterweight(doc, &w.label, cw);
                                changed = true;
                            }
                            ui.end_row();
                        }
                    });
                }
                Sheet::Sets => {
                    changed |= self.sets_sheet(ui, doc, t);
                }
                Sheet::Strings => match self.library_strings {
                    Some(orientation) => {
                        changed |= self.library_strings_sheet(ui, doc, t, g, insulators, orientation);
                    }
                    None => changed |= self.strings_sheet(ui, doc, t, g, insulators),
                },
            });
        changed
    }
}

impl Workspace {
    /// The row of `h` (picked in the view) shown: its table, scrolled to,
    /// its first value focused — a wire point by the row of the string
    /// ending there (decided 2026-11-21: a wire point follows from its
    /// string, so the string is what is edited), the first one where two
    /// strings meet; the Wire points table only for a wire point no
    /// string ends at.
    fn show_row(&mut self, h: &Handle, t: &StructureType) {
        match h {
            Handle::Point(l) => {
                self.sheet = Sheet::Points;
                self.focus = Some((Sheet::Points, l.clone()));
            }
            Handle::Wire(w) if t.strings.iter().any(|x| &x.wire == w) => {
                if let Some(x) = t.strings.iter().find(|x| &x.wire == w) {
                    self.sheet = Sheet::Strings;
                    self.focus = Some((Sheet::Strings, x.label.clone()));
                }
            }
            Handle::Wire(w) => {
                self.sheet = Sheet::Wires;
                self.focus = Some((Sheet::Wires, w.clone()));
            }
            _ => {}
        }
    }
}

/// The distance from `p` to the segment from `a` to `b` (screen pixels).
fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let s = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - s * dx).hypot(p[1] - a[1] - s * dy)
}

/// Text on a dark box, kept inside the painter's area.
fn note(painter: &egui::Painter, at: egui::Pos2, text: String) {
    let galley =
        painter.layout_no_wrap(text, egui::FontId::proportional(13.0), egui::Color32::WHITE);
    let clip = painter.clip_rect().shrink(4.0);
    let size = galley.size();
    let at = egui::pos2(
        at.x.min(clip.right() - size.x).max(clip.left()),
        at.y.min(clip.bottom() - size.y).max(clip.top()),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(at, galley.size()).expand(3.0),
        3.0,
        egui::Color32::from_black_alpha(190),
    );
    painter.galley(at, galley, egui::Color32::WHITE);
}

/// What the structure screen's link question does, for its (?) help.
const LINK_HELP: &str = "Onto the joint: the point moves there, the strings hanging from it \
    with it (no offset). Keep its position: the point stays where it is, its distance from the \
    joint kept as its offset — a rigid link whose moment the structure analysis applies at the \
    joint. Within 1 mm the point goes onto the joint without this question. Either way one \
    change of the type's file as edited (every structure of the type follows when it is saved).";

impl Workspace {
    /// Attachment point `label` to be linked to joint `joint` of `t` (the
    /// Link tool, or its joint chosen in the Attachment points table):
    /// refused when the joint takes no link; on the joint (within
    /// [`ohl_structures::ON_JOINT`]) linked at once; farther, asked first
    /// ([`LinkAsk`]) — onto the joint or its position kept, as
    /// OHL-Structure and the Link and Move attachment point tools ask
    /// (decided 2026-11-16). Whether the file changed.
    pub fn request_link(
        &mut self,
        doc: &mut DocumentMut,
        t: &StructureType,
        label: &str,
        joint: &str,
    ) -> bool {
        if let Some(why) = edit::links::not_attach(t, joint) {
            self.message = Some((why, true));
            return false;
        }
        match edit::links::needs_asking(t, label, joint) {
            Some(offset) => {
                self.message = Some((
                    format!(
                        "point {label} is not on joint {joint} ({:.3} m from it): move it onto \
                         the joint, or keep its position at an offset?",
                        offset.iter().map(|v| v * v).sum::<f64>().sqrt()
                    ),
                    false,
                ));
                self.link_ask = Some(LinkAsk {
                    label: label.to_owned(),
                    joint: joint.to_owned(),
                    offset,
                    how: edit::links::LinkHow::Onto,
                });
                false
            }
            None => self.link_now(doc, t, label, joint, edit::links::LinkHow::Onto),
        }
    }

    /// The question's answer `how` taken (its window's Link button): the
    /// point linked as chosen, one change of the file. Whether it changed.
    pub fn answer_link(&mut self, doc: &mut DocumentMut, how: edit::links::LinkHow) -> bool {
        let Some(a) = self.link_ask.take() else {
            return false;
        };
        self.refresh(doc);
        let Some(t) = self.shown.clone() else {
            return false;
        };
        self.link_now(doc, &t, &a.label, &a.joint, how)
    }

    /// Links point `label` to joint `joint` as `how` says (the shared edit,
    /// `ohl_structure_edit::links::relink_point`), said.
    fn link_now(
        &mut self,
        doc: &mut DocumentMut,
        t: &StructureType,
        label: &str,
        joint: &str,
        how: edit::links::LinkHow,
    ) -> bool {
        let kept = edit::links::needs_asking(t, label, joint)
            .filter(|_| how == edit::links::LinkHow::KeepPosition)
            .unwrap_or([0.0; 3]);
        match edit::links::relink_point(doc, t, label, joint, how) {
            Ok(()) => {
                self.message = Some((
                    format!(
                        "linked attachment point {label} to joint {joint}: {}{}",
                        crate::link_tool::offset_words(kept),
                        match how {
                            edit::links::LinkHow::Onto => " (on the joint, its strings with it)",
                            edit::links::LinkHow::KeepPosition => " (its position kept)",
                        }
                    ),
                    false,
                ));
                self.dirty = true;
                true
            }
            Err(e) => {
                self.message = Some((e, true));
                false
            }
        }
    }

    /// The window asking how a point goes to its joint ([`LinkAsk`]): the
    /// shared question ([`ohl_ui::link_question`]), Link (Enter) or Cancel
    /// (Escape, or the window closed: nothing changes). Whether the file
    /// changed.
    fn link_ask_window(&mut self, ctx: &egui::Context, doc: &mut DocumentMut) -> bool {
        let Some(mut ask) = self.link_ask.clone() else {
            return false;
        };
        let o = ask.offset;
        let mut pressed = None;
        let mut open = true;
        egui::Window::new(format!("Link point {} to joint {}", ask.label, ask.joint))
            .id(egui::Id::new("type-workspace-link-ask"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .default_pos(ctx.content_rect().center() - egui::vec2(200.0, 80.0))
            .show(ctx, |ui| {
                crate::tool_ui::intro_of(
                    ui,
                    &ohl_ui::link_question::asked(&ask.label, &ask.joint, o),
                    LINK_HELP,
                    crate::tools::Tool::Link,
                );
                ohl_ui::link_question::choices(
                    ui,
                    &mut ask.how,
                    edit::links::LinkHow::Onto,
                    edit::links::LinkHow::KeepPosition,
                    &ask.joint,
                    o,
                    &crate::link_tool::offset_words(o),
                );
                pressed = ohl_ui::tool_window::buttons(
                    ui,
                    "Link",
                    true,
                    None,
                    ohl_ui::tool_window::Keys::Both,
                );
            });
        if pressed.is_none() && !ctx.text_edit_focused() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                pressed = Some(ohl_ui::tool_window::Pressed::Action);
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                pressed = Some(ohl_ui::tool_window::Pressed::Cancel);
            }
        }
        match pressed {
            Some(ohl_ui::tool_window::Pressed::Action) => {
                let how = ask.how;
                self.link_ask = Some(ask);
                self.answer_link(doc, how)
            }
            Some(ohl_ui::tool_window::Pressed::Cancel) => self.cancel_link_ask(),
            None if !open => self.cancel_link_ask(),
            None => {
                self.link_ask = Some(ask);
                false
            }
        }
    }

    /// The question cancelled: nothing changes.
    fn cancel_link_ask(&mut self) -> bool {
        if let Some(a) = self.link_ask.take() {
            self.message = Some((
                format!("Link {}: cancelled, nothing changed", a.label),
                false,
            ));
        }
        false
    }
}

/// A point or wire point dragged to `at` (local axes) in type `t`: an
/// attachment point on a joint keeps its link, its offset the distance
/// from the joint (`edit::move_to`); released `onto` an attach joint it
/// is linked there (no offset); a point that is its own joint, or a wire
/// point, moves.
fn drag_point(
    doc: &mut DocumentMut,
    t: &StructureType,
    h: &Handle,
    at: [f64; 3],
    onto: Option<&str>,
) -> Result<(), String> {
    match (h, onto) {
        (Handle::Point(l), Some(j)) => edit::links::link_point(doc, t, l, j, [0.0; 3]),
        _ => edit::move_to(doc, t, h, at),
    }
}

/// A point or wire point of type `t` (drawn as `g`) dragged to `at`
/// (local axes; released `onto` an attach joint) by the strings' rule
/// ([`crate::string_drag`]), from `start` (the
/// points, wire points and strings when the drag started): the dragged
/// one put by [`drag_point`], the wire points that move with it written
/// where they go — those the file places by their strings follow them
/// by themselves. With what it did in words; `None`: nothing to change.
/// An error, with whether the drag ends (else it cannot move there, the
/// drag going on).
#[allow(clippy::too_many_arguments)]
fn drag_strings(
    doc: &mut DocumentMut,
    t: &StructureType,
    g: &Geometry,
    start: &crate::string_drag::Net,
    h: &Handle,
    at: [f64; 3],
    onto: Option<&str>,
    exact: bool,
) -> Result<Option<String>, (String, bool)> {
    use crate::string_drag as sd;
    // Lengths kept, a wire point turns (its place is not on the file's
    // millimetre); anything else is put on the millimetre, so what moves
    // along moves by exactly as much.
    let mm = |p: [f64; 3]| p.map(|v| (v * 1000.0).round() / 1000.0);
    let to = match h {
        Handle::Wire(_) => at,
        _ if onto.is_some() => at,
        _ => mm(at),
    };
    let moved = sd::drag(start, h, to).map_err(|e| (e, false))?;
    let mut writes: Vec<(Handle, [f64; 3])> = vec![(h.clone(), moved.at)];
    for (w, p) in &moved.wires {
        let wire = Handle::Wire(w.clone());
        if &wire != h && t.wires.iter().any(|x| &x.label == w && x.point.is_some()) {
            writes.push((wire, *p));
        }
    }
    let same = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 5e-4);
    if writes
        .iter()
        .all(|(x, p)| position(g, x).is_some_and(|q| same(q, *p)))
    {
        return Ok(None);
    }
    // The Edit window writes wire points exactly (a turned one is on no
    // millimetre).
    let put = |doc: &mut DocumentMut, x: &Handle, p: [f64; 3]| match x {
        Handle::Wire(w) if exact => crate::placed_strings::put_wire(doc, w, p),
        _ => edit::move_to(doc, t, x, p),
    };
    match h {
        Handle::Wire(_) if exact => put(doc, h, moved.at),
        _ => drag_point(doc, t, h, moved.at, onto),
    }
    .map_err(|e| (e, true))?;
    for (x, p) in &writes[1..] {
        put(doc, x, *p).map_err(|e| (e, true))?;
    }
    let a = moved.at;
    let mut words = format!(
        "{} at {:.3}, {:.3}, {:.3} m",
        h.describe(),
        a[0],
        a[1],
        a[2]
    );
    if let Handle::Wire(w) = h {
        let strings = sd::strings_words(start, w, a, |p| p);
        if !strings.is_empty() {
            words.push_str(&format!(" — lengths kept: {strings}"));
        }
    }
    words.push_str(&moved.describe());
    Ok(Some(words))
}

impl Workspace {
    /// The Attachment points sheet: each point's label, where it is
    /// (typed: a point on a joint stays on it, its offset follows), its
    /// joint (chosen among the attach joints), its offset from it (typed
    /// for one on a joint), the offset's length, whether it is linked to a
    /// joint of the body, the strings hanging from it; a row's menu links
    /// (the Link tool) or unlinks it. Each change one edit.
    fn points_sheet(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut DocumentMut,
        t: &StructureType,
        g: &Geometry,
    ) -> bool {
        let focus = self.focus.take_if(|f| f.0 == Sheet::Points);
        let mut changed = false;
        let joints = t.joints();
        // Only attach joints take a link (a joint's kind is set in
        // OHL-Structure).
        let linkable: Vec<String> = t.attach_joints().into_iter().map(|j| j.id).collect();
        let coord = |ui: &mut egui::Ui, v: &mut f64| {
            crate::style::field(
                ui,
                egui::DragValue::new(v)
                    .speed(0.01)
                    .max_decimals(3)
                    .suffix(" m"),
            )
        };
        let mut unlink: Option<String> = None;
        egui::Grid::new("type-points").striped(true).show(ui, |ui| {
            for (h, tip) in [
                ("attachment point", "Where strings hang; right-click: link, unlink"),
                ("x", "Where it is: typed, a point on a joint stays on it and its offset follows"),
                ("y", ""),
                ("z", ""),
                ("joint", "The joint it is linked to (the Link tool, or chosen here)"),
                ("offset x", "From its joint to it: a rigid link, whose moment the structure analysis applies at the joint"),
                ("offset y", ""),
                ("offset z", ""),
                ("length", "The offset's length"),
                ("linked", "linked: on a joint of the body; own joint: a joint of its own, on no member (its load reaches no member)"),
                ("strings", "Strings hanging from it"),
            ] {
                ui.strong(h).on_hover_text(tip);
            }
            ui.end_row();
            for p in &t.points {
                let hanging = t.strings.iter().filter(|x| x.top == p.label).count();
                let h = Handle::Point(p.label.clone());
                let r = ui.selectable_label(self.selected.contains(&h), &p.label);
                if r.clicked() {
                    self.selected = vec![h.clone()];
                    self.dirty = true;
                }
                let focused = focus.as_ref().is_some_and(|f| f.1 == p.label);
                if focused {
                    r.scroll_to_me(Some(egui::Align::Center));
                }
                r.context_menu(|ui| {
                    if ui.button("Link to a joint… (Link tool)").clicked() {
                        self.link = Some(Some(p.label.clone()));
                        self.selected = vec![h.clone()];
                        ui.close();
                    }
                    if ui.button("Unlink").clicked() {
                        unlink = Some(p.label.clone());
                        ui.close();
                    }
                });
                let mut at = p.position().map(|v| v.si());
                let free = p.node.is_none();
                let mut moved = false;
                for (k, v) in at.iter_mut().enumerate() {
                    let was = *v;
                    let r = coord(ui, v);
                    if k == 0 && focused {
                        r.request_focus();
                    }
                    // A value typed (not the one shown, to the millimetre,
                    // read back as the field is left: the point would move
                    // by its rounding).
                    moved |= r.changed() && (*v - was).abs() >= 5e-4;
                }
                // As a drag (decided 2026-11-18): what hangs from it moves
                // along; on a joint, the link stays, the offset follows.
                if moved {
                    let start = crate::string_drag::Net::of_type(t, g);
                    let exact = self.library_strings.is_some();
                    match drag_strings(doc, t, g, &start, &h, at, None, exact) {
                        Ok(Some(words)) => {
                            changed = true;
                            self.message = Some((words, false));
                        }
                        Ok(None) => {}
                        Err((e, _)) => self.message = Some((e, true)),
                    }
                }
                // Its joint, chosen among those it may be linked to: linked
                // there where it is.
                let mut joint = p.joint.clone();
                egui::ComboBox::from_id_salt(("point-joint", &p.label))
                    .selected_text(&joint)
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(240.0)
                            .show(ui, |ui| {
                                for j in &linkable {
                                    ui.selectable_value(&mut joint, j.clone(), j);
                                }
                            });
                    });
                // Another joint: the point moves there (asked when it is
                // not on it: onto the joint, or its position kept).
                if joint != p.joint {
                    changed |= self.request_link(doc, t, &p.label, &joint);
                }
                let mut o = t.point_offset(p);
                let mut shifted = false;
                for v in &mut o {
                    if free {
                        ui.label("—").on_hover_text("Its own joint: no offset");
                    } else {
                        shifted |= coord(ui, v).changed();
                    }
                }
                if shifted {
                    match edit::links::link_point(doc, t, &p.label, &p.joint, o) {
                        Ok(()) => changed = true,
                        Err(e) => self.message = Some((e, true)),
                    }
                }
                ui.label(format!("{:.3} m", (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt()));
                let own = joints
                    .iter()
                    .any(|j| j.id == p.joint && j.source == ohl_structures::JointSource::Point);
                if own && !t.members.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, "own joint")
                        .on_hover_text("On no member: its load reaches no member (link it to a joint of the body)");
                } else if own {
                    ui.label("own joint")
                        .on_hover_text("A stick figure's point: its own joint");
                } else {
                    ui.label("linked");
                }
                ui.label(hanging.to_string());
                ui.end_row();
            }
        });
        if let Some(l) = unlink {
            match edit::links::unlink_point(doc, t, &l) {
                Ok(()) => {
                    changed = true;
                    self.message = Some((
                        format!(
                            "unlinked attachment point {l}: it keeps its place, linked to no joint"
                        ),
                        false,
                    ));
                }
                Err(e) => self.message = Some((e, true)),
            }
        }
        changed
    }

    /// The Insulators sheet: each insulator's top (an attachment point or
    /// another insulator's wire point), wire point, kind (suspension or
    /// strain), assembly from the library (or a length), its direction (an
    /// angle from straight down and one in plan; a V's legs follow where
    /// they meet), weight, wind area, compression, description — all
    /// editable — and New, From library, Save to library, Delete.
    fn strings_sheet(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut DocumentMut,
        t: &StructureType,
        g: &Geometry,
        insulators: &InsulatorLibrary,
    ) -> bool {
        let mut changed = false;
        let ahead = self.ahead;
        let at = |label: &str| g.at(label);
        let tops: Vec<&str> = t
            .points
            .iter()
            .map(|p| p.label.as_str())
            .chain(t.wires.iter().map(|w| w.label.as_str()))
            .collect();
        let assemblies: Vec<&ohl_structures::InsulatorAssembly> = insulators.iter().collect();
        // New, from the library: from the point picked (else the first).
        let picked = self
            .selected
            .iter()
            .find_map(|h| match h {
                Handle::Point(l) | Handle::Wire(l) => Some(l.clone()),
                _ => None,
            })
            .or_else(|| t.points.first().map(|p| p.label.clone()));
        ui.horizontal_wrapped(|ui| {
            let from = picked.clone().unwrap_or_default();
            let can = picked.is_some();
            if ui
                .add_enabled(can, egui::Button::new("+ New string"))
                .on_hover_text(format!(
                    "From {from} (the point picked), {:.2} m, hanging, to a new wire point",
                    self.string_length
                ))
                .on_disabled_hover_text("Add an attachment point first")
                .clicked()
            {
                match edit::new_string(doc, t, &from, None, self.string_length, None) {
                    Ok((l, w)) => {
                        self.message = Some((format!("string {l} from {from} to {w}"), false));
                        self.selected = vec![Handle::Wire(w)];
                        changed = true;
                    }
                    Err(e) => self.message = Some((e, true)),
                }
            }
            let mut chosen: Option<String> = None;
            let on = can && !assemblies.is_empty();
            ohl_ui::in_row::whole_enabled(ui, "from-library", on, |ui| {
                egui::ComboBox::from_id_salt("insulator-from-library")
                    .selected_text("From the library…")
                    .height(300.0)
                    .show_ui(ui, |ui| {
                        for a in &assemblies {
                            if ui
                                .selectable_label(false, format!("{} — {}", a.id, a.name))
                                .on_hover_text(format!(
                                    "{:?}: {:.3} m, {:.0} N",
                                    a.kind,
                                    a.length.si(),
                                    a.weight.si()
                                ))
                                .clicked()
                            {
                                chosen = Some(a.id.clone());
                            }
                        }
                    })
                    .response
                    .on_hover_text(format!(
                        "An assembly of the library from {from} (the point picked)"
                    ));
            });
            if let Some(id) = chosen
                && let Some(a) = assemblies.iter().find(|a| a.id == id)
            {
                match edit::new_string(doc, t, &from, Some(a), a.length.si(), None) {
                    Ok((l, w)) => {
                        self.message =
                            Some((format!("string {l} ({id}) from {from} to {w}"), false));
                        self.selected = vec![Handle::Wire(w)];
                        changed = true;
                    }
                    Err(e) => self.message = Some((e, true)),
                }
            }
            ui.label("length");
            crate::style::field(
                ui,
                egui::DragValue::new(&mut self.string_length)
                    .range(0.05..=50.0)
                    .speed(0.05)
                    .max_decimals(3)
                    .suffix(" m"),
            );
            ui.separator();
            if ui
                .button("Insulator assemblies library…")
                .on_hover_text("The insulator assemblies: import, export, edit, delete")
                .clicked()
            {
                self.request = Some(Request::OpenInsulators);
            }
        });
        let mut delete: Option<String> = None;
        let mut save: Option<String> = None;
        let mut changes: Vec<(String, StringChange)> = Vec::new();
        egui::Grid::new("type-strings").striped(true).show(ui, |ui| {
            for (h, tip) in [
                ("string", "Its label"),
                ("hangs from", "An attachment point of the structure, or another string's wire point"),
                ("wire point", "Where it ends: a new one, or another string's (two strings to one wire point)"),
                ("kind", "Suspension: the wire runs through its set. Strain: the wire ends at its set"),
                ("assembly", "One of the insulator assemblies (its length, weight, wind area), or none: a length"),
                ("length", "From its top to its wire point: it places the wire point"),
                ("angle", "From straight down: 0° hanging, 90° level, 180° up"),
                ("direction", "In plan, clockwise seen from above (ahead at the project's angle)"),
                ("weight", "Its weight (default: its assembly's)"),
                ("wind area", "The area the wind blows on (default: its assembly's)"),
                ("compression", "The push it may take (two strings to one wire point); none: tension only"),
                ("limits", "Checked by Checks › String checks: the tension it is rated for, the swing from straight down it may take (any direction), across and along the line. Unticked: not given — its assembly's, if it gives one (shown dimmed)"),
                ("description", "What it is, in words"),
                ("", ""),
            ] {
                ui.strong(h).on_hover_text(tip);
            }
            ui.end_row();
            for s in &t.strings {
                let a = s
                    .insulator
                    .as_ref()
                    .and_then(|i| assemblies.iter().find(|a| &a.id == i).copied());
                let mut put = |c: StringChange| changes.push((s.label.clone(), c));
                ui.label(&s.label);
                // Hangs from.
                let mut top = s.top.clone();
                egui::ComboBox::from_id_salt(("string-top", &s.label))
                    .selected_text(&top)
                    .show_ui(ui, |ui| {
                        for l in tops.iter().filter(|l| **l != s.wire) {
                            ui.selectable_value(&mut top, (*l).to_owned(), *l);
                        }
                    });
                if top != s.top {
                    put(StringChange::Top(top));
                }
                // Its wire point: another insulator's makes a V.
                let mut wire = s.wire.clone();
                egui::ComboBox::from_id_salt(("string-wire", &s.label))
                    .selected_text(&wire)
                    .show_ui(ui, |ui| {
                        for w in t.wires.iter().filter(|w| w.label != s.top) {
                            ui.selectable_value(&mut wire, w.label.clone(), &w.label);
                        }
                    });
                if wire != s.wire {
                    put(StringChange::Wire(wire));
                }
                // Kind: from its library entry when it has one (decided
                // 2026-11-21: a string from the library has none of its
                // parameters edited here — only in the library).
                let entry = a.map(|a| a.id.as_str());
                if let Some(id) = entry {
                    ui.label(if s.strain { "strain" } else { "suspension" })
                        .on_hover_text(format!("From library entry {id} (edited in the library only)"));
                } else {
                    let mut strain = s.strain;
                    egui::ComboBox::from_id_salt(("string-clamp", &s.label))
                        .selected_text(if strain { "strain" } else { "suspension" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut strain, false, "suspension");
                            ui.selectable_value(&mut strain, true, "strain");
                        });
                    if strain != s.strain {
                        put(StringChange::Strain(strain));
                    }
                }
                // Assembly.
                let mut pick = s.insulator.clone();
                egui::ComboBox::from_id_salt(("string-insulator", &s.label))
                    .selected_text(pick.as_deref().unwrap_or("— (a length)"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut pick, None, "— (a length)");
                        for a in &assemblies {
                            ui.selectable_value(&mut pick, Some(a.id.clone()), &a.id)
                                .on_hover_text(format!(
                                    "{}: {:.3} m, {:.0} N",
                                    a.name,
                                    a.length.si(),
                                    a.weight.si()
                                ));
                        }
                    });
                let ends = at(&s.top).zip(at(&s.wire));
                let len_now = ends.map_or(0.0, |(a, b)| polar(a, b).2);
                if pick != s.insulator {
                    put(StringChange::Assembly(pick));
                }
                // Length: it places the wire point.
                let mut l = a.map_or(s.length.map_or(len_now, |l| l.si()), |a| a.length.si());
                if a.is_some() {
                    ui.label(format!("{l:.3} m")).on_hover_text("Its assembly's");
                } else if ui
                    .add(egui::DragValue::new(&mut l).range(0.01..=50.0).speed(0.01).max_decimals(3).suffix(" m"))
                    .changed()
                {
                    put(StringChange::Length(l));
                }
                // Direction: its own, or (a V's leg) where the legs meet.
                let legs = t.strings.iter().filter(|x| x.wire == s.wire).count();
                if legs == 1 {
                    let (angle, direction) = s.angles();
                    let (mut dn, mut dr) = (angle, (direction + ahead).rem_euclid(360.0));
                    let a1 = crate::style::field(ui, egui::DragValue::new(&mut dn).range(0.0..=180.0).speed(0.5).max_decimals(2).suffix("°"));
                    let a2 = crate::style::field(ui, egui::DragValue::new(&mut dr).range(0.0..=360.0).speed(0.5).max_decimals(2).suffix("°"));
                    if a1.changed() || a2.changed() {
                        put(StringChange::Direction(dn, (dr - ahead).rem_euclid(360.0)));
                    }
                } else {
                    let (dn, dr, _) = ends.map_or((0.0, 0.0, 0.0), |(a, b)| polar(a, b));
                    let why = "One of two strings to one wire point: its direction follows where they meet (their lengths)";
                    ui.label(format!("{dn:.2}°")).on_hover_text(why);
                    ui.label(format!("{:.2}°", (dr + ahead).rem_euclid(360.0))).on_hover_text(why);
                }
                // Weight, wind area, compression.
                if let Some((a, id)) = a.zip(entry) {
                    // From the library: every parameter read-only, its
                    // entry's (a value the file keeps that differs: a
                    // warning, nothing changed).
                    crate::placed_strings::value_cell(ui, s.weight.map(|w| w.si()), Some(crate::placed_strings::given(s, t, a).0), "N", 1, Some(id), 1e-9);
                    crate::placed_strings::value_cell(ui, s.wind_area.map(|w| w.si()), Some(crate::placed_strings::given(s, t, a).1), "m²", 3, Some(id), 1e-12);
                    ui.label(
                        s.compression
                            .map(|c| c.si())
                            .or(a.compression_load.map(|c| c.si()))
                            .map_or("— (tension only)".to_owned(), |c| format!("{c:.0} N")),
                    )
                    .on_hover_text(format!("From library entry {id} (edited in the library only)"));
                    let l = s.limits().or(a.limits());
                    let mut words: Vec<String> = Vec::new();
                    if let Some(v) = l.max_load {
                        words.push(format!("{v:.0} N"));
                    }
                    for (n, v) in [
                        ("swing", l.max_swing_deg),
                        ("across", l.max_swing_across_deg),
                        ("along", l.max_swing_along_deg),
                    ] {
                        if let Some(v) = v {
                            words.push(format!("{n} {v:.1}°"));
                        }
                    }
                    ui.label(if words.is_empty() { "—".to_owned() } else { words.join(", ") })
                        .on_hover_text(format!("From library entry {id} (edited in the library only)"));
                    let d = if s.description.is_empty() { a.name.clone() } else { s.description.clone() };
                    ui.label(d).on_hover_text(format!("From library entry {id} (edited in the library only)"));
                } else {
                    let mut w = s.weight.map(|w| w.si()).or(a.map(|a| a.weight.si())).unwrap_or(0.0);
                    if crate::style::field(ui, egui::DragValue::new(&mut w).range(0.0..=1e6).speed(1.0).max_decimals(1).suffix(" N")).changed() {
                        put(StringChange::Weight(w));
                    }
                    let mut wa = s.wind_area.map(|w| w.si()).or(a.map(|a| a.wind_area.si())).unwrap_or(0.0);
                    if crate::style::field(ui, egui::DragValue::new(&mut wa).range(0.0..=100.0).speed(0.005).max_decimals(3).suffix(" m²")).changed() {
                        put(StringChange::WindArea(wa));
                    }
                    ui.horizontal(|ui| {
                        let mut push = s.compression.is_some();
                        let mut c = s.compression.map_or(0.0, |c| c.si());
                        let a = ui.checkbox(&mut push, "");
                        let b = ui.add_enabled(push, egui::DragValue::new(&mut c).range(0.0..=1e7).speed(10.0).max_decimals(0).suffix(" N"));
                        if a.changed() || b.changed() {
                            put(StringChange::Compression(push.then_some(c)));
                        }
                    });
                    for c in limits_cell(ui, s.limits(), a.map(|a| a.limits()).unwrap_or_default()) {
                        put(c);
                    }
                    let mut d = s.description.clone();
                    if ui.add(egui::TextEdit::singleline(&mut d).desired_width(160.0)).changed() {
                        put(StringChange::Description(d));
                    }
                }
                ui.horizontal(|ui| {
                    if entry.is_none()
                        && ui
                        .small_button("Save to library")
                        .on_hover_text("Its length, weight, wind area and kind as one of the insulator assemblies")
                        .clicked()
                    {
                        save = Some(s.label.clone());
                    }
                    if ui.small_button("🗑").on_hover_text("Delete this string").clicked() {
                        delete = Some(s.label.clone());
                    }
                });
                ui.end_row();
            }
        });
        // The changes, each by the edit of the structure application (its
        // wire point placed again when its geometry changed).
        for (label, change) in changes {
            match edit::set_string(doc, t, g, insulators, &label, change) {
                Ok(()) => changed = true,
                Err(e) => self.message = Some((e, true)),
            }
        }
        if let Some(label) = delete {
            edit::delete_string(doc, t, g, &label);
            self.message = Some((format!("deleted string {label}"), false));
            changed = true;
        }
        if let Some(label) = save {
            let id = format!("{}-{label}", t.id);
            match edit::assembly_text(t, g, insulators, &label, &id) {
                Ok(text) => self.request = Some(Request::SaveInsulator { id, text }),
                Err(e) => self.message = Some((e, true)),
            }
        }
        if t.strings.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No string yet: pick an attachment point (or add one), then + New string or From the library.",
                )
                .weak(),
            );
        }
        changed
    }

    /// The Set points sheet: each set — its number (typed), the wire
    /// point it is on, suspension or strain (from its insulators), a
    /// delete; and a set added on a wire point without one.
    fn sets_sheet(&mut self, ui: &mut egui::Ui, doc: &mut DocumentMut, t: &StructureType) -> bool {
        let mut changed = false;
        let kind = |w: &str| {
            let on: Vec<&ohl_structures::TypeString> =
                t.strings.iter().filter(|x| x.wire == w).collect();
            if on.is_empty() {
                "fixed (no string)"
            } else if on.iter().any(|x| x.strain) {
                "strain"
            } else {
                "suspension"
            }
        };
        let mut drop_set: Option<String> = None;
        egui::Grid::new("type-sets").striped(true).show(ui, |ui| {
            for (h, tip) in [
                (
                    "set",
                    "Its number: sections and jumpers end here (unique on the structure)",
                ),
                ("on wire point", "The wire point it is on"),
                (
                    "kind",
                    "From its string: suspension (the wire runs through) or strain (the wire ends)",
                ),
                ("", ""),
            ] {
                ui.strong(h).on_hover_text(tip);
            }
            ui.end_row();
            let mut sets: Vec<&ohl_structures::TypeWire> =
                t.wires.iter().filter(|w| w.set.is_some()).collect();
            sets.sort_by_key(|w| w.set);
            for w in sets {
                let set = w.set.expect("filtered");
                let mut n = i64::from(set);
                if ui
                    .add(egui::DragValue::new(&mut n).range(1..=99_999))
                    .changed()
                {
                    match edit::set_set(doc, t, &w.label, u32::try_from(n).unwrap_or(set)) {
                        Ok(()) => changed = true,
                        Err(e) => self.message = Some((e, true)),
                    }
                }
                // Moved to another wire point (one without a set).
                let mut on = w.label.clone();
                egui::ComboBox::from_id_salt(("set-on", set))
                    .selected_text(&on)
                    .show_ui(ui, |ui| {
                        for x in t
                            .wires
                            .iter()
                            .filter(|x| x.set.is_none() || x.label == w.label)
                        {
                            ui.selectable_value(&mut on, x.label.clone(), &x.label);
                        }
                    });
                if on != w.label {
                    edit::move_set(doc, &w.label, &on, set);
                    changed = true;
                }
                ui.label(kind(&w.label));
                if ui
                    .small_button("🗑")
                    .on_hover_text("Take the set off (the wire point stays)")
                    .clicked()
                {
                    drop_set = Some(w.label.clone());
                }
                ui.end_row();
            }
        });
        if let Some(l) = drop_set {
            edit::drop_set(doc, &l);
            changed = true;
        }
        // A new set on a wire point without one.
        let free: Vec<&str> = t
            .wires
            .iter()
            .filter(|w| w.set.is_none())
            .map(|w| w.label.as_str())
            .collect();
        let mut add: Option<String> = None;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!free.is_empty(), |ui| {
                egui::ComboBox::from_id_salt("set-add")
                    .selected_text("+ Set on wire point…")
                    .show_ui(ui, |ui| {
                        for l in &free {
                            if ui.selectable_label(false, *l).clicked() {
                                add = Some((*l).to_owned());
                            }
                        }
                    })
                    .response
                    .on_hover_text("A set where a wire will be strung: its number is the next free one; change it here");
            });
        });
        if let Some(l) = add
            && let Some(next) = edit::add_set(doc, t, &l)
        {
            changed = true;
            self.message = Some((format!("set {next} on {l}"), false));
        }
        changed
    }
}

/// An insulator's limits in a table cell (checked by Checks › String checks):
/// each ticked and given, or unticked — not given, its assembly's shown
/// dimmed. The changes asked for.
fn limits_cell(
    ui: &mut egui::Ui,
    own: ohl_structures::InsulatorLimits,
    from: ohl_structures::InsulatorLimits,
) -> Vec<StringChange> {
    let fields = edit::limit_fields(own, from);
    let mut out = Vec::new();
    ui.horizontal(|ui| {
        for edit::LimitField {
            name,
            own: v,
            inherited,
            start: default,
            angle,
            change: make,
        } in fields
        {
            let mut on = v.is_some();
            let mut x = v.or(inherited).unwrap_or(default);
            let tick = ui.checkbox(&mut on, name);
            let d = if on {
                ui.add(if angle {
                    egui::DragValue::new(&mut x)
                        .range(0.0..=180.0)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°")
                } else {
                    egui::DragValue::new(&mut x)
                        .range(1.0..=1e9)
                        .speed(100.0)
                        .max_decimals(0)
                        .suffix(" N")
                })
            } else if let Some(i) = inherited {
                ui.weak(if angle {
                    format!("{i:.2}°")
                } else {
                    format!("{i:.0} N")
                })
                .on_hover_text("Its assembly's")
            } else {
                ui.weak("—")
            };
            if tick.changed() || (on && d.changed()) {
                out.push(make(on.then_some(x)));
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYLON: &str = r#"id = "P"
name = "p"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "pinned"

[[node]]
id = "N2"
point = ["0 m", "0 m", "30 m"]

[[node]]
id = "N3"
point = ["-6 m", "0 m", "30 m"]

[[member]]
id = "M1"
nodes = ["N1", "N2"]

[[member]]
id = "M2"
nodes = ["N2", "N3"]

[[point]]
label = "A1"
node = "N3"
"#;

    fn read(doc: &DocumentMut) -> StructureType {
        StructureType::parse(std::path::Path::new("p.ohls"), &doc.to_string()).unwrap()
    }

    /// A wire point clicked in the view shows the row of the string ending
    /// there in Strings (decided 2026-11-21: the wire point follows from its
    /// string), on the structure screen too, not only in the Edit window.
    #[test]
    fn a_wire_point_clicked_shows_its_string() {
        let mut doc: DocumentMut = PYLON.parse().unwrap();
        let t = read(&doc);
        let w = edit::add_strings(&mut doc, &t, &["A1".to_string()], 4.0).unwrap();
        let t = read(&doc);
        let s = t
            .strings
            .iter()
            .find(|x| x.wire == w)
            .unwrap()
            .label
            .clone();
        let mut ws = Workspace::default();
        assert!(ws.library_strings.is_none());
        ws.show_row(&Handle::Wire(w.clone()), &t);
        assert_eq!(ws.sheet, Sheet::Strings);
        assert_eq!(ws.focus, Some((Sheet::Strings, s)));
        // A wire point no string ends at: its own row.
        ws.show_row(&Handle::Wire("W-none".into()), &t);
        assert_eq!(ws.sheet, Sheet::Wires);
        assert_eq!(ws.focus, Some((Sheet::Wires, "W-none".to_string())));
    }

    /// A string from the insulator library has none of its parameters
    /// typed in the Strings table (decided 2026-11-21): only its direction
    /// (two angles) is a typed number; without an entry its weight, wind
    /// area and length are typed too.
    #[test]
    fn a_library_string_has_its_parameters_read_only() {
        use egui::accesskit::Role;
        use egui_kittest::{Harness, kittest::Queryable};
        let a = ohl_structures::InsulatorAssembly::parse(
            std::path::Path::new("I1.ohli"),
            "format = \"ohl-insulator\"\nversion = 3\nid = \"I1\"\nname = \"I-string\"\nkind = \"suspension\"\nlength = \"3.5 m\"\nweight = \"900 N\"\nwind_area = \"0.25 m2\"",
        )
        .unwrap();
        let mut lib = InsulatorLibrary::default();
        lib.insert(std::path::Path::new("I1.ohli"), a.clone())
            .unwrap();
        let typed = |with: bool| {
            let mut doc: DocumentMut = PYLON.parse().unwrap();
            let t = read(&doc);
            edit::new_string(&mut doc, &t, "A1", with.then_some(&a), 3.5, None).unwrap();
            let t = read(&doc);
            let g = geometry(&t, &lib);
            let mut h = Harness::builder()
                .with_size(egui::vec2(2400.0, 400.0))
                .build_ui_state(
                    |ui, (ws, doc): &mut (Workspace, DocumentMut)| {
                        ws.strings_sheet(ui, doc, &t, &g, &lib);
                    },
                    (Workspace::default(), doc),
                );
            h.run();
            h.query_all_by_role(Role::SpinButton).count()
        };
        // From the library: the two angles only (and, above the table,
        // the length of a new string); the compression's field and the
        // limits' are gone with the rest.
        assert_eq!(typed(true), 3);
        assert!(typed(false) > 2, "without an entry its values are typed");
    }

    /// The screen's edits are those of the structure application, on the
    /// basics: an attachment point, an I-string under it with a set on its
    /// wire point, the point moved (its wire point follows), read back (the
    /// edits themselves are tested in `ohl-structure-edit`); the body is
    /// left as it was.
    /// A point on a joint dragged: its offset changes, the link stays, the
    /// joint does not move; released on another joint: relinked there at
    /// no offset when it is an attach joint, refused otherwise; a point of
    /// its own moves (2026-10-21).
    #[test]
    fn a_dragged_point_changes_its_offset_or_is_relinked() {
        let mut doc: DocumentMut = PYLON.parse().unwrap();
        let t = read(&doc);
        let a1 = Handle::Point("A1".into());
        let n3 = t.joint("N3").unwrap().position;
        super::drag_point(&mut doc, &t, &a1, [-6.0, 0.4, 30.0], None).unwrap();
        let t = read(&doc);
        assert_eq!(t.point_link("A1"), Some(("N3", [0.0, 0.4, 0.0])));
        assert_eq!(t.joint("N3").unwrap().position, n3);
        // N2 has no kind: not an attach joint, the link refused.
        let e =
            super::drag_point(&mut doc.clone(), &t, &a1, [6.0, 0.0, 30.0], Some("N2")).unwrap_err();
        assert!(e.contains(ohl_structures::NOT_ATTACH), "{e}");
        edit::links::set_joint_kind(&mut doc, &t, "N2", Some(ohl_structures::JointKind::Attach))
            .unwrap();
        let t = read(&doc);
        super::drag_point(&mut doc, &t, &a1, [6.0, 0.0, 30.0], Some("N2")).unwrap();
        let t = read(&doc);
        assert_eq!(t.point_link("A1"), Some(("N2", [0.0; 3])));
        let a2 = edit::add_point(&mut doc, &t, [1.0, 0.0, 20.0]);
        let t = read(&doc);
        super::drag_point(
            &mut doc,
            &t,
            &Handle::Point(a2.clone()),
            [2.0, 0.0, 20.0],
            None,
        )
        .unwrap();
        let t = read(&doc);
        let p = t.points.iter().find(|p| p.label == a2).unwrap();
        assert_eq!(p.position()[0].si(), 2.0);
    }

    #[test]
    fn the_screen_uses_the_shared_edits_on_the_basics() {
        let mut doc: DocumentMut = PYLON.parse().unwrap();
        let t = read(&doc);
        let a2 = edit::add_point(&mut doc, &t, [6.0, 0.0, 30.0]);
        let t = read(&doc);
        let w = edit::add_strings(&mut doc, &t, std::slice::from_ref(&a2), 4.0).unwrap();
        let t = read(&doc);
        let set = edit::add_set(&mut doc, &t, &w).unwrap();
        let t = read(&doc);
        edit::move_to(&mut doc, &t, &Handle::Point(a2), [7.0, 0.0, 30.0]).unwrap();
        let t = read(&doc);
        let g = geometry(&t, &InsulatorLibrary::default());
        assert_eq!(g.at(&w), Some([7.0, 0.0, 26.0]));
        assert_eq!(t.wires[0].set, Some(set));
        assert_eq!((t.nodes.len(), t.members.len()), (3, 2));
        assert_eq!(compass_radius(&g), 8.75_f64.max(0.35 * 30.0));
    }

    /// The structure screen asks too (decided 2026-11-16: "also in OHL
    /// design"): A1, 6 m from joint N2, to be linked there (the Link tool
    /// or its joint chosen in the table) is not linked at once — asked,
    /// the default onto the joint; its position kept, the offset is the 6
    /// m. Onto it: no offset. N3, left with no point, is no attach joint
    /// any more: linking back is refused. A point on the joint is linked
    /// without a question; a joint that takes no link is refused, said.
    #[test]
    fn the_screen_asks_onto_the_joint_or_an_offset() {
        let mut doc: DocumentMut = PYLON.parse().unwrap();
        let t = read(&doc);
        edit::links::set_joint_kind(&mut doc, &t, "N2", Some(ohl_structures::JointKind::Attach))
            .unwrap();
        let start = doc.clone();
        let t = read(&doc);
        let mut w = Workspace::default();
        assert!(!w.request_link(&mut doc, &t, "A1", "N2"));
        let ask = w.link_ask.clone().expect("asked");
        assert_eq!(ask.how, edit::links::LinkHow::Onto, "the default");
        assert_eq!(ask.offset, [-6.0, 0.0, 0.0]);
        assert_eq!(doc.to_string(), start.to_string(), "nothing linked yet");
        let mut kept = doc.clone();
        let mut wk = Workspace {
            link_ask: Some(ask.clone()),
            ..Workspace::default()
        };
        assert!(wk.answer_link(&mut kept, edit::links::LinkHow::KeepPosition));
        assert_eq!(read(&kept).point_link("A1"), Some(("N2", [-6.0, 0.0, 0.0])));
        assert!(w.answer_link(&mut doc, edit::links::LinkHow::Onto));
        assert!(w.link_ask.is_none());
        let t = read(&doc);
        assert_eq!(t.point_link("A1"), Some(("N2", [0.0; 3])));
        assert_eq!(t.joint("N3").unwrap().kind, None, "N3 left with no point");
        assert!(!w.request_link(&mut doc, &t, "A1", "N3"));
        assert!(
            w.message
                .as_ref()
                .is_some_and(|m| m.1 && m.0.contains(ohl_structures::NOT_ATTACH))
        );
        assert!(w.link_ask.is_none());
        // On the joint: linked without a question.
        let a2 = edit::add_point(&mut doc, &t, [0.0, 0.0, 30.0005]);
        let t = read(&doc);
        assert!(w.request_link(&mut doc, &t, &a2, "N2"));
        assert!(w.link_ask.is_none());
        assert_eq!(read(&doc).point_link(&a2), Some(("N2", [0.0; 3])));
    }

    /// The question's window (the shared one): the two choices with the
    /// distance, Escape cancels (nothing changes), its position kept and
    /// Enter links at the offset.
    #[test]
    fn the_screens_question_window_links_or_cancels() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::Queryable;
        let mut doc: DocumentMut = PYLON.parse().unwrap();
        let t = read(&doc);
        edit::links::set_joint_kind(&mut doc, &t, "N2", Some(ohl_structures::JointKind::Attach))
            .unwrap();
        let start = doc.to_string();
        let t = read(&doc);
        let mut w = Workspace::default();
        w.request_link(&mut doc, &t, "A1", "N2");
        let mut h = Harness::new_ui_state(
            |ui, s: &mut (Workspace, DocumentMut)| {
                let ctx = ui.ctx().clone();
                s.0.link_ask_window(&ctx, &mut s.1);
            },
            (w, doc),
        );
        h.run();
        h.get_by_label_contains("Point A1 is 6.000 m from joint N2");
        h.get_by_label("Move the point onto the joint");
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(h.state().0.link_ask.is_none());
        assert_eq!(h.state().1.to_string(), start);
        // Asked again: its position kept, Enter.
        {
            let (w, doc) = h.state_mut();
            let t = read(doc);
            w.request_link(doc, &t, "A1", "N2");
        }
        h.run();
        h.get_by_label_contains("Keep its position").click();
        h.run();
        assert_eq!(
            h.state().0.link_ask.as_ref().map(|a| a.how),
            Some(edit::links::LinkHow::KeepPosition)
        );
        h.key_press(egui::Key::Enter);
        h.run();
        assert!(h.state().0.link_ask.is_none());
        assert_eq!(
            read(&h.state().1).point_link("A1"),
            Some(("N2", [-6.0, 0.0, 0.0]))
        );
    }
}
