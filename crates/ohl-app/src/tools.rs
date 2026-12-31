// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tools, the hotbar and the inventory (as in Minecraft): every tool is in
//! the inventory; the hotbar holds nine of them; choosing a slot only holds
//! its tool — a click on an object uses it (Select held: selects it); a
//! right-click selects the object and opens its menu, Escape holds Select
//! again (OHL-Design UI review, 2026-10-26). Tools are data, so new ones are added to
//! [`Tool::ALL`] and appear in the inventory.

use eframe::egui;

/// A tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    /// Select objects and see their properties.
    Select,
    /// Click a structure: a window to move it.
    Move,
    /// Click a structure, a string, a span (its section) or a
    /// jumper: delete it (with a confirmation listing what goes with it).
    Delete,
    /// Open the "Go to structure" window.
    GoTo,
    /// Click a structure, a string or a span: its editor window.
    Edit,
    /// Click the ground: a new structure there.
    AddStructure,
    /// The cursor snapped to an alignment, its station and offset under
    /// it; a click: the Place by station window there
    /// ([`crate::station_place`]).
    Station,
    /// Click an attachment point or a wire point: a new string
    /// hanging from it (a structure elsewhere: from its top).
    AddString,
    /// Click a structure or one of its points: a post insulator standing
    /// on it (upright, a horizontal line post or a braced post; decided
    /// 2026-11-14), its wire point at its top.
    AddPost,
    /// Click strings in line order, Enter: a new section.
    StringWire,
    /// Click a survey or LiDAR point, a structure or the ground: a
    /// new alignment point there (its window: on no alignment, or put
    /// between the two closest points of the nearest alignment).
    AddAlignment,
    /// Click a point of an alignment, the new points, then another
    /// point of it: the stretch between them replaced; or from an end,
    /// Enter: the alignment extended there.
    EditAlignment,
    /// Click points in order (an alignment point: a junction; the
    /// ground: a free point), Enter: a new alignment through them.
    NewAlignment,
    /// Click a structure: the jumpers missing there; or two
    /// strings: a jumper between them.
    AddJumper,
    /// Click a span: a span point, a point load or a spread load
    /// there (by fraction, distance, station or regular spacing).
    OnSpan,
    /// Click a structure: another structure type in its place, its
    /// wires rewired ([`crate::replace`]).
    Replace,
    /// Click an attachment point, then a joint of its structure's
    /// type: the point linked to it where it is, the distance kept as its
    /// offset (a rigid link) — [`crate::link_tool`].
    Link,
    /// Click an attachment point of a typed structure (one chosen when
    /// several share its place), then a joint of its type: the point
    /// moved there — this structure only (a relink) or the type (all its
    /// structures); asked, onto the joint or its position kept, when it
    /// is not on it (decided 2026-11-15; [`crate::link_tool`]).
    MovePoint,
    /// Click two points: the distance between them
    /// ([`crate::measure`]).
    MeasureDistance,
    /// Click a point: its height above the ground.
    MeasureHeight,
    /// Click two points: their stations and offsets along the
    /// route.
    MeasureStations,
    /// Click two wires: the shortest distance between them.
    MeasureWires,
    /// Click a wire: its clearance to the ground there and along
    /// its span.
    MeasureClearance,
    /// Click a wire, then an object: the shortest distance.
    MeasureObject,
    /// Click three points: the angle at the second between the lines to
    /// the first and the third (decided 2026-11-04).
    MeasureAngle,
    /// Click an object or a point: a note kept there.
    Note,
    /// Click an object, choose LiDAR classes, move along it: the
    /// nearest point of those classes measured live; a click keeps it
    /// ([`crate::follow`]).
    Follow,
    /// The LiDAR editing window (O41): taken, nothing opens and the
    /// camera stays; clicks draw an area's corners, Enter closes it and
    /// opens the window with it; the window
    /// selects every point of the cloud by areas, a height band, classes
    /// and more, and changes their class, withholds, crops or restores
    /// them ([`crate::lidar_window`]).
    LidarEdit,
}

