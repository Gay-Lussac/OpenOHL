// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Annotations drawn by hand on the profile sheets (roadmap O26 item 1),
//! placed on the **Sheet preview** window's sheet — the plan and the
//! profile take no tool (2026-11-01). A row of tools over the sheet
//! (Select, Text, Arrow, Line, Dimension, Cloud); a click places a point
//! in the plan, the profile or on the paper, as under it
//! ([`ohl_drawing::annotation`]); the shapes of two points take a second
//! click. Select picks one (the last drawn on top), drags it, opens it
//! for editing (a double click, **Edit…**) or deletes it (**Delete**, the
//! Delete key). Each change is one command on the project's sheet
//! annotations ([`ohl_session::annotations`]): logged, undone and shared
//! as every edit. Escape takes back the first point, the selection, a
//! window.
//!
//! **Table** (roadmap O26 item 2) places a table inset by two opposite
//! corners on the paper, then asks its source (a saved check report, the
//! bill of materials or the heights of the sheet's structures:
//! [`ohl_reports::sheet_tables::offered`]); selected, its corners are
//! dragged to resize it.
//!
//! **Leader** (roadmap O26 part 3) takes the point it shows first (in the
//! plan or the profile), then where its text goes on the paper; it is
//! drawn on the sheet holding that point. Selected, its text is dragged
//! alone (the line follows it), its head alone, or the whole by its line.
//!
//! **Detail** (roadmap O26 item 5) takes the place it shows in the sheet's
//! plan first (a click on a structure: that structure, followed), then
//! two opposite corners of its box on the paper, then asks its scale,
//! label and turn ([`ohl_drawing::detail::Detail`]); it is drawn on the
//! sheet holding its place. Selected, its box is dragged (its place
//! stays) or resized by a corner; a point's mark in the plan is dragged
//! to move the place.

use eframe::egui;
use ohl_drawing::annotation::{self, Shape, SheetAnnotation, SheetPlace, SheetPoint};
use ohl_drawing::detail::{Detail, Target, Turned};
use ohl_session::Command;
use ohl_session::annotations::{Anchor, Annotation, AnnotationKind};

use crate::model::Model;

/// The section of the manual the tools' and windows' User guide buttons
/// open.
pub const GUIDE: (&str, &str) = ("user-guide/profile-sheets", "annotations-on-a-sheet");

/// How near a click must be to pick an annotation, px on screen.
const PICK_PX: f32 = 6.0;

/// How near a structure a detail inset's first click must fall to show
/// that structure, mm on the paper.
const SNAP_MM: f64 = 3.0;

/// The project's sheet annotations as the drawings read them (those that
/// do not read are left out).
pub fn of_model(model: &Model) -> Vec<SheetAnnotation> {
    model
        .session()
        .map(|s| s.sheet_annotations())
        .unwrap_or_default()
        .iter()
        .filter_map(drawn)
        .collect()
}

/// A session annotation as the drawings read it.
pub fn drawn(a: &Annotation) -> Option<SheetAnnotation> {
    serde_json::to_value(a)
        .ok()
        .and_then(|v| serde_json::from_value(v).ok())
}

/// A point of the drawings as the session keeps it.
pub fn anchor(p: &SheetPoint) -> Option<Anchor> {
    serde_json::to_value(p)
        .ok()
        .and_then(|v| serde_json::from_value(v).ok())
}

/// A stamp that changes with the project's annotations, its line and its
/// check reports (the preview is drawn again then: a table's rows and
/// whether it is out of date follow them).
pub fn stamp(model: &Model) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(s) = model.session() {
        (s.annotations_stamp(), s.reports_stamp()).hash(&mut h);
    }
    model.line_version.hash(&mut h);
    h.finish()
}

/// A window over the sheet: a new annotation's text, or one being
/// edited.
#[derive(Debug, Clone, PartialEq)]
enum Dialog {
    /// A new one (its points placed): its text and size.
    New(SheetAnnotation, String, f64),
    /// Annotation `id` edited: its text and size.
    Edit(String, String, f64),
}

/// The tools of the Sheet preview window and what they are doing.
#[derive(Debug, Default)]
pub struct Annotate {
    /// The tool held (none: Select).
    pub tool: Option<Shape>,
    /// A shape's first point placed: the point, on the paper (mm).
    first: Option<(SheetPoint, [f64; 2])>,
    /// A detail inset's first corner placed (after its place), mm, and the
    /// structure its place fell on (none: the point).
    box_first: Option<[f64; 2]>,
    /// The structure a detail inset's place fell on.
    snapped: Option<String>,
    /// The sheet's structures (id, along, offset), for a detail inset's
    /// window.
    structures: Vec<(String, f64, f64)>,
    /// The annotation selected (its id).
    pub selected: Option<String>,
    /// The selected annotation dragged: by this much on the paper, mm.
    drag: Option<[f64; 2]>,
    /// A window open over the sheet.
    dialog: Option<Dialog>,
    /// Why the last change could not be made.
    pub error: Option<String>,
    /// The sheet annotations' ids kept now.
    known: Vec<String>,
    /// A selected table's corner dragged (0 top left, 1 top right, 2
    /// bottom right, 3 bottom left): resized, not moved.
    corner: Option<usize>,
    /// A selected leader's point dragged alone (0 its text, 1 its head;
    /// none: the whole).
    part: Option<usize>,
    /// The tables' sources offered (key, name), set by the window while
    /// [`Self::wants_sources`].
    pub sources: Vec<(String, String)>,
    /// The pointer was over the sheet (the keys are the tools' then).
    hovered: bool,
    /// The changes to make: what, the command (the application performs
    /// them as any edit).
    pub actions: Vec<(String, Command)>,
}

