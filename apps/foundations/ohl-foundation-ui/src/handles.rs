// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A size of the foundation dragged in the 3D view or in the Section, or
//! typed there where it stands ([`crate::measures`]); in the Section the
//! undersides of the ground's layers too ([`crate::undersides`]). Each only on
//! the page of its file, Measures or Ground layers: elsewhere a drag turns the
//! view and changes nothing. What is dragged is written into the text as if it were typed in its field, one step
//! to undo for the whole drag.

use eframe::egui;
use egui::{Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, Stroke, pos2, vec2};
use ohl_render::Camera;
use ohl_ui::messages::error_label;
use ohl_ui::tool_window;

use crate::forms;
use crate::lie::{Lie, lowest};
use crate::measures::{Mark, Measure, Under, measures};
use crate::of_line::OfLine;
use crate::pages::Page;
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Kept, Picked, bare};
use crate::section::{Cut, Sheet, in_cut};

/// Its section of the user guide.
pub const HANDLES_GUIDE: (&str, &str) = ("user-guide/foundations-app", "drag-a-size");

/// That of the undersides of layers.
pub const DEPTHS_GUIDE: (&str, &str) = ("user-guide/foundations-app", "drag-a-layers-underside");

/// How near the pointer has to be, px.
const REACH: f32 = 9.0;
/// Half as wide as a handle is drawn, px.
const HALF: f32 = 4.0;
/// Its colour, on light and on dark.
const HANDLE: Color32 = Color32::from_rgb(255, 165, 30);

const STEPS_HELP: &str = "Squares in the 3D view and in the Section mark the sizes that can be \
     dragged: those of the foot nearest to the pointer, the other feet follow. A drag goes in these \
     steps (0: to the mm; a lean in whole degrees). Hold Alt to go without them, Escape takes the drag back. A \
     click on a square opens a field for the exact value. It changes the drawing and the file as a \
     value typed below does, and nothing is calculated before Run.";

const DEPTHS_HELP: &str = "In the Section, squares mark the undersides of the layers: each can be \
     dragged up or down, with boreholes at each borehole in the cut. The depth itself lies on these \
     steps (0: to the mm). Hold Alt to go without them, Escape takes the drag back. A click on a \
     square opens a field for the exact value. A depth from a test, a report or records that is \
     dragged is marked: to be confirmed. The same steps hold for the sizes on the page Measures and \
     for places clicked.";

/// Where sizes are dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum View {
    Space,
    /// The Section, as it was drawn when the drag began.
    Section(Sheet),
}

impl View {
    fn is(self, other: Self) -> bool {
        matches!(self, Self::Space) == matches!(other, Self::Space)
    }
}

/// A drawing sizes are dragged on.
pub(crate) trait Paper {
    /// Where a point is on the screen (none: not seen).
    fn place(&self, p: [f64; 3]) -> Option<Pos2>;
    /// How far the face of `m` has gone the way it grows to be under `at`, m
    /// (none: it goes away from the eye, nothing is seen of it).
    fn pull(&self, m: &Measure, at: Pos2) -> Option<f64>;
}

/// The 3D view.
struct Space<'a> {
    camera: &'a Camera,
    rect: Rect,
}

impl Space<'_> {
    fn size(&self) -> [f64; 2] {
        [self.rect.width(), self.rect.height()].map(f64::from)
    }

    /// From the eye through the place `at`: the eye and the way, 1 long.
    fn ray(&self, at: Pos2) -> Option<([f64; 3], [f64; 3])> {
        let at = [at.x - self.rect.min.x, at.y - self.rect.min.y].map(f64::from);
        self.camera.ray(at, self.size())
    }
}

impl Paper for Space<'_> {
    #[allow(clippy::cast_possible_truncation)]
    fn place(&self, p: [f64; 3]) -> Option<Pos2> {
        let ([x, y], _) = self.camera.project(p, self.size())?;
        let at = self.rect.min + vec2(x as f32, y as f32);
        self.rect.contains(at).then_some(at)
    }

    fn pull(&self, m: &Measure, at: Pos2) -> Option<f64> {
        /// The way and the look at it less than some 10 degrees apart.
        const TOO_STEEP: f64 = 0.03;
        let (eye, look) = self.ray(at)?;
        let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
        let off = [0, 1, 2].map(|i| m.at[i] - eye[i]);
        let along = dot(m.out, look);
        // (Where the two lines are nearest to each other.)
        let apart = 1.0 - along * along;
        (apart > TOO_STEEP).then(|| (along * dot(look, off) - dot(m.out, off)) / apart)
    }
}