impl Tool {
    /// Every tool, theme by theme ([`THEMES`]): the inventory and the
    /// Edit › Tools list them in this order.
    pub const ALL: [Tool; 28] = [
        Tool::Select,
        Tool::Edit,
        Tool::Delete,
        Tool::GoTo,
        Tool::NewAlignment,
        Tool::AddAlignment,
        Tool::EditAlignment,
        Tool::AddStructure,
        Tool::Station,
        Tool::Move,
        Tool::Replace,
        Tool::Link,
        Tool::MovePoint,
        Tool::AddString,
        Tool::AddPost,
        Tool::StringWire,
        Tool::AddJumper,
        Tool::OnSpan,
        Tool::MeasureDistance,
        Tool::MeasureHeight,
        Tool::MeasureStations,
        Tool::MeasureWires,
        Tool::MeasureClearance,
        Tool::MeasureObject,
        Tool::MeasureAngle,
        Tool::Follow,
        Tool::Note,
        Tool::LidarEdit,
    ];

    /// Its theme, by its name in [`THEMES`].
    pub fn theme(self) -> &'static str {
        match self {
            Tool::Select | Tool::Edit | Tool::Delete | Tool::GoTo => "General",
            Tool::NewAlignment | Tool::AddAlignment | Tool::EditAlignment => "Alignments",
            Tool::AddStructure
            | Tool::Station
            | Tool::Move
            | Tool::Replace
            | Tool::Link
            | Tool::MovePoint
            | Tool::AddString
            | Tool::AddPost => "Structures",
            Tool::StringWire | Tool::AddJumper | Tool::OnSpan => "Wires",
            Tool::MeasureDistance
            | Tool::MeasureHeight
            | Tool::MeasureStations
            | Tool::MeasureWires
            | Tool::MeasureClearance
            | Tool::MeasureObject
            | Tool::MeasureAngle
            | Tool::Follow
            | Tool::Note => "Measure",
            Tool::LidarEdit => "Terrain",
        }
    }

    /// Name.
    pub fn name(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Move => "Move structure",
            Tool::Delete => "Delete",
            Tool::GoTo => "Go to structure",
            Tool::Edit => "Edit",
            Tool::AddStructure => "Add structure",
            Tool::Station => "Place by station",
            Tool::AddString => "Add string",
            Tool::AddPost => "Add post insulator",
            Tool::StringWire => "String wire",
            Tool::AddAlignment => "Add alignment point",
            Tool::NewAlignment => "New alignment",
            Tool::EditAlignment => "Edit alignment",
            Tool::AddJumper => "Add jumper",
            Tool::OnSpan => "Add on span",
            Tool::Replace => "Replace structure",
            Tool::Link => "Link attachment point",
            Tool::MovePoint => "Move attachment point",
            Tool::MeasureDistance => "Distance",
            Tool::MeasureHeight => "Height above ground",
            Tool::MeasureStations => "Stations",
            Tool::Note => "Note",
            Tool::MeasureWires => "Wire to wire",
            Tool::MeasureClearance => "Clearance at a point",
            Tool::MeasureObject => "Wire to object",
            Tool::MeasureAngle => "Angle between points",
            Tool::Follow => "Follow and snap",
            Tool::LidarEdit => "Edit LiDAR points",
        }
    }

    /// Icon in a slot as text (glyphs of egui's default fonts, each drawn:
    /// see `glyph_tests`): a fallback, the slots and menus show the SVG
    /// (`crate::icons`). Only the glyph test reads it.
    #[cfg(test)]
    pub fn icon(self) -> &'static str {
        match self {
            Tool::Select => "⬉",
            Tool::Move => "✋",
            Tool::Delete => "🗑",
            Tool::GoTo => "⤴",
            Tool::Edit => "🖊",
            Tool::AddStructure => "‡",
            Tool::Station => "⬇",
            Tool::AddString => "⛓",
            Tool::AddPost => "⬆",
            Tool::StringWire => "≈",
            Tool::AddAlignment => "⛶",
            Tool::NewAlignment => "📍",
            Tool::EditAlignment => "✂",
            Tool::AddJumper => "Ψ",
            Tool::OnSpan => "◎",
            Tool::Replace => "⬌",
            Tool::Link => "🔗",
            Tool::MovePoint => "↘",
            Tool::MeasureDistance => "↔",
            Tool::MeasureHeight => "↕",
            Tool::MeasureStations => "📏",
            Tool::Note => "🖹",
            Tool::MeasureWires => "≈",
            Tool::MeasureClearance => "⬇",
            Tool::MeasureObject => "↘",
            Tool::MeasureAngle => "Λ",
            Tool::Follow => "🎯",
            Tool::LidarEdit => "⬇",
        }
    }

    /// Its shortcut key, if any.
    pub fn key(self) -> Option<&'static str> {
        match self {
            Tool::Move => Some("M"),
            Tool::GoTo => Some("G"),
            _ => None,
        }
    }

    /// What a click does with it.
    pub fn help(self) -> &'static str {
        match self {
            Tool::Select => "click an object to select it",
            Tool::Move => "click a structure to move it",
            Tool::Delete => {
                "click a structure, string, span, jumper, alignment point, span point, spread or spacer to delete it (what goes with it is listed first)"
            }
            Tool::GoTo => "click to open the Go to window",
            Tool::Edit => {
                "click an object to edit it in its window: a structure, string, span (its section), jumper, alignment point, span point, spacer, LiDAR point, kept measurement or note"
            }
            Tool::AddStructure => {
                "click an alignment point (the structure stands on it; its window puts others on the alignment's other points too) or the ground to add a structure there"
            }
            Tool::Station => {
                "the cursor snaps to the nearest alignment (its station and offset under it): click to place a structure there by station and offset — typed in its window, drawn where it goes before Place; click a structure to move it by station or place copies of it (every so many metres)"
            }
            Tool::AddString => {
                "click an attachment point or a wire point to hang a new string from it; or two span points: a spacer between them"
            }
            Tool::AddPost => {
                "click a structure or a point of it: a post insulator standing there, its wire point at its top — upright, a horizontal line post or a braced post, chosen in its window; or the ground: a post support (a post on a pedestal)"
            }
            Tool::StringWire => {
                "click strings in line order, Enter: new section (Backspace: undo a point, Escape: cancel)"
            }
            Tool::AddAlignment => {
                "click a survey or LiDAR point drawn, a structure or the ground: a new alignment point — on no alignment, or (ticked in its window) between the two closest points of the nearest alignment"
            }
            Tool::NewAlignment => {
                "click points in order — an alignment point: used as it is (shared: a junction); a structure, a survey or LiDAR point drawn, or the ground: a new point. Enter: its route, then create it (Backspace: undo a point, Escape: cancel)"
            }
            Tool::EditAlignment => {
                "click a point of an alignment, then the new points (existing points are shared), then another point of it: the points between are replaced (they stay). From its first or last point, Enter adds them there; from a point in its middle, Enter offers a new alignment (Backspace: undo a point, Escape: cancel)"
            }
            Tool::AddJumper => {
                "click a structure: the jumpers missing there (section ends of the same circuit and phase); or two strings or posts: a jumper between them, through the suspension strings and posts without a set clicked in between"
            }
            Tool::OnSpan => {
                "click a span or a jumper: a point there, bare or with its object (a body or a clamp, from a template), or on a span a spread"
            }
            Tool::Replace => {
                "click a structure: choose another structure type for its place; matching wire points are rewired, the others you map (or they are removed, after a list)"
            }
            Tool::Link => {
                "click an attachment point (where a string hangs), then a ringed joint of its structure: the point is linked to that joint — not on it, you are asked: onto the joint, or its position kept at an offset (Escape or a click elsewhere: cancel)"
            }
            Tool::MovePoint => {
                "click an attachment point of a structure with a 3D type (several at one place: choose one), then a ringed joint of its type: the point moves there — this structure only, or the type (all its structures) (Escape: cancel)"
            }
            Tool::MeasureDistance => {
                "click two points — a wire where clicked (to its surface), a structure's base, a wire point, a LiDAR or survey point, or the ground: the distance and its parts, its bearing in plan and its elevation angle (Escape: start again)"
            }
            Tool::MeasureHeight => {
                "click a point — a wire (the bottom of its lowest subconductor), a LiDAR point, a structure, or anywhere: its height above the ground under it"
            }
            Tool::MeasureStations => {
                "click two points: their stations and offsets on the nearest alignment, and the difference along it (Escape: start again)"
            }
            Tool::Note => {
                "click an object or a point: write a note kept there in the project (shared; deleted with the object)"
            }
            Tool::MeasureWires => {
                "click two wires (spans or jumpers): the shortest distance between them over the whole spans as solved, to their surfaces"
            }
            Tool::MeasureClearance => {
                "click a wire: its clearance to the ground there — vertical and shortest — and the smallest along its span"
            }
            Tool::MeasureObject => {
                "click a wire (a span or a jumper), then a structure or a point: the shortest distance from the whole span, to the wire's surface"
            }
            Tool::MeasureAngle => {
                "click three points — the second is the vertex: the angle there between the lines to the first and the third, in space and in plan, with each arm's length, bearing and elevation angle (Escape: start again)"
            }
            Tool::Follow => {
                "click a wire, a jumper or a structure, tick the LiDAR classes, move the cursor along it: the nearest point of those classes measured live; click again: kept in the project (N: the closest spot; Escape: another object)"
            }
            Tool::LidarEdit => {
                "click the corners of an area on the ground where the pointer is (Backspace: undo a corner; the view moves between clicks, the mouse is not captured), Enter: the area closed and the LiDAR editing window opens with it — choose what else selects the points, Preview, then Apply (Alt + drag: a box, Alt + Shift + drag: a lasso, its points in the LiDAR points window; Look down: the view straight down; Escape, one level at a time: the corners, then the window, then the tool)"
            }
        }
    }

    /// Whether it changes the model (needs editing rights).
    pub fn edits(self) -> bool {
        // A note is kept by a viewer too (decided 2026-11-14).
        !matches!(self, Tool::Select | Tool::GoTo | Tool::Note) && !self.measuring()
    }

    /// A measuring tool (the views find what is under the cursor).
    pub fn measuring(self) -> bool {
        self.measure().is_some() || self == Tool::Follow
    }

    /// The measurement it makes, if it is a measuring tool.
    pub fn measure(self) -> Option<crate::measure::Kind> {
        match self {
            Tool::MeasureDistance => Some(crate::measure::Kind::Distance),
            Tool::MeasureHeight => Some(crate::measure::Kind::Height),
            Tool::MeasureStations => Some(crate::measure::Kind::Stations),
            Tool::MeasureWires => Some(crate::measure::Kind::WireToWire),
            Tool::MeasureClearance => Some(crate::measure::Kind::Clearance),
            Tool::MeasureObject => Some(crate::measure::Kind::WireToObject),
            Tool::MeasureAngle => Some(crate::measure::Kind::Angle),
            _ => None,
        }
    }

    /// Strings (attachment points) can be clicked while it is held,
    /// whatever the Snap menu says.
    pub fn picks_strings(self) -> bool {
        matches!(
            self,
            Tool::Delete
                | Tool::Edit
                | Tool::AddString
                | Tool::AddPost
                | Tool::StringWire
                | Tool::AddJumper
        )
    }

    /// Structure points and wire points can be clicked while it is
    /// held.
    pub fn picks_points(self) -> bool {
        matches!(
            self,
            Tool::AddString | Tool::AddPost | Tool::Link | Tool::MovePoint
        )
    }

    /// Jumpers (their points) can be clicked while it is held.
    pub fn picks_jumpers(self) -> bool {
        matches!(
            self,
            Tool::OnSpan | Tool::AddJumper | Tool::Delete | Tool::Edit
        )
    }

    /// Spans (their span points, spacers) can be clicked while it is
    /// held.
    pub fn picks_spans(self) -> bool {
        matches!(
            self,
            Tool::AddString | Tool::OnSpan | Tool::AddJumper | Tool::Delete | Tool::Edit
        )
    }

    /// Alignment points can be clicked while it is held.
    pub fn picks_alignment(self) -> bool {
        matches!(
            self,
            Tool::Delete
                | Tool::Edit
                | Tool::AddStructure
                | Tool::AddAlignment
                | Tool::NewAlignment
                | Tool::EditAlignment
        )
    }

    /// Key for saving.
    pub fn key_name(self) -> &'static str {
        match self {
            Tool::Select => "select",
            Tool::Move => "move",
            Tool::Delete => "delete",
            Tool::GoTo => "goto",
            Tool::Edit => "edit",
            Tool::AddStructure => "add_structure",
            Tool::Station => "station",
            Tool::AddString => "add_string",
            Tool::AddPost => "add_post",
            Tool::StringWire => "string_wire",
            Tool::AddAlignment => "add_alignment",
            Tool::NewAlignment => "new_alignment",
            Tool::EditAlignment => "edit_alignment",
            Tool::AddJumper => "add_jumper",
            Tool::OnSpan => "on_span",
            Tool::Replace => "replace",
            Tool::Link => "link",
            Tool::MovePoint => "move_point",
            Tool::MeasureDistance => "measure_distance",
            Tool::MeasureHeight => "measure_height",
            Tool::MeasureStations => "measure_stations",
            Tool::Note => "note",
            Tool::MeasureWires => "measure_wires",
            Tool::MeasureClearance => "measure_clearance",
            Tool::MeasureObject => "measure_object",
            Tool::MeasureAngle => "measure_angle",
            Tool::Follow => "follow",
            Tool::LidarEdit => "lidar_edit",
        }
    }
}