impl Annotate {
    /// The row of tools over the sheet.
    pub fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ohl_ui::tool_window::label(
                ui,
                "Annotate",
                "Lines, arrows, clouds, dimensions, texts and leaders drawn by hand on the \
                 sheets, kept with the project. Where the first click falls decides where the annotation \
                 stays: in the plan (by station and offset), in the profile (by station and \
                 height) — on every sheet showing that stretch, whatever the stations, paper \
                 or scales — or on the paper (on the sheet holding the station it was placed \
                 on). Escape takes back a first point or the selection.",
            );
            let mut pick = |ui: &mut egui::Ui, tool: Option<Shape>, name: &str, hover: &str| {
                if ui
                    .selectable_label(self.tool == tool, name)
                    .on_hover_text(hover)
                    .clicked()
                {
                    self.tool = tool;
                    self.first = None;
                    self.box_first = None;
                }
            };
            pick(
                ui,
                None,
                "Select",
                "Click an annotation to select it, drag it to move it, double-click it to edit \
                 it; Delete deletes it",
            );
            for s in Shape::ALL {
                let hover = match s {
                    Shape::Text => "Click where the text starts, then type it",
                    Shape::Leader => {
                        "Click the point it shows in the plan or the profile, then where its \
                         text goes on the paper, then type it"
                    }
                    Shape::Arrow => "Click the arrow's tail (where its text goes), then its head",
                    Shape::Line => "Click the line's two ends",
                    Shape::Dimension => {
                        "Click its two ends: it writes the length between them (in the profile \
                         the height when it stands upright), or the text you give"
                    }
                    Shape::Cloud => "Click two opposite corners of what it encloses",
                    Shape::Table => {
                        "Click two opposite corners of its room on the paper, then choose the \
                         table: a saved check report, the bill of materials or the heights of \
                         the sheet's structures"
                    }
                    Shape::Detail => {
                        "A window of the true plan at a larger scale: click the place it shows \
                         in the sheet's plan (on a structure: that structure, followed when it \
                         moves), then two opposite corners of its box on the paper, then choose \
                         its scale, label and turn"
                    }
                };
                pick(ui, Some(s), s.name(), hover);
            }
            crate::help::guide_button(ui, "Annotate", GUIDE);
        });
    }

    /// The tools at work on the sheet shown at `rect` (`k` px per mm),
    /// its places `place`, the annotations `list`; by `user` at `time`.
    /// Paints what is being placed, selected or moved.
    #[allow(clippy::too_many_arguments)]
    pub fn on_sheet(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        k: f32,
        place: &SheetPlace,
        list: &[SheetAnnotation],
        kept: &dyn Fn(&str) -> Option<Annotation>,
        user: &str,
        time: &dyn Fn() -> String,
    ) {
        let rect = response.rect;
        let mm_of = |p: egui::Pos2| -> [f64; 2] {
            [
                ((p.x - rect.min.x) / k) as f64,
                ((p.y - rect.min.y) / k) as f64,
            ]
        };
        let screen =
            |m: [f64; 2]| egui::pos2(rect.min.x + m[0] as f32 * k, rect.min.y + m[1] as f32 * k);
        let tolerance = (PICK_PX / k) as f64;
        // Escape, while no window takes it (Delete: [`Self::delete_key`]).
        self.hovered = response.hovered();
        self.structures.clone_from(&place.structures);
        if self.dialog.is_none()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            if self.first.is_some() {
                self.first = None;
                self.box_first = None;
            } else {
                self.selected = None;
            }
        }
        let hover = response.hover_pos().map(mm_of);
        match self.tool {
            None => self.select(response, place, list, tolerance, &mm_of, kept),
            Some(shape) => {
                if response.clicked()
                    && let Some(p) = response.interact_pointer_pos()
                {
                    let mm = mm_of(p);
                    self.place_point(shape, place, mm, user, time);
                }
            }
        }
        let painter = ui.painter_at(rect);
        let mark = ui.visuals().selection.stroke.color;
        // The first point and the shape to the pointer.
        if let Some((_, a)) = &self.first {
            painter.circle_stroke(screen(*a), 4.0, egui::Stroke::new(1.5, mark));
            // A detail inset's place, then its box to the pointer.
            if self.tool == Some(Shape::Detail) {
                if let (Some(c), Some(b)) = (self.box_first, hover) {
                    painter.rect_stroke(
                        egui::Rect::from_two_pos(screen(c), screen(b)),
                        0.0,
                        egui::Stroke::new(1.0, mark),
                        egui::StrokeKind::Middle,
                    );
                }
            } else if let Some(b) = hover {
                let (a, b) = (screen(*a), screen(b));
                if self.tool == Some(Shape::Cloud) {
                    painter.rect_stroke(
                        egui::Rect::from_two_pos(a, b),
                        0.0,
                        egui::Stroke::new(1.0, mark),
                        egui::StrokeKind::Middle,
                    );
                } else {
                    painter.line_segment([a, b], egui::Stroke::new(1.0, mark));
                }
            }
        }
        // The selection (where it goes while dragged).
        if let Some(a) = self
            .selected
            .as_ref()
            .and_then(|id| list.iter().find(|a| &a.id == id))
            && place.shows(a)
            && let Some(points) = place.paper_points(a)
        {
            let d = self.drag.unwrap_or([0.0, 0.0]);
            let moved: Vec<egui::Pos2> = points
                .iter()
                .enumerate()
                .map(|(k, p)| match self.part {
                    Some(j) if j != k => screen(*p),
                    _ => screen([p[0] + d[0], p[1] + d[1]]),
                })
                .collect();
            let resized = self
                .corner
                .zip(a.table_box())
                .map(|(c, b)| resized(b, c, d));
            // A detail inset's place: a ring at its mark (where it goes
            // while dragged alone).
            if a.shape == Shape::Detail
                && let Some(p) = place.to_paper(&a.points[2])
            {
                let p = match self.part {
                    Some(2) => [p[0] + d[0], p[1] + d[1]],
                    _ => p,
                };
                painter.circle_stroke(screen(p), 5.0, egui::Stroke::new(1.5, mark));
            }
            let bounds = match a.shape {
                Shape::Table | Shape::Detail => {
                    let b = resized.or(a.table_box()).unwrap_or_default();
                    let b = match (resized, self.part) {
                        (Some(_), _) | (None, Some(2)) => b,
                        (None, _) => [b[0] + d[0], b[1] + d[1], b[2] + d[0], b[3] + d[1]],
                    };
                    let r = egui::Rect::from_two_pos(screen([b[0], b[1]]), screen([b[2], b[3]]));
                    // Its corners: dragged to resize it.
                    for c in [
                        r.left_top(),
                        r.right_top(),
                        r.right_bottom(),
                        r.left_bottom(),
                    ] {
                        painter.rect_filled(
                            egui::Rect::from_center_size(c, egui::vec2(6.0, 6.0)),
                            0.0,
                            mark,
                        );
                    }
                    r.shrink(3.0)
                }
                Shape::Text => {
                    let b = annotation::text_box(a, [points[0][0] + d[0], points[0][1] + d[1]]);
                    egui::Rect::from_two_pos(screen([b[0], b[1]]), screen([b[2], b[3]]))
                }
                Shape::Leader => {
                    let at = match self.part {
                        Some(1) => points[0],
                        _ => [points[0][0] + d[0], points[0][1] + d[1]],
                    };
                    let b = annotation::text_box(a, at);
                    egui::Rect::from_two_pos(screen([b[0], b[1]]), screen([b[2], b[3]]))
                        .union(egui::Rect::from_center_size(moved[1], egui::Vec2::ZERO))
                }
                _ => egui::Rect::from_two_pos(moved[0], moved[moved.len() - 1]),
            };
            painter.rect_stroke(
                bounds.expand(3.0),
                2.0,
                egui::Stroke::new(1.5, mark),
                egui::StrokeKind::Outside,
            );
            if !matches!(
                a.shape,
                Shape::Text | Shape::Cloud | Shape::Table | Shape::Leader | Shape::Detail
            ) {
                painter.line_segment([moved[0], moved[1]], egui::Stroke::new(1.0, mark));
            }
        }
        self.dialogs(ui.ctx(), kept, user, time);
    }

    /// Select: a click picks the annotation under it (the last drawn on
    /// top), a drag moves it, a double click edits it.
    fn select(
        &mut self,
        response: &egui::Response,
        place: &SheetPlace,
        list: &[SheetAnnotation],
        tolerance: f64,
        mm_of: &dyn Fn(egui::Pos2) -> [f64; 2],
        kept: &dyn Fn(&str) -> Option<Annotation>,
    ) {
        let under = |p: egui::Pos2| {
            let mm = mm_of(p);
            list.iter()
                .rev()
                .find(|a| annotation::hit(a, place, mm, tolerance))
                .map(|a| a.id.clone())
        };
        if response.drag_started()
            && let Some(p) = response.interact_pointer_pos()
        {
            // A corner of the table selected: resized.
            let mm = mm_of(p);
            let corner = self
                .selected
                .as_ref()
                .and_then(|id| list.iter().find(|a| &a.id == id))
                .filter(|a| place.shows(a))
                .and_then(SheetAnnotation::table_box)
                .and_then(|b| {
                    [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]]
                        .iter()
                        .position(|c| (c[0] - mm[0]).hypot(c[1] - mm[1]) <= 2.0 * tolerance)
                });
            let hit = under(p);
            if corner.is_some() {
                self.corner = corner;
                self.drag = Some([0.0, 0.0]);
            } else if hit.is_some() {
                // A leader: its text or its head alone when pressed on it;
                // a detail inset: its place when pressed on its mark.
                self.part = list
                    .iter()
                    .find(|a| Some(&a.id) == hit.as_ref())
                    .and_then(|a| {
                        leader_part(a, place, mm, tolerance)
                            .or_else(|| detail_part(a, place, mm, tolerance))
                    });
                self.selected = hit;
                self.corner = None;
                self.drag = Some([0.0, 0.0]);
            }
        }
        if let Some(d) = &mut self.drag {
            let delta = response.drag_delta();
            let k = (response.rect.width() / place.paper[0] as f32).max(1e-6);
            d[0] += (delta.x / k) as f64;
            d[1] += (delta.y / k) as f64;
        }
        let corner = if response.drag_stopped() {
            self.corner.take()
        } else {
            None
        };
        if response.drag_stopped()
            && let Some(d) = self.drag.take()
            && d[0].hypot(d[1]) > 0.2
            && let Some(id) = self.selected.clone()
            && let Some(a) = list.iter().find(|a| a.id == id)
        {
            if let Some((c, b)) = corner.zip(a.table_box()) {
                let r = resized(b, c, d);
                self.change(kept(&id), "resized", |k| {
                    for (x, at) in k.anchors.iter_mut().zip([[r[0], r[1]], [r[2], r[3]]]) {
                        if let Anchor::Paper { at: old, .. } = x {
                            *old = at;
                        }
                    }
                });
                return;
            }
            let part = self.part.take();
            if a.shape == Shape::Detail
                && part == Some(2)
                && let Ok(Detail {
                    target: Target::Structure(s),
                    ..
                }) = Detail::parse(&a.text)
            {
                self.error = Some(format!(
                    "it shows structure {s} and follows it: to show another place, choose \
                     \"the point picked\" in Edit…, then drag its mark"
                ));
                return;
            }
            let moved = match part {
                Some(k) => annotation::moved_point(a, place, d, k),
                None => annotation::moved(a, place, d),
            };
            match moved {
                Some(m) => self.change(kept(&id), "moved", |a| {
                    a.anchors = m.points.iter().filter_map(anchor).collect();
                }),
                None => self.error = Some("it cannot be placed there".into()),
            }
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.selected = under(p);
        }
        if response.double_clicked()
            && let Some(p) = response.interact_pointer_pos()
            && let Some(id) = under(p)
            && let Some(a) = list.iter().find(|a| a.id == id)
        {
            self.selected = Some(id.clone());
            self.dialog = Some(Dialog::Edit(id, a.text.clone(), a.text_size()));
        }
    }

    /// A point of `shape` placed at `mm`: the first of two kept, else the
    /// annotation made (a text, an arrow and a dimension ask their text
    /// first).
    pub(crate) fn place_point(
        &mut self,
        shape: Shape,
        place: &SheetPlace,
        mm: [f64; 2],
        user: &str,
        time: &dyn Fn() -> String,
    ) {
        if shape == Shape::Detail {
            self.place_detail(place, mm);
            return;
        }
        let point = match &self.first {
            // A leader's text on the paper, on the sheet holding its head.
            Some((first, _)) if shape == Shape::Leader => {
                place.point(annotation::Place::Paper, mm).map(|p| match p {
                    SheetPoint::Paper { route, at, .. } => SheetPoint::Paper {
                        route,
                        along: first.along(),
                        at,
                    },
                    other => other,
                })
            }
            // The second point in the first's place (the plan, the
            // profile or the paper).
            Some((first, _)) => place.point(first.place(), mm),
            // A table on the paper, wherever clicked.
            None if shape == Shape::Table => place.point(annotation::Place::Paper, mm),
            None => place.locate(mm),
        };
        let Some(point) = point else {
            self.error = Some("no plan on this sheet: the profile alone is drawn".into());
            return;
        };
        if shape == Shape::Leader
            && self.first.is_none()
            && point.place() == annotation::Place::Paper
        {
            self.error = Some(
                "a leader starts at the point it shows: click in the plan or the profile".into(),
            );
            return;
        }
        let points = match self.first.take() {
            None if shape.points() == 2 => {
                self.first = Some((point, mm));
                return;
            }
            None => vec![point],
            // A leader keeps its text first, its head second.
            Some((first, _)) if shape == Shape::Leader => vec![point, first],
            Some((first, _)) => vec![first, point],
        };
        let new = SheetAnnotation {
            id: String::new(),
            shape,
            points,
            text: String::new(),
            size: None,
        };
        match shape {
            Shape::Line | Shape::Cloud => self.add(new, user, time),
            Shape::Table => {
                // The first source offered chosen (the window shows them).
                let source = self
                    .sources
                    .first()
                    .map(|s| s.0.clone())
                    .unwrap_or_default();
                self.dialog = Some(Dialog::New(new, source, annotation::TABLE_TEXT_SIZE));
            }
            _ => {
                self.dialog = Some(Dialog::New(new, String::new(), annotation::TEXT_SIZE));
            }
        }
    }

    /// A detail inset's click at `mm`: its place in the sheet's plan (on a
    /// structure: that structure's), then its box's two corners on the
    /// paper of the sheet holding the place; then its window.
    fn place_detail(&mut self, place: &SheetPlace, mm: [f64; 2]) {
        let Some((first, _)) = self.first.clone() else {
            if place.place_at(mm) != annotation::Place::Plan {
                self.error =
                    Some("a detail starts at the place it shows: click in the sheet's plan".into());
                return;
            }
            self.snapped = self.nearest_structure(place, mm);
            // On a structure: its own station and offset.
            let at = match self
                .snapped
                .as_ref()
                .and_then(|id| place.structures.iter().find(|s| &s.0 == id))
            {
                Some((_, along, offset)) => Some(SheetPoint::Plan {
                    route: place.route.clone(),
                    along: *along,
                    offset: *offset,
                }),
                None => place.point(annotation::Place::Plan, mm),
            };
            self.first = at.map(|p| (p, mm));
            self.box_first = None;
            return;
        };
        let Some(c) = self.box_first else {
            self.box_first = Some(mm);
            return;
        };
        self.first = None;
        self.box_first = None;
        let paper = |at: [f64; 2]| SheetPoint::Paper {
            route: place.route.clone(),
            along: first.along(),
            at,
        };
        let target = match self.snapped.take() {
            Some(id) => Target::Structure(id),
            None => Target::Point,
        };
        let new = SheetAnnotation {
            id: String::new(),
            shape: Shape::Detail,
            points: vec![paper(c), paper(mm), first],
            text: String::new(),
            size: None,
        };
        self.dialog = Some(Dialog::New(
            new,
            Detail::new(target).key(),
            annotation::TEXT_SIZE,
        ));
    }

    /// Keeps `new` in the project: a new id, by `user` at `time`.
    fn add(&mut self, new: SheetAnnotation, user: &str, time: &dyn Fn() -> String) {
        let id = self.next_id(user);
        let kept = Annotation {
            id: id.clone(),
            kind: AnnotationKind::Sheet,
            tool: new.shape.key().to_owned(),
            anchors: new.points.iter().filter_map(anchor).collect(),
            text: new.text.trim_end().to_owned(),
            author: user.to_owned(),
            time: time(),
            last: None,
            size: new.size,
        };
        let place = match new.shape {
            Shape::Leader => match new.target_place() {
                Some(annotation::Place::Plan) => "to the plan",
                _ => "to the profile",
            },
            _ => new.place().map_or("", |p| p.words()),
        };
        let what = match new.shape {
            Shape::Detail => "plan detail inset on the sheets".to_owned(),
            _ => format!("{} {place} of the sheets", new.shape.name().to_lowercase()),
        };
        self.actions.push((what, kept.put()));
        self.selected = Some(id);
    }

    /// Changes annotation `kept` as `edit` says (`what` it was): its
    /// author and time stay.
    fn change(&mut self, kept: Option<Annotation>, what: &str, edit: impl FnOnce(&mut Annotation)) {
        let Some(mut a) = kept else {
            self.error = Some("that annotation is no longer in the project".into());
            return;
        };
        edit(&mut a);
        self.actions
            .push((format!("{what} sheet annotation {}", a.id), a.put()));
    }

    /// The structure of the sheet nearest `mm` in its plan, within
    /// [`SNAP_MM`] on the paper.
    fn nearest_structure(&self, place: &SheetPlace, mm: [f64; 2]) -> Option<String> {
        place
            .structures
            .iter()
            .filter_map(|(id, along, offset)| {
                let p = place.to_paper(&SheetPoint::Plan {
                    route: place.route.clone(),
                    along: *along,
                    offset: *offset,
                })?;
                Some(((p[0] - mm[0]).hypot(p[1] - mm[1]), id))
            })
            .filter(|(d, _)| *d <= SNAP_MM)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id.clone())
    }

    /// A free id for `user`'s next sheet annotation: `user-sheet-n`.
    fn next_id(&self, user: &str) -> String {
        let prefix = format!("{user}-sheet-");
        let taken = self
            .known
            .iter()
            .filter_map(|id| id.strip_prefix(&prefix)?.parse::<u64>().ok())
            .chain(self.actions.iter().filter_map(|(_, c)| match c {
                Command::Put { id, .. } => id.strip_prefix(&prefix)?.parse().ok(),
                _ => None,
            }))
            .max()
            .unwrap_or(0);
        format!("{prefix}{}", taken + 1)
    }

    /// The windows over the sheet: a new annotation's text, one edited.
    fn dialogs(
        &mut self,
        ctx: &egui::Context,
        kept: &dyn Fn(&str) -> Option<Annotation>,
        user: &str,
        time: &dyn Fn() -> String,
    ) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let (title, what, shape) = match dialog {
            Dialog::New(a, ..) => (
                format!("Add a {} on the sheets", a.shape.name().to_lowercase()),
                if a.shape == Shape::Table {
                    "The table on the paper: choose where its rows come from and its size, \
                     then add it."
                        .to_owned()
                } else if a.shape == Shape::Detail {
                    "The plan detail inset: a window of the true plan around its place at its \
                     own scale. Choose what it shows, its scale, label and turn, then add it."
                        .to_owned()
                } else {
                    format!(
                        "The {} {}: give its text and size, then add it.",
                        a.shape.name().to_lowercase(),
                        a.target_place().map_or("", |p| p.words())
                    )
                },
                a.shape,
            ),
            Dialog::Edit(id, ..) => (
                format!("Edit sheet annotation {id}"),
                "Change its text (a table: its source; a detail: what it shows, its scale, \
                 label and turn) or size; Delete takes it off the sheets (Undo brings it back)."
                    .to_owned(),
                kept(id)
                    .and_then(|a| drawn(&a))
                    .map_or(Shape::Text, |a| a.shape),
            ),
        };
        let editing = matches!(dialog, Dialog::Edit(..));
        let (text, size) = match dialog {
            Dialog::New(_, t, s) | Dialog::Edit(_, t, s) => (t, s),
        };
        let text_help = match shape {
            Shape::Text => "The text; a line break starts a new line.",
            Shape::Arrow => "Written at the arrow's tail (may be left empty).",
            Shape::Leader => {
                "Written on the paper; its line goes from the side facing the point it shows. A \
                 line break starts a new line."
            }
            Shape::Dimension => {
                "Written at its middle in place of the length measured (empty: the length)."
            }
            Shape::Table => {
                "Where its rows come from: a check report saved in Checks › Performed checks \
                 (its rows over the whole line, continued on the next sheets; said OUT OF DATE on \
                 the sheet when the line changed since it was saved), or the bill of materials \
                 or the heights of the structures each sheet holds (on every sheet)."
            }
            _ => "Not drawn for this shape.",
        };
        let needs_text = matches!(
            shape,
            Shape::Text | Shape::Table | Shape::Leader | Shape::Detail
        );
        let why_not = (needs_text && text.trim().is_empty()).then_some(if shape == Shape::Table {
            "Choose the table first"
        } else {
            "Type the text first"
        });
        let sources = &self.sources;
        let structures = &self.structures;
        let mut pressed = None;
        let mut delete = false;
        crate::menu::window(title)
            .id(egui::Id::new("sheet-annotation-window"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                crate::tool_ui::intro(
                    ui,
                    &what,
                    "Kept with the project and drawn on every output of the sheets (PDF, SVG, \
                     DXF, PNG) as in the preview; one undo step.",
                    GUIDE,
                );
                egui::Grid::new("sheet-annotation-fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        if shape == Shape::Detail {
                            detail_fields(ui, text, structures);
                        } else if shape == Shape::Table {
                            crate::tool_ui::label(ui, "Table", text_help);
                            let name = sources
                                .iter()
                                .find(|s| s.0 == *text)
                                .map_or_else(|| text.clone(), |s| s.1.clone());
                            egui::ComboBox::from_id_salt("sheet-table-source")
                                .selected_text(name)
                                .width(260.0)
                                .show_ui(ui, |ui| {
                                    for (key, name) in sources {
                                        ui.selectable_value(text, key.clone(), name);
                                    }
                                });
                        } else {
                            crate::tool_ui::label(ui, "Text", text_help);
                            ui.add(
                                egui::TextEdit::multiline(text)
                                    .desired_rows(2)
                                    .desired_width(260.0),
                            );
                        }
                        ui.end_row();
                        crate::tool_ui::label(
                            ui,
                            "Size (mm)",
                            if shape == Shape::Table {
                                "The height of its text on paper, 1 to 20 mm (2 mm by default); \
                                 each row 1.7 times as high."
                            } else if shape == Shape::Detail {
                                "The height of its title on paper, 1 to 20 mm (2.5 mm by \
                                 default); the title row 1.7 times as high."
                            } else {
                                "The text's height on paper, 1 to 20 mm (2.5 mm by default)."
                            },
                        );
                        ui.add(
                            egui::DragValue::new(size)
                                .range(ohl_session::annotations::SHEET_TEXT_SIZES)
                                .speed(0.1)
                                .fixed_decimals(1),
                        );
                        ui.end_row();
                    });
                if editing
                    && ui
                        .button("Delete")
                        .on_hover_text("Takes it off the sheets (Undo brings it back)")
                        .clicked()
                {
                    delete = true;
                }
                let action = if editing {
                    "Apply"
                } else {
                    match shape {
                        Shape::Text => "Add the text",
                        Shape::Leader => "Add the leader",
                        Shape::Arrow => "Add the arrow",
                        Shape::Table => "Add the table",
                        Shape::Detail => "Add the detail",
                        _ => "Add the dimension",
                    }
                };
                // Enter would end a line of the text: the action is clicked.
                pressed = crate::tool_ui::buttons(
                    ui,
                    action,
                    why_not.is_none(),
                    why_not,
                    crate::tool_ui::Keys::Escape,
                );
            });
        let (text, size) = (text.clone(), *size);
        let dialog = dialog.clone();
        if delete && let Dialog::Edit(id, ..) = &dialog {
            self.delete(id);
            self.selected = None;
            self.dialog = None;
            return;
        }
        match pressed {
            Some(crate::tool_ui::Pressed::Cancel) => self.dialog = None,
            Some(crate::tool_ui::Pressed::Action) => {
                self.dialog = None;
                let default = match shape {
                    Shape::Table => annotation::TABLE_TEXT_SIZE,
                    _ => annotation::TEXT_SIZE,
                };
                let size = ((size - default).abs() > 1e-9).then_some(size);
                // A detail inset showing a structure: its place where the
                // structure stands (the sheet holding it).
                let at = (shape == Shape::Detail)
                    .then(|| match Detail::parse(&text) {
                        Ok(Detail {
                            target: Target::Structure(id),
                            ..
                        }) => self.structures.iter().find(|s| s.0 == id).cloned(),
                        _ => None,
                    })
                    .flatten();
                match dialog {
                    Dialog::New(mut a, ..) => {
                        a.text = text;
                        a.size = size;
                        if let Some((_, along, offset)) = at {
                            for p in &mut a.points {
                                match p {
                                    SheetPoint::Plan {
                                        along: s,
                                        offset: o,
                                        ..
                                    } => (*s, *o) = (along, offset),
                                    SheetPoint::Paper { along: s, .. } => *s = along,
                                    SheetPoint::Profile { .. } => {}
                                }
                            }
                        }
                        self.add(a, user, time);
                    }
                    Dialog::Edit(id, ..) => self.change(kept(&id), "changed", |a| {
                        a.text = text.trim_end().to_owned();
                        a.size = size;
                        if let Some((_, along, offset)) = at {
                            for x in &mut a.anchors {
                                match x {
                                    Anchor::Plan {
                                        along: s,
                                        offset: o,
                                        ..
                                    } => (*s, *o) = (along, offset),
                                    Anchor::Paper { along: s, .. } => *s = along,
                                    _ => {}
                                }
                            }
                        }
                    }),
                }
            }
            None => {}
        }
    }

    /// The selected annotation in words with **Edit…** and **Delete**
    /// (under the tools; none selected: nothing).
    pub fn selected_row(&mut self, ui: &mut egui::Ui, list: &[SheetAnnotation]) {
        let Some(a) = self
            .selected
            .as_ref()
            .and_then(|id| list.iter().find(|a| &a.id == id))
        else {
            return;
        };
        let (id, text, size) = (a.id.clone(), a.text.clone(), a.text_size());
        ui.horizontal(|ui| {
            let words = format!(
                "Selected: {} {} {}{}",
                a.shape.name(),
                id,
                a.target_place().map_or("", |p| p.words()),
                match a.source() {
                    Some(source) => format!(" — {}", source.name()),
                    None if a.shape == Shape::Detail => match Detail::parse(&a.text) {
                        Ok(d) => format!(" — {}: {}, {}", d.name(), d.what(), d.scale_text()),
                        Err(e) => format!(" — its text does not read: {e}"),
                    },
                    None if a.text.is_empty() => String::new(),
                    None => format!(" — \"{}\"", a.text.lines().next().unwrap_or("")),
                }
            );
            ui.label(egui::RichText::new(words).small());
            if ui.small_button("Edit…").clicked() {
                self.dialog = Some(Dialog::Edit(id.clone(), text, size));
            }
            if ui
                .small_button("Delete")
                .on_hover_text("Takes it off the sheets (Undo brings it back); also the Delete key")
                .clicked()
            {
                self.delete(&id);
                self.selected = None;
            }
        });
    }

    /// A new annotation's window given `text` and its action pressed, as
    /// a click on it (tests); none open: nothing.
    #[cfg(test)]
    pub(crate) fn fill_window(&mut self, text: &str, user: &str, time: &dyn Fn() -> String) {
        if let Some(Dialog::New(mut a, ..)) = self.dialog.take() {
            a.text = text.to_owned();
            self.add(a, user, time);
        }
    }

    /// The Delete (or Backspace) key pressed: the annotation selected is
    /// deleted when the pointer is over the sheet (true: the key taken,
    /// not the views' selection's).
    pub fn delete_key(&mut self) -> bool {
        if !self.hovered || self.dialog.is_some() {
            return false;
        }
        match self.selected.take() {
            Some(id) => {
                self.delete(&id);
                true
            }
            None => false,
        }
    }

    /// Whether Escape is the tools' (the pointer over the sheet, a point,
    /// a selection or a window of theirs): the views' selection stays.
    pub fn takes_escape(&self) -> bool {
        self.hovered && (self.first.is_some() || self.selected.is_some()) || self.dialog.is_some()
    }

    /// Whether the tables' sources are wanted (a table's window open or
    /// the Table tool held): the window sets [`Self::sources`] then.
    pub fn wants_sources(&self) -> bool {
        self.tool == Some(Shape::Table)
            || self.dialog.as_ref().is_some_and(|d| match d {
                Dialog::New(a, ..) => a.shape == Shape::Table,
                Dialog::Edit(..) => true,
            })
    }

    /// The ids kept now (a new one takes the next free number).
    pub fn set_known(&mut self, list: &[SheetAnnotation]) {
        self.known = list.iter().map(|a| a.id.clone()).collect();
    }

    /// Deletes annotation `id`.
    fn delete(&mut self, id: &str) {
        self.actions.push((
            format!("deleted sheet annotation {id}"),
            ohl_session::annotations::delete(id),
        ));
    }
}