/// A size being dragged.
struct Drag {
    from: Measure,
    /// Where on its way it was taken hold of, m.
    start: f64,
    view: View,
    /// What stood there.
    had: String,
    /// What could not be before.
    known: Vec<String>,
    /// The value last asked for by the pointer.
    asked: Option<f64>,
    /// The last value that can be.
    good: f64,
    /// Why it goes no further.
    why: Option<String>,
}

impl Drag {
    /// The changes of one drag are one step.
    fn field(&self) -> String {
        format!("drag {}", self.from.way)
    }
}

/// A size typed where it stands.
struct Exact {
    of: Measure,
    view: View,
    had: String,
    text: String,
    why: Option<String>,
    fresh: bool,
}

/// What the drawings keep of it.
#[derive(Default)]
pub(crate) struct Handles {
    drag: Option<Drag>,
    exact: Option<Exact>,
    /// Escape took the drag back, the button is still down.
    given_up: bool,
    /// Those whose handles are shown in the 3D view: a foot and a beam.
    near: [Option<Under>; 2],
    /// Where the last ones were drawn: in the 3D view, in the Section.
    shown: [Vec<(String, Pos2)>; 2],
}

impl Handles {
    /// Where the Section stays while a size is dragged in it.
    pub fn sheet(&self) -> Option<Sheet> {
        match self.drag.as_ref()?.view {
            View::Section(s) => Some(s),
            View::Space => None,
        }
    }
}

/// The steps of `m` where lengths go in those of `cm`: whole degrees of a
/// lean; 0: as fine as it is written.
fn step_of(m: &Measure, cm: f64) -> f64 {
    match (m.is_angle(), cm > 0.0) {
        (true, true) => 1_f64.to_radians(),
        (true, false) => 0.1_f64.to_radians(),
        (false, true) => cm / 100.0,
        (false, false) => 0.001,
    }
}

/// `value` in steps of `cm`; never nothing where it has to be something.
pub(crate) fn stepped(m: &Measure, value: f64, cm: f64) -> f64 {
    let step = step_of(m, cm);
    let least = if m.is_angle() || m.way.ends_with(".above_ground") {
        0.0
    } else {
        step
    };
    ((value / step).round() * step).max(least)
}

/// What stands at `m` in the file, in words.
fn says<T: Kept>(p: &Picked<T>, m: &Measure) -> String {
    let kind = forms::field(T::FORM, &m.way).map(|f| f.kind);
    let value = p.value(&m.way).and_then(bare);
    match (value, kind) {
        (Some(v), Some(kind)) => forms::shown(kind, v),
        _ if m.is_angle() => "0 deg".to_owned(),
        _ => "0 m".to_owned(),
    }
}

/// What cannot be, in words.
pub(crate) fn wrong<T: Kept>(p: &Picked<T>) -> Vec<String> {
    p.looked.problems.iter().map(|w| w.text.clone()).collect()
}