/// Nine slots and the active one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotbar {
    /// Slots (empty: `None`).
    pub slots: [Option<Tool>; 9],
    /// Active slot.
    pub active: usize,
}

impl Default for Hotbar {
    fn default() -> Self {
        // The tools of a first line, New alignment among them; the others
        // (Add alignment point, Edit alignment, Add jumper, Add on span,
        // Replace structure) wait in the inventory.
        let slots = Self::DEFAULT.map(Some);
        Self { slots, active: 0 }
    }
}

impl Hotbar {
    /// The slots of a new user's hotbar (a saved hotbar is kept as it is).
    pub const DEFAULT: [Tool; 9] = [
        Tool::Select,
        Tool::Move,
        Tool::Delete,
        Tool::GoTo,
        Tool::Edit,
        Tool::AddStructure,
        Tool::AddString,
        Tool::StringWire,
        Tool::NewAlignment,
    ];

    /// The active tool (Select for an empty slot).
    pub fn tool(&self) -> Tool {
        self.slots[self.active].unwrap_or(Tool::Select)
    }

    /// Makes `tool` active: its slot if it has one; otherwise it goes into
    /// an empty slot (the active one when it is empty, else the first
    /// empty one), else into the last slot — never over the first slot
    /// (Select) nor over the tool the user holds.
    pub fn hold(&mut self, tool: Tool) {
        if let Some(k) = self.slots.iter().position(|s| *s == Some(tool)) {
            self.active = k;
            return;
        }
        let k = if self.slots[self.active].is_none() {
            self.active
        } else {
            self.slots.iter().position(Option::is_none).unwrap_or(8)
        };
        self.slots[k] = Some(tool);
        self.active = k;
    }