/// The point of leader `a` pressed at `mm` on `place` (`t` mm near):
/// 0 its text, 1 its head; none: its line (or not a leader).
fn leader_part(a: &SheetAnnotation, place: &SheetPlace, mm: [f64; 2], t: f64) -> Option<usize> {
    if a.shape != Shape::Leader {
        return None;
    }
    let p = place.paper_points(a)?;
    let b = annotation::text_box(a, p[0]);
    if mm[0] >= b[0] - t && mm[0] <= b[2] + t && mm[1] >= b[1] - t && mm[1] <= b[3] + t {
        Some(0)
    } else if (mm[0] - p[1][0]).hypot(mm[1] - p[1][1]) <= 2.0 * t {
        Some(1)
    } else {
        None
    }
}

/// The point of detail inset `a` pressed at `mm` on `place` (`t` mm
/// near): 2 its place's mark in the plan; none: its box (or not a
/// detail).
fn detail_part(a: &SheetAnnotation, place: &SheetPlace, mm: [f64; 2], t: f64) -> Option<usize> {
    if a.shape != Shape::Detail {
        return None;
    }
    let p = place.to_paper(a.points.get(2)?)?;
    ((p[0] - mm[0]).hypot(p[1] - mm[1]) <= 2.0 * t).then_some(2)
}

