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

use eframe::egui;
use ohl_drawing::annotation::{self, Shape, SheetAnnotation, SheetPlace, SheetPoint};
use ohl_session::Command;
use ohl_session::annotations::{Anchor, Annotation, AnnotationKind};

use crate::model::Model;

/// The section of the manual the tools' and windows' User guide buttons
/// open.
pub const GUIDE: (&str, &str) = ("user-guide/profile-sheets", "annotations-on-a-sheet");

/// How near a click must be to pick an annotation, px on screen.
const PICK_PX: f32 = 6.0;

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

/// A stamp that changes with the project's annotations (the preview is
/// drawn again then).
pub fn stamp(model: &Model) -> u64 {
    model.session().map_or(0, |s| s.annotations_stamp())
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
                "Lines, arrows, clouds, dimensions and texts drawn by hand on the sheets, kept \
                 with the project. Where the first click falls decides where the annotation \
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
                    Shape::Arrow => "Click the arrow's tail (where its text goes), then its head",
                    Shape::Line => "Click the line's two ends",
                    Shape::Dimension => {
                        "Click its two ends: it writes the length between them (in the profile \
                         the height when it stands upright), or the text you give"
                    }
                    Shape::Cloud => "Click two opposite corners of what it encloses",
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
        if self.dialog.is_none()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            if self.first.is_some() {
                self.first = None;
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
            if let Some(b) = hover {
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
                .map(|p| screen([p[0] + d[0], p[1] + d[1]]))
                .collect();
            let bounds = match a.shape {
                Shape::Text => {
                    let b = annotation::text_box(a, [points[0][0] + d[0], points[0][1] + d[1]]);
                    egui::Rect::from_two_pos(screen([b[0], b[1]]), screen([b[2], b[3]]))
                }
                _ => egui::Rect::from_two_pos(moved[0], moved[moved.len() - 1]),
            };
            painter.rect_stroke(
                bounds.expand(3.0),
                2.0,
                egui::Stroke::new(1.5, mark),
                egui::StrokeKind::Outside,
            );
            if a.shape != Shape::Text && a.shape != Shape::Cloud {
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
            let hit = under(p);
            if hit.is_some() {
                self.selected = hit;
                self.drag = Some([0.0, 0.0]);
            }
        }
        if let Some(d) = &mut self.drag {
            let delta = response.drag_delta();
            let k = (response.rect.width() / place.paper[0] as f32).max(1e-6);
            d[0] += (delta.x / k) as f64;
            d[1] += (delta.y / k) as f64;
        }
        if response.drag_stopped()
            && let Some(d) = self.drag.take()
            && d[0].hypot(d[1]) > 0.2
            && let Some(id) = self.selected.clone()
            && let Some(a) = list.iter().find(|a| a.id == id)
        {
            match annotation::moved(a, place, d) {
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
        let point = match &self.first {
            // The second point in the first's place (the plan, the
            // profile or the paper).
            Some((first, _)) => place.point(first.place(), mm),
            None => place.locate(mm),
        };
        let Some(point) = point else {
            self.error = Some("no plan on this sheet: the profile alone is drawn".into());
            return;
        };
        let points = match self.first.take() {
            None if shape.points() == 2 => {
                self.first = Some((point, mm));
                return;
            }
            None => vec![point],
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
            _ => {
                self.dialog = Some(Dialog::New(new, String::new(), annotation::TEXT_SIZE));
            }
        }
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
        let place = new.place().map_or("", |p| p.words());
        self.actions.push((
            format!("{} {place} of the sheets", new.shape.name().to_lowercase()),
            kept.put(),
        ));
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
                format!(
                    "The {} {}: give its text and size, then add it.",
                    a.shape.name().to_lowercase(),
                    a.place().map_or("", |p| p.words())
                ),
                a.shape,
            ),
            Dialog::Edit(id, ..) => (
                format!("Edit sheet annotation {id}"),
                "Change its text or size; Delete takes it off the sheets (Undo brings it back)."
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
            Shape::Dimension => {
                "Written at its middle in place of the length measured (empty: the length)."
            }
            _ => "Not drawn for this shape.",
        };
        let needs_text = shape == Shape::Text;
        let why_not = (needs_text && text.trim().is_empty()).then_some("Type the text first");
        let mut pressed = None;
        let mut delete = false;
        egui::Window::new(title)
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
                        crate::tool_ui::label(ui, "Text", text_help);
                        ui.add(
                            egui::TextEdit::multiline(text)
                                .desired_rows(2)
                                .desired_width(260.0),
                        );
                        ui.end_row();
                        crate::tool_ui::label(
                            ui,
                            "Size (mm)",
                            "The text's height on paper, 1 to 20 mm (2.5 mm by default).",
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
                        Shape::Arrow => "Add the arrow",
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
                let size = ((size - annotation::TEXT_SIZE).abs() > 1e-9).then_some(size);
                match dialog {
                    Dialog::New(mut a, ..) => {
                        a.text = text;
                        a.size = size;
                        self.add(a, user, time);
                    }
                    Dialog::Edit(id, ..) => self.change(kept(&id), "changed", |a| {
                        a.text = text.trim_end().to_owned();
                        a.size = size;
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
                a.place().map_or("", |p| p.words()),
                if a.text.is_empty() {
                    String::new()
                } else {
                    format!(" — \"{}\"", a.text.lines().next().unwrap_or(""))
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