    /// Moves the active slot by `steps` (wrapping).
    pub fn scroll(&mut self, steps: i32) {
        self.active = (self.active as i32 + steps).rem_euclid(9) as usize;
    }

    /// Saved as a comma list (empty slots blank) and the active slot.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        let slots: Vec<&str> = self
            .slots
            .iter()
            .map(|s| s.map_or("", Tool::key_name))
            .collect();
        storage.set_string("hotbar", slots.join(","));
        storage.set_string("hotbar.active", self.active.to_string());
    }

    /// As saved by [`Hotbar::save`], if saved.
    pub fn load(storage: &dyn eframe::Storage) -> Option<Hotbar> {
        let text = storage.get_string("hotbar")?;
        let mut slots = [None; 9];
        for (k, name) in text.split(',').take(9).enumerate() {
            slots[k] = Tool::ALL.into_iter().find(|t| t.key_name() == name);
        }
        let active = storage
            .get_string("hotbar.active")
            .and_then(|a| a.parse().ok())
            .filter(|a| *a < 9)
            .unwrap_or(0);
        Some(Hotbar { slots, active })
    }
}

/// A tool dragged from the inventory or a slot.
#[derive(Debug, Clone, Copy)]
struct Dragged {
    tool: Tool,
    from_slot: Option<usize>,
}