/// The fields of a detail inset's window over its text `text` (as kept:
/// [`Detail::key`]): what it shows (a structure of the sheet's
/// `structures` or the point picked), its scale, label and turn.
fn detail_fields(ui: &mut egui::Ui, text: &mut String, structures: &[(String, f64, f64)]) {
    let mut d = Detail::parse(text).unwrap_or_else(|_| Detail::new(Target::Point));
    crate::tool_ui::label(
        ui,
        "Shows",
        "A structure (the inset follows it: drawn where it stands now, on the sheet holding \
         it; NOT AVAILABLE on the sheet if it is deleted or renamed) or the point picked in the \
         plan (a crossing, too).",
    );
    egui::ComboBox::from_id_salt("sheet-detail-target")
        .selected_text(d.what())
        .width(260.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut d.target, Target::Point, "the point picked");
            for (id, ..) in structures {
                ui.selectable_value(
                    &mut d.target,
                    Target::Structure(id.clone()),
                    format!("structure {id}"),
                );
            }
        });
    ui.end_row();
    crate::tool_ui::label(
        ui,
        "Scale 1:",
        "The inset's own scale (1:500 by default): its window shows the true plan around the \
         place at this scale, cut at its frame. A larger scale (a smaller number) shows less \
         ground, larger.",
    );
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut d.scale)
                .range(ohl_drawing::detail::SCALES_ALLOWED)
                .speed(10.0)
                .max_decimals(0),
        );
        for s in ohl_drawing::detail::SCALES {
            if ui
                .selectable_label(
                    (d.scale - s).abs() < 1e-9,
                    format!("1:{}", ohl_drawing::template::format_number(s, "")),
                )
                .clicked()
            {
                d.scale = s;
            }
        }
    });
    ui.end_row();
    crate::tool_ui::label(
        ui,
        "Label",
        "Written in its title (Detail A) and beside its mark on the sheet's plan; may be left \
         empty.",
    );
    ui.add(egui::TextEdit::singleline(&mut d.label).desired_width(80.0));
    ui.end_row();
    crate::tool_ui::label(
        ui,
        "Turned",
        "As the sheet: turned as the sheet's true plan (the sheet's chord along the paper), \
         whether the sheet's plan is straightened or true — what lies right of the line on the \
         sheet lies right of it in the inset. North up: north at the top. A north arrow is \
         drawn either way.",
    );
    ui.horizontal(|ui| {
        ui.radio_value(&mut d.turned, Turned::Sheet, "as the sheet");
        ui.radio_value(&mut d.turned, Turned::North, "north up");
    });
    ui.end_row();
    *text = d.key();
}