/// Writes `value` at `m`, with its `mark` where it gets one; `field`: the
/// changes it is one step with. What cannot be now and is not `known`.
pub(crate) fn write<T: Kept>(
    p: &mut Picked<T>,
    m: &Measure,
    value: toml_edit::Value,
    mark: Option<&Mark>,
    field: &str,
    known: &[String],
) -> Result<(), String> {
    p.editing.unread.remove(&m.way);
    p.doc.edit(&m.name, Some(field), |d| {
        T::change(d, |d| {
            crate::tree::set(d, &m.way, value)?;
            mark.map_or(Ok(()), |mark| mark.on(d, &m.way))
        })
    })?;
    p.follow();
    match wrong(p).into_iter().find(|w| !known.contains(w)) {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

/// Those of `all` with a place on `paper` that can be dragged there, one for
/// each measure.
fn placed(all: Vec<Measure>, paper: &dyn Paper) -> Vec<(Measure, Pos2)> {
    let mut out: Vec<(Measure, Pos2)> = Vec::new();
    for m in all {
        let Some(at) = paper.place(m.at).filter(|at| paper.pull(&m, *at).is_some()) else {
            continue;
        };
        if !out.iter().any(|(o, _)| o.same(&m)) {
            out.push((m, at));
        }
    }
    out
}

/// `lines` beside the place `at` of the drawing in `room`: the first large,
/// those with a colour of their own small.
pub(crate) fn words_beside(
    ui: &egui::Ui,
    room: Rect,
    at: Pos2,
    lines: &[(String, Option<Color32>)],
) {
    let painter = ui.painter_at(room);
    let ink = ui.visuals().text_color();
    let texts: Vec<_> = (lines.iter())
        .map(|(t, colour)| {
            let size = if colour.is_some() { 12.0 } else { 14.0 };
            let font = FontId::proportional(size);
            painter.layout(t.clone(), font, colour.unwrap_or(ink), 280.0)
        })
        .collect();
    let wide = texts.iter().map(|t| t.size().x).fold(0.0, f32::max);
    let high: f32 = texts.iter().map(|t| t.size().y).sum();
    let place = Align2::LEFT_BOTTOM.anchor_size(at + vec2(14.0, -14.0), vec2(wide, high));
    // (Kept within the drawing.)
    let room = room.shrink(8.0);
    let more = vec2(
        (room.right() - place.right()).min(0.0),
        (room.top() - place.top()).max(0.0),
    );
    let place = place.translate(more);
    let v = ui.visuals();
    painter.rect_filled(place.expand(5.0), 3.0, v.window_fill);
    let round = v.window_stroke;
    painter.rect_stroke(place.expand(5.0), 3.0, round, egui::StrokeKind::Outside);
    let mut y = place.top();
    for t in texts {
        let next = y + t.size().y;
        painter.galley(pos2(place.left(), y), t, ink);
        y = next;
    }
}

/// A drawing with what can be dragged on it.
struct On<'a> {
    r: &'a egui::Response,
    paper: &'a dyn Paper,
    all: &'a [(Measure, Pos2)],
    view: View,
    /// The button is down.
    down: bool,
    /// The steps set, cm.
    cm: f64,
}

impl On<'_> {
    /// Whether the pointer is theirs, and whether something of `p` was taken
    /// hold of or written now.
    fn drag<T: Kept>(&self, h: &mut Handles, p: &mut Picked<T>, ui: &mut egui::Ui) -> (bool, bool) {
        let Self { r, paper, .. } = *self;
        let mut begun = false;
        let here = |v: View| v.is(self.view);
        if h.drag.as_ref().is_some_and(|d| here(d.view)) {
            self.go_on(h, p, ui);
        }
        let reach = |at: Pos2| {
            (self.all.iter())
                .map(|(m, p)| (m, p.distance(at)))
                .filter(|(_, far)| *far <= REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(m, _)| m)
        };
        let idle = h.drag.is_none() && !h.given_up;
        let hovered = (r.hover_pos().filter(|_| idle)).and_then(reach);
        if idle && r.drag_started_by(egui::PointerButton::Primary) {
            let press = ui.input(|i| i.pointer.press_origin());
            let taken = press.and_then(|at| Some((reach(at)?, at)));
            if let Some((m, start)) = taken.and_then(|(m, at)| Some((m, paper.pull(m, at)?))) {
                // (What was typed before is a step of its own, and its field
                // follows the drag: a drag is no click that would leave it.)
                p.doc.end();
                p.editing.leave();
                ui.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                begun = true;
                h.exact = None;
                h.drag = Some(Drag {
                    from: m.clone(),
                    start,
                    view: self.view,
                    had: says(p, m),
                    known: wrong(p),
                    asked: None,
                    good: m.value,
                    why: None,
                });
                self.go_on(h, p, ui);
            }
        } else if idle
            && r.clicked()
            && let Some(m) = r.interact_pointer_pos().and_then(reach)
        {
            let had = says(p, m);
            h.exact = Some(Exact {
                of: m.clone(),
                view: self.view,
                text: had.clone(),
                had,
                why: None,
                fresh: true,
            });
        }
        self.paint(h, p, ui, hovered);
        if h.exact.as_ref().is_some_and(|e| here(e.view)) {
            begun |= self.exact_ui(h, p, ui);
        }
        let mine = hovered.is_some() || h.drag.is_some() || h.given_up;
        (mine, begun)
    }

    fn go_on<T: Kept>(&self, h: &mut Handles, p: &mut Picked<T>, ui: &mut egui::Ui) {
        let Some(d) = &mut h.drag else {
            return;
        };
        let field = d.field();
        ui.ctx().request_repaint();
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            p.doc.give_up(&field);
            p.follow();
            h.drag = None;
            h.given_up = self.down;
            return;
        }
        let at = self.r.interact_pointer_pos();
        let pulled = at.and_then(|at| self.paper.pull(&d.from, at));
        if let Some(by) = pulled {
            let free = ui.input(|i| i.modifiers.alt);
            let cm = if free { 0.0 } else { self.cm };
            let value = stepped(&d.from, d.from.moved(by - d.start), cm);
            let kind = forms::field(T::FORM, &d.from.way).map(|f| f.kind);
            let text = |v: f64| forms::typed_as(kind?, v, &d.had);
            let unmoved = d.asked.is_none() && (value - d.from.value).abs() < 1e-9;
            if d.asked != Some(value) && !unmoved {
                d.asked = Some(value);
                let mut put = |v: f64| match text(v) {
                    Some(t) => {
                        // (Drawn back to where it was: as if it had not been.)
                        let mark = (v - d.from.value).abs() > 1e-9;
                        let mark = d.from.mark.as_ref().filter(|_| mark);
                        write(p, &d.from, t.into(), mark, &field, &d.known)
                    }
                    None => Ok(()),
                };
                d.why = put(value).err();
                if d.why.is_none() {
                    d.good = value;
                } else {
                    // As far as it can go: halfway between what can be and
                    // what cannot, again and again, down to one step.
                    let step = step_of(&d.from, cm);
                    let (mut can, mut cannot) = (d.good, value);
                    while (cannot - can).abs() > 1.5 * step {
                        let half = ((can + cannot) / 2.0 / step).round() * step;
                        if put(half).is_ok() {
                            can = half;
                        } else {
                            cannot = half;
                        }
                    }
                    d.good = can;
                    let _ = put(can);
                }
            }
        }
        if !self.down {
            p.doc.end();
            h.drag = None;
        }
    }

    fn paint<T: Kept>(&self, h: &Handles, p: &Picked<T>, ui: &egui::Ui, hovered: Option<&Measure>) {
        let Self { r, paper, .. } = *self;
        let painter = ui.painter_at(r.rect);
        let drag = h.drag.as_ref().filter(|d| d.view.is(self.view));
        let edge = Stroke::new(1.0, Color32::from_black_alpha(200));
        for (m, at) in self.all {
            let held = drag.is_some_and(|d| d.from.same(m));
            let on = held || hovered.is_some_and(|o| o.same(m));
            if drag.is_some() && !held {
                continue;
            }
            // The way it goes.
            let ahead = [0, 1, 2].map(|i| m.at[i] + 0.05 * m.out[i]);
            if let Some(to) = paper.place(ahead).filter(|to| to.distance(*at) > 0.1) {
                let way = (to - *at).normalized() * if on { 16.0 } else { 9.0 };
                let line = [*at - way, *at + way];
                painter.line_segment(line, Stroke::new(3.5, Color32::from_black_alpha(120)));
                painter.line_segment(line, Stroke::new(1.5, HANDLE));
            }
            let half = if on { HALF + 1.5 } else { HALF };
            let square = Rect::from_center_size(*at, vec2(half, half) * 2.0);
            painter.rect_filled(square, 1.0, HANDLE);
            painter.rect_stroke(square, 1.0, edge, egui::StrokeKind::Outside);
            if !on {
                continue;
            }
            ui.ctx().set_cursor_icon(match held {
                true => egui::CursorIcon::Grabbing,
                false => egui::CursorIcon::Grab,
            });
            let mut lines = vec![(format!("{}: {}", m.name, says(p, m)), None)];
            match drag.and_then(|d| d.why.as_ref()) {
                Some(why) => {
                    let words = format!("No further: {why}");
                    lines.push((words, Some(ui.visuals().error_fg_color)));
                }
                None if !held => {
                    let weak = ui.visuals().weak_text_color();
                    lines.push(("Drag it, or click to type it".to_owned(), Some(weak)));
                }
                None => {
                    // (Only what is dragged: typed, it is what somebody says.)
                    // (Of before the drag: marked now, it needs no other one.)
                    let moved = drag.filter(|d| (d.good - d.from.value).abs() > 1e-9);
                    if let Some(mark) = moved.and_then(|d| d.from.mark.as_ref()) {
                        lines.push((mark.words(), Some(ui.visuals().warn_fg_color)));
                    }
                }
            }
            words_beside(ui, r.rect, *at, &lines);
        }
    }

    /// The field at a size that was clicked: whether it was written.
    fn exact_ui<T: Kept>(&self, h: &mut Handles, p: &mut Picked<T>, ui: &egui::Ui) -> bool {
        let Some(e) = &mut h.exact else {
            return false;
        };
        let at = self.all.iter().find(|(m, _)| m.same(&e.of)).map(|a| a.1);
        let Some(at) = at else {
            h.exact = None;
            return false;
        };
        let id = egui::Id::new("foundation-exact-size");
        let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        let left = egui::Area::new(id)
            .fixed_pos(at + vec2(14.0, 6.0))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(280.0);
                    let left = ui.horizontal(|ui| {
                        ui.label(&*e.of.name);
                        let field = id.with("field");
                        let edit = egui::TextEdit::singleline(&mut e.text)
                            .id(field)
                            .desired_width(90.0);
                        let mut out = edit.show(ui);
                        let r = &out.response;
                        let label = format!("{}, exact", e.of.name);
                        let text = e.text.clone();
                        r.widget_info(|| {
                            let kind = egui::WidgetType::TextEdit;
                            let mut i = egui::WidgetInfo::labeled(kind, true, &label);
                            i.current_text_value = Some(text.clone());
                            i
                        });
                        if e.fresh {
                            e.fresh = false;
                            r.request_focus();
                            // (Typed over at once.)
                            let all = egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(e.text.chars().count()),
                            );
                            out.state.cursor.set_char_range(Some(all));
                            out.state.store(ui.ctx(), field);
                            return false;
                        }
                        if r.changed() {
                            e.why = None;
                        }
                        r.lost_focus()
                    });
                    ui.weak("Enter: written, Escape: left as it was");
                    if let Some(why) = &e.why {
                        error_label(ui, why);
                    }
                    left.inner
                })
            })
            .inner
            .inner;
        if !left {
            return false;
        }
        if escape || !enter {
            h.exact = None;
            return false;
        }
        let kind = forms::field(T::FORM, &e.of.way).map(|f| f.kind);
        let Some(kind) = kind else {
            return false;
        };
        if e.text.trim() == e.had {
            h.exact = None;
            return false;
        }
        let field = format!("exact {}", e.of.way);
        let known = wrong(p);
        p.doc.end();
        let done = forms::read(kind, &e.text, &e.had)
            .and_then(|value| write(p, &e.of, value, None, &field, &known));
        let written = done.is_ok();
        match done {
            Ok(()) => {
                p.doc.end();
                h.exact = None;
            }
            Err(why) => {
                p.doc.give_up(&field);
                p.follow();
                e.why = Some(why);
                e.fresh = true;
            }
        }
        ui.ctx().request_repaint();
        written
    }
}