fn slot_frame(
    ui: &mut egui::Ui,
    tool: Option<Tool>,
    active: bool,
    number: Option<usize>,
) -> egui::Response {
    let size = egui::vec2(46.0, 46.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(170));
    p.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(
            if active { 3.0 } else { 1.0 },
            if active {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_gray(110)
            },
        ),
        egui::StrokeKind::Inside,
    );
    if let Some(t) = tool {
        // The icon of assets/icons/tools/, white on the dark slot.
        let icon = egui::Rect::from_center_size(rect.center(), egui::vec2(26.0, 26.0));
        t.image(ui.ctx(), 26.0)
            .tint(egui::Color32::WHITE)
            .paint_at(ui, icon);
    }
    if let Some(n) = number {
        p.text(
            rect.left_top() + egui::vec2(4.0, 2.0),
            egui::Align2::LEFT_TOP,
            n.to_string(),
            egui::FontId::proportional(10.0),
            egui::Color32::from_gray(170),
        );
    }
    // Named for screen readers (and tests): the tool, or an empty slot.
    let label = tool.map_or_else(
        || "slot: empty".to_owned(),
        |t| format!("slot: {}", t.name()),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label));
    match tool {
        Some(t) => response.on_hover_text(match t.key() {
            Some(k) => format!("{} ({k}) — {}", t.name(), t.help()),
            None => format!("{} — {}", t.name(), t.help()),
        }),
        None => response,
    }
}