/// Table box `b` (left, top, right, bottom, mm) with its corner `c` (0
/// top left, 1 top right, 2 bottom right, 3 bottom left) moved by `d`,
/// in order again.
fn resized(b: [f64; 4], c: usize, d: [f64; 2]) -> [f64; 4] {
    let mut b = b;
    match c {
        0 => (b[0], b[1]) = (b[0] + d[0], b[1] + d[1]),
        1 => (b[2], b[1]) = (b[2] + d[0], b[1] + d[1]),
        2 => (b[2], b[3]) = (b[2] + d[0], b[3] + d[1]),
        _ => (b[0], b[3]) = (b[0] + d[0], b[3] + d[1]),
    }
    [
        b[0].min(b[2]),
        b[1].min(b[3]),
        b[0].max(b[2]),
        b[1].max(b[3]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_drawing::annotation::{Panel, Place, ProfilePart};

    /// A sheet of route `main` from 100 to 350 m at 1:1000 / 1:200: the
    /// plan from 20 to 60 mm down (its axis at 40), the profile from 70 to
    /// 170 mm (200 m at its top).
    fn place() -> SheetPlace {
        SheetPlace {
            route: "main".into(),
            paper: [297.0, 210.0],
            from: 100.0,
            to: 350.0,
            last: false,
            left: 30.0,
            h: 1.0,
            plan: Some((
                Panel {
                    rect: [30.0, 20.0, 250.0, 40.0],
                },
                40.0,
                1.0,
            )),
            profile: (
                Panel {
                    rect: [30.0, 70.0, 250.0, 100.0],
                },
                vec![ProfilePart {
                    along: [100.0, 350.0],
                    top: 200.0,
                }],
                5.0,
            ),
            continued: Vec::new(),
            turn: None,
            structures: vec![("T2".into(), 200.0, 0.0)],
            followed: Vec::new(),
        }
    }

    fn put_of(c: &Command) -> Annotation {
        match c {
            Command::Put { value, .. } => serde_json::from_value(value.clone()).unwrap(),
            other => panic!("{other:?}"),
        }
    }

    /// Two clicks make a line in the place of the first (its second point
    /// there too, outside the panel); a cloud on the paper keeps the
    /// sheet's middle; a text asks its text first. The drawings read back
    /// what is put.
    #[test]
    fn clicks_make_the_shapes() {
        let mut a = Annotate::default();
        let now = || "2026-12-13T10:00:00Z".to_owned();
        a.place_point(Shape::Line, &place(), [50.0, 100.0], "tester", &now);
        assert!(a.actions.is_empty() && a.first.is_some());
        a.place_point(Shape::Line, &place(), [90.0, 190.0], "tester", &now);
        let (what, c) = a.actions.pop().unwrap();
        assert_eq!(what, "line in the profile of the sheets");
        let kept = put_of(&c);
        assert_eq!(kept.id, "tester-sheet-1");
        assert_eq!(kept.kind, AnnotationKind::Sheet);
        assert_eq!(
            kept.anchors[1],
            Anchor::Profile {
                route: "main".into(),
                along: 160.0,
                height: 176.0,
            }
        );
        let back = drawn(&kept).unwrap();
        assert_eq!(back.shape, Shape::Line);
        assert_eq!(back.place(), Some(Place::Profile));
        // A cloud on the paper: both corners on the sheet's middle.
        a.place_point(Shape::Cloud, &place(), [5.0, 5.0], "tester", &now);
        a.place_point(Shape::Cloud, &place(), [25.0, 15.0], "tester", &now);
        let kept = put_of(&a.actions.pop().unwrap().1);
        assert_eq!(kept.id, "tester-sheet-1", "the first is not kept yet");
        assert!(matches!(
            kept.anchors[1],
            Anchor::Paper {
                along: 225.0,
                at: [25.0, 15.0],
                ..
            }
        ));
        // A text asks its text: the window, nothing put yet.
        a.place_point(Shape::Text, &place(), [60.0, 40.0], "tester", &now);
        assert!(a.actions.is_empty());
        let Some(Dialog::New(new, ..)) = &a.dialog else {
            panic!("{:?}", a.dialog);
        };
        assert_eq!(new.place(), Some(Place::Plan));
        // The ids taken are skipped.
        a.set_known(std::slice::from_ref(&back));
        assert_eq!(a.next_id("tester"), "tester-sheet-2");
    }

    /// A table: its corners on the paper wherever clicked (here in the
    /// profile panel), its window with the first source offered; a corner
    /// dragged resizes it (in order again when dragged past the other).
    #[test]
    fn tables_are_placed_on_the_paper_and_resized() {
        let mut a = Annotate {
            sources: vec![("bom".into(), "Bill".into())],
            ..Default::default()
        };
        let now = || "t".to_owned();
        a.place_point(Shape::Table, &place(), [50.0, 100.0], "ana", &now);
        a.place_point(Shape::Table, &place(), [150.0, 160.0], "ana", &now);
        let Some(Dialog::New(new, source, size)) = &a.dialog else {
            panic!("{:?}", a.dialog);
        };
        assert_eq!(
            (source.as_str(), *size),
            ("bom", annotation::TABLE_TEXT_SIZE)
        );
        assert_eq!(new.place(), Some(Place::Paper));
        assert_eq!(new.table_box(), Some([50.0, 100.0, 150.0, 160.0]));
        assert!(a.wants_sources());
        a.fill_window("bom", "ana", &now);
        let kept = put_of(&a.actions.pop().unwrap().1);
        assert_eq!((kept.tool.as_str(), kept.text.as_str()), ("table", "bom"));
        let b = [50.0, 100.0, 150.0, 160.0];
        assert_eq!(resized(b, 2, [10.0, -5.0]), [50.0, 100.0, 160.0, 155.0]);
        assert_eq!(resized(b, 0, [120.0, 0.0]), [150.0, 100.0, 170.0, 160.0]);
    }

    /// A leader: its first click the point it shows (a click on the paper
    /// first is refused, said), its second its text on the paper of the
    /// sheet holding that point; kept text first, head second. Pressed on
    /// its text or its head, that point alone is dragged.
    #[test]
    fn a_leader_is_placed_point_first() {
        let mut a = Annotate::default();
        let now = || "t".to_owned();
        a.place_point(Shape::Leader, &place(), [5.0, 5.0], "ana", &now);
        assert!(a.first.is_none());
        assert!(a.error.as_deref().unwrap().contains("plan or the profile"));
        a.error = None;
        a.place_point(Shape::Leader, &place(), [130.0, 120.0], "ana", &now);
        assert!(a.first.is_some());
        a.place_point(Shape::Leader, &place(), [200.0, 190.0], "ana", &now);
        let Some(Dialog::New(new, ..)) = &a.dialog else {
            panic!("{:?}", a.dialog);
        };
        assert_eq!(new.place(), Some(Place::Paper));
        assert_eq!(new.target_place(), Some(Place::Profile));
        assert_eq!(
            new.points[0],
            SheetPoint::Paper {
                route: "main".into(),
                along: 200.0,
                at: [200.0, 190.0],
            }
        );
        a.fill_window("Joint", "ana", &now);
        let (what, c) = a.actions.pop().unwrap();
        assert_eq!(what, "leader to the profile of the sheets");
        let shown = drawn(&put_of(&c)).unwrap();
        assert_eq!(shown.shape, Shape::Leader);
        assert_eq!(leader_part(&shown, &place(), [201.0, 189.0], 0.5), Some(0));
        assert_eq!(leader_part(&shown, &place(), [130.0, 120.0], 0.5), Some(1));
        assert_eq!(leader_part(&shown, &place(), [165.0, 155.0], 0.5), None);
    }

    /// A detail inset: its first click in the plan (on the paper refused,
    /// said; near structure T2 at 200 m: that structure), then its box's
    /// corners on the paper of the sheet holding T2, then its window with
    /// what it shows; kept with its text; dragged by its box, its place
    /// stays; pressed on its mark, the place alone (a point's).
    #[test]
    fn a_detail_is_placed_at_its_place_then_its_box() {
        let mut a = Annotate::default();
        let now = || "t".to_owned();
        a.place_point(Shape::Detail, &place(), [5.0, 5.0], "ana", &now);
        assert!(a.first.is_none());
        assert!(a.error.as_deref().unwrap().contains("sheet's plan"));
        a.error = None;
        // T2 at 200 m on the axis: x = 30 + 100, y = 40; clicked 2 mm off.
        a.place_point(Shape::Detail, &place(), [131.0, 41.5], "ana", &now);
        a.place_point(Shape::Detail, &place(), [200.0, 100.0], "ana", &now);
        assert!(a.dialog.is_none());
        a.place_point(Shape::Detail, &place(), [280.0, 160.0], "ana", &now);
        let Some(Dialog::New(new, text, _)) = &a.dialog else {
            panic!("{:?}", a.dialog);
        };
        assert_eq!(text, "at=structure:T2;scale=500");
        assert_eq!(new.table_box(), Some([200.0, 100.0, 280.0, 160.0]));
        assert_eq!(
            new.points[2],
            SheetPoint::Plan {
                route: "main".into(),
                along: 200.0,
                offset: 0.0,
            }
        );
        assert_eq!(new.points[0].along(), 200.0);
        a.fill_window("at=structure:T2;scale=200;label=A", "ana", &now);
        let (what, c) = a.actions.pop().unwrap();
        assert_eq!(what, "plan detail inset on the sheets");
        let shown = drawn(&put_of(&c)).unwrap();
        assert_eq!(shown.shape, Shape::Detail);
        // Its box moved, its place kept.
        let m = annotation::moved(&shown, &place(), [10.0, 5.0]).unwrap();
        assert_eq!(m.table_box(), Some([210.0, 105.0, 290.0, 165.0]));
        assert_eq!(m.points[2], shown.points[2]);
        // Pressed on its mark: the place; elsewhere in its box: the box.
        assert_eq!(detail_part(&shown, &place(), [130.5, 40.0], 0.5), Some(2));
        assert_eq!(detail_part(&shown, &place(), [240.0, 130.0], 0.5), None);
        let p = annotation::moved_point(&shown, &place(), [0.0, 4.0], 2).unwrap();
        assert_eq!(
            p.points[2],
            SheetPoint::Plan {
                route: "main".into(),
                along: 200.0,
                offset: 4.0,
            }
        );
        // A point clicked away from the structures: the point picked.
        a.place_point(Shape::Detail, &place(), [100.0, 30.0], "ana", &now);
        a.place_point(Shape::Detail, &place(), [10.0, 100.0], "ana", &now);
        a.place_point(Shape::Detail, &place(), [60.0, 140.0], "ana", &now);
        let Some(Dialog::New(new, text, _)) = &a.dialog else {
            panic!("{:?}", a.dialog);
        };
        assert_eq!(text, "at=point;scale=500");
        assert_eq!(new.points[2].along(), 170.0);
    }

    /// Moved and changed: the kept annotation with its new points or
    /// text, its author and time kept; one gone is said; deleted: one
    /// command.
    #[test]
    fn changes_keep_the_author() {
        let mut a = Annotate::default();
        let now = || "t0".to_owned();
        a.place_point(Shape::Text, &place(), [60.0, 100.0], "ana", &now);
        let Some(Dialog::New(mut new, ..)) = a.dialog.take() else {
            panic!("no window");
        };
        new.text = "Look here".into();
        a.add(new, "ana", &now);
        let kept = put_of(&a.actions.pop().unwrap().1);
        let shown = drawn(&kept).unwrap();
        let m = annotation::moved(&shown, &place(), [0.0, -10.0]).unwrap();
        a.change(Some(kept.clone()), "moved", |x| {
            x.anchors = m.points.iter().filter_map(anchor).collect();
        });
        let (what, c) = a.actions.pop().unwrap();
        assert_eq!(what, format!("moved sheet annotation {}", kept.id));
        let moved = put_of(&c);
        assert_eq!((moved.author.as_str(), moved.time.as_str()), ("ana", "t0"));
        let Anchor::Profile { height, .. } = moved.anchors[0] else {
            panic!("{:?}", moved.anchors);
        };
        // 30 mm under the top (194 m), 10 mm up at 5 mm/m: 196 m.
        assert!((height - 196.0).abs() < 1e-9, "{height}");
        a.change(None, "changed", |_| {});
        assert!(a.actions.is_empty() && a.error.is_some());
        a.delete(&kept.id);
        assert!(matches!(
            a.actions.pop().unwrap().1,
            Command::Delete {
                kind: ohl_session::Kind::Annotation,
                ..
            }
        ));
    }
}