impl FoundationPanel {
    /// The sizes that can be dragged now; `cut`: in the Section, those it
    /// goes through.
    pub(crate) fn sizes(&self, host: &Host, cut: Option<Cut>) -> Vec<Measure> {
        let of = (self.foundation.as_ref())
            .filter(|p| self.page == Page::Foundation && p.drawn_now && !self.uses_a_tool())
            .and_then(Picked::drawn);
        let Some(f) = of else {
            return Vec::new();
        };
        let ground = (self.ground.as_ref().and_then(Picked::shown))
            .map(|g| OfLine::on_terrain(host.of_line.as_ref(), g));
        let feet = &host.feet;
        let at = cut.map_or_else(|| lowest(feet), |c| c.foot);
        let lie = Lie::new(ground.as_deref(), Some(f), feet, at);
        let bodies = lie.bodies(f, feet, host.pole);
        let mut all = measures(f, &bodies, feet);
        if let Some(c) = cut {
            let foot = feet.get(c.foot).copied().unwrap_or_default();
            all.retain(|m| in_cut(m, &bodies, c, foot));
        }
        all
    }

    /// The sizes dragged in the 3D view, which has drawn `r` as `camera` sees
    /// it: whether the pointer is theirs, not the camera's.
    pub fn drag_in_space(
        &mut self,
        ui: &mut egui::Ui,
        host: &Host,
        r: &egui::Response,
        camera: &Camera,
    ) -> bool {
        let paper = Space {
            camera,
            rect: r.rect,
        };
        if self.adding.is_some() {
            self.handles.shown[0].clear();
            self.add_in_space(ui, host, r, &paper);
            return false;
        }
        if self.barring.is_some() {
            self.handles.shown[0].clear();
            let ray = |at: Pos2| paper.ray(at);
            self.bars_in_space(ui, host, r, &paper, &ray);
            return false;
        }
        if self.boring.is_some() {
            self.handles.shown[0].clear();
            let ray = |at: Pos2| paper.ray(at);
            self.holes_in_space(ui, host, r, &paper, &ray);
            return false;
        }
        let mut all = placed(self.sizes(host, None), &paper);
        // Of one foot and one beam at a time: those nearest to the pointer.
        let busy = self.handles.drag.is_some() || self.handles.exact.is_some();
        for (k, beam) in [(0, false), (1, true)] {
            let mut under: Vec<(Under, Vec<Pos2>)> = Vec::new();
            for (m, at) in &all {
                let of_it = match m.under {
                    Under::Foot(_) => !beam,
                    Under::Beam(_) => beam,
                    Under::All => false,
                };
                match under.iter_mut().find(|u| u.0 == m.under) {
                    _ if !of_it => {}
                    Some(u) => u.1.push(*at),
                    None => under.push((m.under, vec![*at])),
                }
            }
            let there = |u: Under| under.iter().any(|o| o.0 == u);
            let now = self.handles.near[k].filter(|u| there(*u));
            let pointer = r.hover_pos().filter(|_| !busy);
            self.handles.near[k] = match pointer {
                None if now.is_some() => now,
                _ => {
                    let from = pointer.unwrap_or(r.rect.center());
                    // (By the nearest square, not by their middle: another foot's
                    // would take over just where one is to be taken hold of.)
                    let far = |all: &[Pos2]| {
                        let each = all.iter().map(|p| p.distance(from));
                        each.fold(f32::INFINITY, f32::min)
                    };
                    (under.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))).map(|u| u.0)
                }
            };
        }
        let near = self.handles.near;
        all.retain(|(m, _)| m.under == Under::All || near.contains(&Some(m.under)));
        self.drag_placed(ui, r, &paper, &all, View::Space)
    }

    /// The same of `all` on the Section's drawing, sizes or depths.
    pub(crate) fn drag_sizes(
        &mut self,
        ui: &mut egui::Ui,
        r: &egui::Response,
        paper: &dyn Paper,
        all: Vec<Measure>,
        view: View,
    ) -> bool {
        self.drag_placed(ui, r, paper, &placed(all, paper), view)
    }

    fn drag_placed(
        &mut self,
        ui: &mut egui::Ui,
        r: &egui::Response,
        paper: &dyn Paper,
        all: &[(Measure, Pos2)],
        view: View,
    ) -> bool {
        let nr = usize::from(!view.is(View::Space));
        self.handles.shown[nr] = (all.iter())
            .map(|(m, at)| (m.name.to_string(), *at))
            .collect();
        let on = On {
            r,
            paper,
            all,
            view,
            down: ui.input(|i| i.pointer.primary_down()),
            cm: self.settings.steps_cm(),
        };
        let h = &mut self.handles;
        h.given_up &= on.down;
        let done = match self.page {
            Page::Foundation => (self.foundation.as_mut()).map(|p| on.drag(h, p, ui)),
            Page::Ground => (self.ground.as_mut()).map(|p| on.drag(h, p, ui)),
            _ => None,
        };
        let Some((mine, begun)) = done else {
            // (Another page or file: nothing is held any more.)
            (h.drag, h.exact) = (None, None);
            return false;
        };
        if begun {
            self.said = None;
        }
        mine
    }

    /// The steps sizes are dragged in, on the page Measures, and depths, on
    /// the page of the ground: the same ones.
    pub(crate) fn steps_row(&mut self, ui: &mut egui::Ui, host: &Host) {
        let (label, help, guide) = match self.page {
            Page::Ground => ("Drag depths in steps of", DEPTHS_HELP, DEPTHS_GUIDE),
            _ => ("Drag sizes in steps of", STEPS_HELP, HANDLES_GUIDE),
        };
        ui.horizontal(|ui| {
            tool_window::label(ui, label, help);
            let mut cm = self.settings.steps_cm();
            let steps = egui::DragValue::new(&mut cm)
                .range(0.0..=100.0)
                .speed(0.5)
                .max_decimals(1)
                .suffix(" cm");
            if ui.add(steps).changed() {
                self.settings.set_steps_cm(cm);
            }
            tool_window::guide_button(ui, guide.1, || (host.guide)(guide));
        });
    }

    /// Where the handle of the size `name` is on the screen, in the 3D view
    /// or in the Section (none: it is not shown).
    pub fn handle_at(&self, name: &str, section: bool) -> Option<Pos2> {
        let shown = &self.handles.shown[usize::from(section)];
        shown.iter().find(|s| s.0 == name).map(|s| s.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measures::Grows;

    fn measure(way: &str, at: [f64; 3], out: [f64; 3], grows: Grows, value: f64) -> Measure {
        Measure {
            way: way.to_owned(),
            name: "a".into(),
            under: Under::All,
            at,
            out,
            grows,
            value,
            mark: None,
        }
    }

    /// The point of the way under the pointer is found again, whichever way
    /// it goes; one that goes away from the eye is not dragged.
    #[test]
    fn a_face_in_space_follows_the_pointer() {
        let mut camera = Camera::fit(&ohl_render::Bounds {
            min: [-3.0; 3],
            max: [3.0; 3],
        });
        let rect = Rect::from_min_size(pos2(40.0, 30.0), vec2(800.0, 600.0));
        for ortho in [false, true] {
            camera.ortho = ortho;
            let paper = Space {
                camera: &camera,
                rect,
            };
            for out in [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]] {
                let m = measure("footing.depth", [0.4, 0.2, -0.5], out, Grows::By(2.0), 2.0);
                for by in [-0.8, 0.0, 0.35] {
                    let to = [0, 1, 2].map(|i| m.at[i] + by * out[i]);
                    let pulled = paper.pull(&m, paper.place(to).unwrap()).unwrap();
                    // (A place on the screen is known to a part of a px.)
                    assert!((pulled - by).abs() < 1e-3, "{out:?} {by}: {pulled}");
                }
            }
        }
        ohl_ui::view3d::Standard::Top.apply(&mut camera);
        let paper = Space {
            camera: &camera,
            rect,
        };
        let deep = measure("a.depth", [0.0; 3], [0.0, 0.0, -1.0], Grows::By(1.0), 2.0);
        assert!(paper.pull(&deep, rect.center()).is_none());
    }

    #[test]
    fn a_drag_goes_in_steps() {
        let m = measure(
            "footing.width",
            [0.0; 3],
            [1.0, 0.0, 0.0],
            Grows::By(2.0),
            2.4,
        );
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} {b}");
        near(m.moved(0.03), 2.46);
        near(stepped(&m, 2.46, 5.0), 2.45);
        near(stepped(&m, 2.4634, 0.0), 2.463);
        near(stepped(&m, -1.0, 5.0), 0.05);
        let above = measure(
            "footing.above_ground",
            [0.0; 3],
            [0.0; 3],
            Grows::By(1.0),
            0.3,
        );
        near(stepped(&above, -1.0, 5.0), 0.0);
        let lean = measure("a.rake", [0.0; 3], [0.0; 3], Grows::Turns(5.0), 0.0);
        near(lean.moved(5.0), 45_f64.to_radians());
        near(stepped(&lean, 0.3, 5.0), 17_f64.to_radians());
    }
}