/// The id of the hotbar's area.
pub const HOTBAR: &str = "hotbar";

/// What the hotbar's hint asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintAsked {
    /// Look down (Edit LiDAR points): the 3D view turned straight down,
    /// for an area exact in plan; never done by the tool itself.
    LookDown,
    /// Type coordinates… (the alignment tools): the window for the next
    /// point's coordinates, without a click.
    TypeCoordinates,
}

/// The alignment tools' button at the start of the hotbar's hint: its
/// label and hover text.
pub const TYPE_COORDINATES: (&str, &str) = (
    "Type coordinates…",
    "the next point by its E and N, without a click in the view",
);

/// Edit LiDAR points' button at the start of the hotbar's hint: its
/// label and hover text.
pub const LOOK_DOWN: (&str, &str) = (
    "Look down",
    "turn the 3D view straight down (nothing else moves): an area's corners exact in plan",
);

/// The hotbar at the bottom of the window: click a slot to hold its tool,
/// drop a tool on a slot (from the inventory or another slot); click
/// empties a slot. Its hint line holds what the tool asks for there
/// (Edit LiDAR points: Look down, when the hotbar is the 3D view's:
/// `in_3d`; the alignment tools: Type coordinates…, where a point can be
/// typed: `typed`).
pub fn hotbar_ui(
    ctx: &egui::Context,
    hotbar: &mut Hotbar,
    at: egui::Pos2,
    arranging: bool,
    in_3d: bool,
    typed: bool,
) -> Option<HintAsked> {
    let mut asked = None;
    egui::Area::new(egui::Id::new(HOTBAR))
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(at - egui::vec2(0.0, 8.0))
        // Above the views, under floating windows (library pages…).
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let slots = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for k in 0..9 {
                    let tool = hotbar.slots[k];
                    if !arranging {
                        // Slots stay put unless the inventory is open.
                        if slot_frame(ui, tool, k == hotbar.active, Some(k + 1)).clicked() {
                            hotbar.active = k;
                        }
                        continue;
                    }
                    let (_, dropped) = ui.dnd_drop_zone::<Dragged, _>(egui::Frame::NONE, |ui| {
                        let r = ui.dnd_drag_source(
                            egui::Id::new(("hotbar-slot", k)),
                            Dragged {
                                tool: tool.unwrap_or(Tool::Select),
                                from_slot: Some(k),
                            },
                            |ui| slot_frame(ui, tool, k == hotbar.active, Some(k + 1)),
                        );
                        if r.response.clicked() {
                            hotbar.active = k;
                        }
                        if r.response.secondary_clicked() {
                            hotbar.slots[k] = None;
                        }
                    });
                    if let Some(d) = dropped {
                        if let Some(from) = d.from_slot {
                            hotbar.slots.swap(from, k);
                        } else {
                            hotbar.slots[k] = Some(d.tool);
                        }
                        hotbar.active = k;
                    }
                }
            });
            // One line as wide as the slots (the whole text on hover):
            // the bar covers no more of the view than its slots.
            let text = format!(
                "{} — {} · right-click: its menu · Esc: Select · 1–9 or wheel (captured) · E: \
                 inventory (arrange)",
                hotbar.tool().name(),
                hotbar.tool().help()
            );
            ui.set_max_width(slots.response.rect.width());
            ui.horizontal(|ui| {
                if in_3d
                    && hotbar.tool() == Tool::LidarEdit
                    && ui
                        .small_button(LOOK_DOWN.0)
                        .on_hover_text(LOOK_DOWN.1)
                        .clicked()
                {
                    asked = Some(HintAsked::LookDown);
                }
                if typed
                    && ui
                        .small_button(TYPE_COORDINATES.0)
                        .on_hover_text(TYPE_COORDINATES.1)
                        .clicked()
                {
                    asked = Some(HintAsked::TypeCoordinates);
                }
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&text)
                            .small()
                            .color(egui::Color32::from_gray(200)),
                    )
                    .truncate(),
                )
                .on_hover_text(text);
            });
        });
    asked
}

/// Hotbar steps from wheel events: one per mouse-wheel notch; trackpad
/// scrolling (points) one per 30 points, at most one every 0.12 s; never
/// more than one per frame — slow turns move, fast ones do not skip.
#[derive(Debug, Clone, Default)]
pub struct WheelSteps {
    points: f32,
    last: f64,
}

impl WheelSteps {
    /// The step (+1 next slot, −1 previous) for this frame's `lines`
    /// (notch directions summed) and `points` at time `now`, s.
    pub fn step(&mut self, lines: f32, points: f32, now: f64) -> Option<i32> {
        // Wheel down (negative y) goes to the next slot.
        if lines != 0.0 {
            self.points = 0.0;
            self.last = now;
            return Some(if lines < 0.0 { 1 } else { -1 });
        }
        if points == 0.0 {
            return None;
        }
        self.points += points;
        if self.points.abs() >= 30.0 && now - self.last >= 0.12 {
            let step = if self.points < 0.0 { 1 } else { -1 };
            self.points = 0.0;
            self.last = now;
            return Some(step);
        }
        None
    }
}

/// The tools' themes, in the order the inventory and Edit › Tools show
/// them.
pub const THEMES: [&str; 6] = [
    "General",
    "Alignments",
    "Structures",
    "Wires",
    "Measure",
    "Terrain",
];

/// The inventory (E): every tool, grouped by theme; drag one onto a slot
/// of the hotbar, or drag a slot here to empty it.
pub fn inventory_ui(ctx: &egui::Context, open: &mut bool, hotbar: &mut Hotbar) {
    let mut keep = *open;
    let screen = ctx.content_rect();
    egui::Window::new("Inventory — tools")
        .open(&mut keep)
        .collapsible(false)
        .resizable(false)
        // Kept on the screen: its place is remembered between runs (a
        // larger screen before would leave it out of sight).
        .default_pos(screen.center_bottom() + egui::vec2(-200.0, -300.0))
        .show(ctx, |ui| {
            crate::tool_ui::intro(
                ui,
                "Every tool, by theme. Drag one onto a slot of the hotbar to have it at hand; \
                 drag a slot here to empty it.",
                "Hover a tool for what a click with it does. 1–9 choose a slot, a click in a \
                 view uses the tool held, a right-click opens the object's menu and Escape \
                 holds Select again. E opens and closes this window.",
                ("user-guide/tools", "the-inventory"),
            );
            let (_, dropped) =
                ui.dnd_drop_zone::<Dragged, _>(egui::Frame::group(ui.style()), |ui| {
                    for theme in THEMES {
                        ui.label(egui::RichText::new(theme).strong());
                        ui.horizontal_wrapped(|ui| {
                            for t in Tool::ALL.into_iter().filter(|t| t.theme() == theme) {
                                ui.vertical(|ui| {
                                    ui.dnd_drag_source(
                                        egui::Id::new(("inventory", t.name())),
                                        Dragged {
                                            tool: t,
                                            from_slot: None,
                                        },
                                        |ui| slot_frame(ui, Some(t), false, None),
                                    );
                                    ui.label(egui::RichText::new(t.name()).small());
                                });
                            }
                        });
                    }
                });
            if let Some(d) = dropped
                && let Some(from) = d.from_slot
            {
                hotbar.slots[from] = None;
            }
        });
    *open = keep && *open;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every tool has a theme of [`THEMES`], and [`Tool::ALL`] lists them
    /// theme by theme (the alignment tools together, …).
    #[test]
    fn tools_are_listed_by_theme() {
        let themes: Vec<&str> = Tool::ALL.iter().map(|t| t.theme()).collect();
        let mut order: Vec<&str> = themes.clone();
        order.dedup();
        assert_eq!(order, THEMES, "{themes:?}");
    }

    #[test]
    fn wheel_steps_are_one_at_a_time() {
        let mut w = WheelSteps::default();
        // A slow notch moves one slot; several notches in a frame, one.
        assert_eq!(w.step(-1.0, 0.0, 0.0), Some(1));
        assert_eq!(w.step(-3.0, 0.0, 0.01), Some(1));
        assert_eq!(w.step(1.0, 0.0, 0.5), Some(-1));
        assert_eq!(w.step(0.0, 0.0, 0.6), None);
        // Trackpad: small movements add up; then at most one per 0.12 s.
        assert_eq!(w.step(0.0, -10.0, 1.0), None);
        assert_eq!(w.step(0.0, -25.0, 1.02), Some(1));
        assert_eq!(w.step(0.0, -80.0, 1.05), None, "too soon");
        assert_eq!(w.step(0.0, -5.0, 1.2), Some(1));
    }

    #[test]
    fn hold_scroll_and_empty_slots() {
        let mut h = Hotbar::default();
        assert_eq!(h.tool(), Tool::Select);
        h.slots[8] = None;
        h.hold(Tool::Move);
        assert_eq!((h.active, h.tool()), (1, Tool::Move));
        h.scroll(-2);
        assert_eq!(h.active, 8);
        // An empty slot holds Select; holding a tool not in the bar puts
        // it in the active slot.
        assert_eq!(h.tool(), Tool::Select);
        h.slots[1] = None;
        h.hold(Tool::Move);
        assert_eq!((h.active, h.slots[8]), (8, Some(Tool::Move)));
        h.scroll(1);
        assert_eq!(h.active, 0);
    }

    /// New alignment is in a new user's hotbar; holding a tool not in the
    /// bar never takes the first slot (Select) nor the tool held: an empty
    /// slot, else the last one.
    #[test]
    fn hold_never_overwrites_select() {
        let mut h = Hotbar::default();
        assert!(h.slots.contains(&Some(Tool::NewAlignment)));
        assert_eq!(h.slots[0], Some(Tool::Select));
        // Full bar, Select held: Replace goes into the last slot.
        h.hold(Tool::Replace);
        assert_eq!((h.active, h.slots[0]), (8, Some(Tool::Select)));
        assert_eq!(h.slots[8], Some(Tool::Replace));
        // An empty slot is used first.
        h.active = 0;
        h.slots[5] = None;
        h.hold(Tool::OnSpan);
        assert_eq!((h.active, h.slots[5]), (5, Some(Tool::OnSpan)));
        assert_eq!(h.slots[0], Some(Tool::Select));
        // Holding a tool already there only moves to its slot.
        h.hold(Tool::Select);
        assert_eq!(h.active, 0);
    }
}
