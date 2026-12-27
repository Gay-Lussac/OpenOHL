// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tool **Set boreholes**: a click on the ground in the 3D view is the
//! place of a borehole, on the line's terrain where there is one. Its name,
//! how deep each layer goes and the water are typed beside it, one borehole a
//! column. None of them is proposed; nothing changes before Apply, which is
//! one step for all of them.

use eframe::egui;
use egui::{Align2, Color32, FontId, Key, Modifiers, Pos2, Stroke, vec2};
use ohl_core::units::Length;
use ohl_foundation_link::relief_of;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::relief::Relief;
use ohl_ui::messages::error_label;
use ohl_ui::tool_window::{self, Keys, Pressed};
use toml_edit::{Array, DocumentMut};

use crate::edit::boreholes_from;
use crate::handles::{Paper, words_beside, wrong};
use crate::lie::{Lie, lowest};
use crate::of_line::OfLine;
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Kept, Picked};
use crate::tree::{self, Move};

/// Its name.
pub const SET_BOREHOLES: &str = "Set boreholes";

/// Its section of the user guide.
pub const HOLES_GUIDE: (&str, &str) = ("user-guide/foundations-app", "set-boreholes");

const INTRO: &str = "Puts boreholes into the ground. Click where one is in the 3D view, then type \
     its name and how deep each layer goes.";
const MORE: &str = "The net is the surface of the ground, 5 m from line to line: the line's terrain where \
     there is one, else the plane of the ground's file. Clicks go in the steps set on the page \
     Measures, with Alt without them; a place can be typed too. The layers are those of the \
     ground's file. Depths they have there go into the first borehole. The height of the terrain is \
     only said, not written: the height in the borehole's record is yours to type, at all of them or \
     at none. Nothing is proposed. Apply writes them into the ground picked, as one step.";

/// The net's lines, m from one to the next.
const NET: f64 = 5.0;
/// It goes that far from the structure's middle, m, or farther than the
/// farthest borehole.
const LEAST: f64 = 30.0;
/// How near to one that is there a click is no other one, px.
const NEAR: f32 = 9.0;

const NEW: Color32 = Color32::from_rgb(60, 130, 240);
const THERE: Color32 = Color32::from_rgb(205, 95, 40);

/// How the places are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// `at`: right of the structure's middle and ahead.
    Structure,
    /// `position`: east and north.
    Coordinates,
}

impl Place {
    fn key(self) -> &'static str {
        match self {
            Self::Structure => "at",
            Self::Coordinates => "position",
        }
    }
}

/// Boreholes being set.
pub(crate) struct Boring {
    /// The ground picked, with those set so far.
    p: Picked<GroundProfile>,
    /// How many it had.
    had: usize,
    /// What was missing in it, and what could not be.
    lacked: Vec<String>,
    was_wrong: Vec<String>,
    /// Of the text it was taken from.
    stamp: u64,
    place: Place,
}

/// Turns `[a, b]` by `deg` counter-clockwise.
fn turned([a, b]: [f64; 2], deg: f64) -> [f64; 2] {
    let (sin, cos) = deg.to_radians().sin_cos();
    [a * cos - b * sin, a * sin + b * cos]
}

/// The coordinates of a place right of the structure's middle and ahead
/// (none: the line does not say which way the structure looks).
fn to_coordinates(line: &OfLine, at: [f64; 2]) -> Option<[f64; 2]> {
    let [x, y] = turned(at, line.right_deg?);
    Some([line.at[0] + x, line.at[1] + y])
}

fn from_coordinates(line: &OfLine, [east, north]: [f64; 2]) -> Option<[f64; 2]> {
    let off = [east - line.at[0], north - line.at[1]];
    Some(turned(off, -line.right_deg?))
}

/// In steps of `cm` (0: to the mm).
fn stepped(at: [f64; 2], cm: f64) -> [f64; 2] {
    let step = if cm > 0.0 { cm / 100.0 } else { 0.001 };
    let mm = |v: f64| (v * 1000.0).round() / 1000.0 + 0.0;
    at.map(|v| mm((v / step).round() * step))
}

/// Where the way `look` from `eye` first comes down on the surface `height`
/// (none: not known there), no more than `far` m from the middle to each side.
fn comes_down(
    eye: [f64; 3],
    look: [f64; 3],
    far: f64,
    height: impl Fn([f64; 2]) -> Option<f64>,
) -> Option<[f64; 2]> {
    const PARTS: u32 = 500;
    // From where to where it is over the ground asked for.
    let (mut from, mut to) = (0.0_f64, f64::INFINITY);
    for i in 0..2 {
        if look[i].abs() < 1e-9 {
            if eye[i].abs() > far {
                return None;
            }
            continue;
        }
        let ends = [-far, far].map(|v| (v - eye[i]) / look[i]);
        from = from.max(ends[0].min(ends[1]));
        to = to.min(ends[0].max(ends[1]));
    }
    if to.is_infinite() {
        // (Straight down.)
        return (look[2] < 0.0).then_some([eye[0], eye[1]]);
    }
    if from >= to {
        return None;
    }
    let at = |t: f64| [0, 1].map(|i| eye[i] + t * look[i]);
    let above = |t: f64| Some(eye[2] + t * look[2] - height(at(t))?);
    let mut last: Option<f64> = None;
    for k in 0..=PARTS {
        let t = from + (to - from) * f64::from(k) / f64::from(PARTS);
        match (last, above(t)) {
            (Some(over), Some(now)) if now <= 0.0 => {
                let (mut high, mut low) = (over, t);
                for _ in 0..40 {
                    let half = f64::midpoint(high, low);
                    if above(half).is_none_or(|a| a > 0.0) {
                        high = half;
                    } else {
                        low = half;
                    }
                }
                return Some(at(low));
            }
            (_, Some(now)) => last = (now > 0.0).then_some(t),
            (_, None) => last = None,
        }
    }
    None
}

impl Boring {
    /// For the ground `from`; the error: why none can be set in it.
    fn new(from: &Picked<GroundProfile>) -> Result<Self, &'static str> {
        let mut p = from.beside();
        p.editing.of = "boring";
        let mut out = Self {
            had: 0,
            lacked: (from.looked.missing.iter()).map(|m| m.0.clone()).collect(),
            was_wrong: wrong(from),
            stamp: from.stamp,
            place: Place::Structure,
            p,
        };
        if out.p.value("layer").is_none() {
            return Err(
                "A borehole says how deep each layer goes: name the ground's layers first, on the \
                 page Ground layers",
            );
        }
        out.had = out.rows().len();
        if out.rows().iter().any(|b| b.get("position").is_some()) {
            out.place = Place::Coordinates;
        }
        Ok(out)
    }

    fn rows(&self) -> &[toml::Value] {
        let all = self.p.value("borehole").and_then(toml::Value::as_array);
        all.map_or(&[], Vec::as_slice)
    }

    /// Whether the depths and the water stand with the layers now: they go
    /// into the first borehole.
    fn has_depths(&self) -> bool {
        let layers = self.p.value("layer").and_then(toml::Value::as_array);
        layers.is_some_and(|l| l.iter().any(|l| l.get("to").is_some()))
            || ["water.depth", "water.none_down_to"]
                .iter()
                .any(|w| self.p.value(w).is_some())
    }

    fn change(&mut self, change: impl FnOnce(&mut DocumentMut) -> Result<(), String>) {
        // (Only tried: what cannot be written leaves it as it was.)
        let _ = (self.p.doc).edit("", None, |d| GroundProfile::change(d, change));
        self.p.follow();
    }

    /// One at `place`, by coordinates or not as the others.
    fn set(&mut self, place: [f64; 2]) {
        let k = self.rows().len();
        let (depths, key) = (k == 0 && self.has_depths(), self.place.key());
        self.change(|d| {
            let way = format!("borehole.{k}");
            if depths {
                tree::first_borehole(d)?;
                // (Its name and its place are not the file's.)
                tree::remove(d, &format!("{way}.name"));
                tree::remove(d, &format!("{way}.at"));
            } else {
                tree::row(d, "borehole", k.saturating_sub(1), Move::Add)?;
            }
            tree::set(d, &format!("{way}.{key}"), Array::from_iter(place).into())
        });
    }

    /// The last one is taken back.
    fn take_back(&mut self, from: &Picked<GroundProfile>) {
        let k = self.rows().len();
        if k == self.had {
            return;
        }
        self.p.editing.forget();
        let text = from.doc.plain().parse::<DocumentMut>();
        let none = k == self.had + 1;
        self.change(|d| {
            if none {
                // (The depths go back too.)
                *d = text.map_err(|e| e.to_string())?;
                return Ok(());
            }
            tree::row(d, "borehole", k - 1, Move::Remove)
        });
    }

    /// The ground picked was changed meanwhile: those set stay. False: it has
    /// no layers any more.
    fn follow(&mut self, from: &Picked<GroundProfile>) -> bool {
        if self.stamp == from.stamp {
            return true;
        }
        let set: Vec<toml::Table> = (self.rows()[self.had..].iter())
            .filter_map(|b| b.as_table().cloned())
            .collect();
        let place = self.place;
        let Ok(new) = Self::new(from) else {
            return false;
        };
        *self = new;
        if self.had == 0 {
            self.place = place;
        }
        let depths = self.had == 0 && self.has_depths();
        if !set.is_empty() {
            self.change(|d| {
                if depths {
                    // (Those typed since are in the first one set.)
                    tree::first_borehole(d)?;
                    tree::remove(d, "borehole");
                }
                set.iter().try_for_each(|t| {
                    let t = tree::table_of(t).ok_or("a value of no kind known")?;
                    tree::add_row(d, "borehole", t).map(|_| ())
                })
            });
        }
        true
    }

    /// Where each is, right of the structure's middle and ahead, m (none: not
    /// known).
    fn places(&self, line: Option<&OfLine>) -> Vec<Option<[f64; 2]>> {
        let pair = |v: &toml::Value| v.clone().try_into::<[f64; 2]>().ok();
        let one = |b: &toml::Value| match (b.get("at"), b.get("position")) {
            (Some(at), _) => pair(at),
            (None, Some(p)) => from_coordinates(line?, pair(p)?),
            (None, None) => None,
        };
        self.rows().iter().map(one).collect()
    }

    /// Why they cannot be written yet.
    fn why_not(&self, line: Option<&OfLine>) -> Option<String> {
        if let Some(u) = self.p.editing.unread.values().next() {
            return Some(format!("\"{}\" does not read: {}", u.text, u.why));
        }
        let rows = self.rows();
        if rows.len() == self.had {
            return Some("Click on the ground first".to_owned());
        }
        let mut missing = self.p.looked.missing.iter();
        if let Some((way, name)) = missing.find(|m| !self.lacked.contains(&m.0)) {
            let of = way.strip_prefix("borehole.").and_then(|w| {
                let k = w.split('.').next()?.parse::<usize>().ok()?;
                Some(format!(", borehole {}", k + 1))
            });
            return Some(format!("Still needed: {name}{}", of.unwrap_or_default()));
        }
        let empty = |b: &toml::Value| {
            let layers = b.get("layer").and_then(toml::Value::as_array);
            layers.is_none_or(Vec::is_empty)
        };
        if let Some(k) = (self.had..rows.len()).find(|k| empty(&rows[*k])) {
            return Some(format!(
                "Still needed: how deep a layer goes, borehole {}",
                k + 1
            ));
        }
        let mut bad = wrong(&self.p).into_iter();
        if let Some(bad) = bad.find(|w| !self.was_wrong.contains(w)) {
            return Some(format!("Cannot be: {bad}"));
        }
        // (Its coordinates in the line's system, and the structure's place.)
        let there = self.p.read.as_ref().ok()?;
        let there = OfLine::on_terrain(line, there);
        (there.under([0.0; 2]).err()).map(|e| format!("Cannot be: {e}"))
    }

    /// How deep the undersides in borehole `k` are, m.
    fn depths(&self, k: usize) -> Vec<f64> {
        let layers = self.rows()[k].get("layer").and_then(toml::Value::as_array);
        let depth = |l: &toml::Value| l.get("to")?.clone().try_into::<Length>().ok();
        let all = layers.into_iter().flatten().filter_map(depth);
        all.map(Length::si).collect()
    }
}

/// The surface boreholes are set on.
struct Ground<'a> {
    lie: &'a Lie<'a>,
    relief: Option<Relief>,
    /// The net goes that far to each side, m.
    far: f64,
}

impl Ground<'_> {
    fn height(&self, at: [f64; 2]) -> Option<f64> {
        self.lie.terrain(self.relief.as_ref(), at)
    }

    /// Its net, on `paper`.
    fn draw(&self, painter: &egui::Painter, paper: &dyn Paper, stroke: Stroke) {
        // (On the terrain it is bent.)
        let parts = if self.relief.is_some() { 5 } else { 2 };
        #[allow(clippy::cast_possible_truncation)]
        let half = (self.far / NET).round() as i32;
        for (across, k) in [0, 1]
            .into_iter()
            .flat_map(|a| (-half..=half).map(move |k| (a, k)))
        {
            let mut line = Vec::new();
            for j in -half * parts..=half * parts {
                let along = f64::from(j) * NET / f64::from(parts);
                let mut at = [f64::from(k) * NET; 2];
                at[across] = along;
                let there = self.height(at);
                let there = there.and_then(|z| paper.place([at[0], at[1], z]));
                if let Some(p) = there {
                    line.push(p);
                } else {
                    painter.line(std::mem::take(&mut line), stroke);
                }
            }
            painter.line(line, stroke);
        }
    }
}

impl FoundationPanel {
    /// Opens the tool Set boreholes, for the ground picked.
    pub fn set_boreholes(&mut self, host: &Host) {
        if self.boring.is_some() || host.feet.is_empty() {
            return;
        }
        let new = match &self.ground {
            Some(p) => Boring::new(p),
            None => Err("Boreholes go into a ground: pick one first, or make a new one"),
        };
        match new {
            Ok(new) => {
                self.close_tools();
                self.said = None;
                self.boring = Some(new);
            }
            Err(why) => self.said = Some((why.to_owned(), true)),
        }
    }

    /// Whether the tool is open.
    pub fn is_boring(&self) -> bool {
        self.boring.is_some()
    }

    /// The tool over the 3D view: the net of the ground, the boreholes in it,
    /// and the place under the pointer. `ray`: from the eye through a place on
    /// the screen.
    pub(crate) fn holes_in_space(
        &mut self,
        ui: &mut egui::Ui,
        host: &Host,
        r: &egui::Response,
        paper: &dyn Paper,
        ray: &dyn Fn(Pos2) -> Option<([f64; 3], [f64; 3])>,
    ) {
        let cm = self.settings.steps_cm();
        let (Some(b), Some(from)) = (&mut self.boring, &self.ground) else {
            self.boring = None;
            return;
        };
        if !b.follow(from) {
            self.boring = None;
            return;
        }
        let line = host.of_line.as_ref();
        let there = from.shown().map(|g| OfLine::on_terrain(line, g));
        let feet = &host.feet;
        let foundation = self.foundation.as_ref().and_then(Picked::drawn);
        let lie = Lie::new(there.as_deref(), foundation, feet, lowest(feet));
        let places = b.places(line);
        let farthest = (places.iter().flatten().flatten()).fold(0.0_f64, |m, v| m.max(v.abs()));
        let ground = Ground {
            lie: &lie,
            relief: line.and_then(|l| relief_of(l.terrain.as_ref()?)),
            far: ((farthest + NET) / NET).ceil().max(LEAST / NET) * NET,
        };
        let painter = ui.painter_at(r.rect);
        let ink = ui.visuals().text_color();
        let lines = Stroke::new(0.8, Color32::from_rgb(165, 130, 85).gamma_multiply(0.8));
        ground.draw(&painter, paper, lines);
        // The boreholes, those set here with their depths.
        let mut tops: Vec<(Pos2, String)> = Vec::new();
        for (k, at) in places.iter().enumerate() {
            let Some([x, y]) = *at else { continue };
            let surface = ground.height([x, y]).unwrap_or_else(|| lie.surface([x, y]));
            let Some(top) = paper.place([x, y, surface]) else {
                continue;
            };
            let colour = if k < b.had { THERE } else { NEW };
            let depths = b.depths(k);
            let down: Vec<Pos2> = (depths.iter())
                .filter_map(|d| paper.place([x, y, surface - d]))
                .collect();
            if let Some(end) = down.last() {
                painter.line_segment([top, *end], Stroke::new(3.0, colour));
            }
            for p in &down {
                let half = vec2(5.0, 0.0);
                painter.line_segment([*p - half, *p + half], Stroke::new(2.0, colour));
            }
            let edge = Stroke::new(1.0, Color32::from_black_alpha(200));
            painter.circle(top, 5.0, colour, edge);
            let name = b.rows()[k].get("name").and_then(toml::Value::as_str);
            let name = (name.filter(|n| !n.trim().is_empty()))
                .map_or_else(|| format!("borehole {}", k + 1), str::to_owned);
            let font = FontId::proportional(12.0);
            let text = painter.layout_no_wrap(name.clone(), font, ink);
            let place = Align2::CENTER_BOTTOM.anchor_size(top - vec2(0.0, 9.0), text.size());
            painter.rect_filled(place.expand(2.0), 2.0, ui.visuals().window_fill);
            painter.galley(place.min, text, ink);
            tops.push((top, name));
        }
        // The place under the pointer.
        let pointer = r.hover_pos().filter(|_| !r.dragged() && self.ask.is_none());
        let weak = ui.visuals().weak_text_color();
        if let Some(pointer) = pointer {
            let near = tops.iter().find(|t| t.0.distance(pointer) <= NEAR);
            let free = ui.input(|i| i.modifiers.alt);
            let cm = if free { 0.0 } else { cm };
            let met = ray(pointer)
                .and_then(|(eye, look)| comes_down(eye, look, ground.far, |p| ground.height(p)));
            let place = met.and_then(|at| match b.place {
                Place::Structure => Some(stepped(at, cm)).map(|at| (at, at)),
                Place::Coordinates => {
                    let place = stepped(to_coordinates(line?, at)?, cm);
                    Some((place, from_coordinates(line?, place)?))
                }
            });
            if let Some((_, name)) = near {
                words_beside(ui, r.rect, pointer, &[(name.clone(), None)]);
            } else if let Some((place, at)) = place {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                let words = match b.place {
                    Place::Structure => format!("Right {:.2} m, ahead {:.2} m", place[0], place[1]),
                    Place::Coordinates => format!("East {:.2}, north {:.2}", place[0], place[1]),
                };
                let mut lines = vec![(words, None)];
                let height = line.zip(ground.relief.as_ref().and_then(|r| r.at(at)));
                if let Some((l, up)) = height {
                    let z = l.at[2] + l.surface.map_or(0.0, |s| s.up) + up;
                    let words = format!("The line's terrain there: {z:.1} m");
                    lines.push((words, Some(weak)));
                }
                lines.push(("Click to set a borehole here".to_owned(), Some(weak)));
                words_beside(ui, r.rect, pointer, &lines);
                if r.clicked() {
                    b.set(place);
                    ui.ctx().request_repaint();
                }
            }
        }
        self.boring_ui(ui.ctx(), host, r.rect);
    }

    /// The tool's window.
    fn boring_ui(&mut self, ctx: &egui::Context, host: &Host, view: egui::Rect) {
        const WIDE: f32 = 460.0;
        // (What is said and the buttons: always seen.)
        const REST: f32 = 300.0;
        let (Some(b), Some(from)) = (&mut self.boring, &mut self.ground) else {
            return;
        };
        let line = host.of_line.as_ref();
        let mut pressed = None;
        egui::Window::new(SET_BOREHOLES)
            .id(egui::Id::new("foundation-boring"))
            .collapsible(false)
            .resizable(false)
            // (By its right side: the feet are in the middle of the view.)
            .pivot(Align2::RIGHT_TOP)
            .default_pos(view.right_top() + vec2(-10.0, 40.0))
            .default_width(WIDE)
            .show(ctx, |ui| {
                ui.set_max_width(WIDE);
                tool_window::intro(ui, INTRO, MORE, "foundation-boring", || {
                    (host.guide)(HOLES_GUIDE)
                });
                let count = b.rows().len();
                let looks = line.is_some_and(|l| l.right_deg.is_some());
                ui.horizontal(|ui| {
                    tool_window::label(
                        ui,
                        "Place",
                        "In metres from the middle of this structure, or by coordinates for a \
                         ground several structures stand on. All boreholes of a ground the same \
                         way",
                    );
                    for (place, name) in [
                        (Place::Structure, "from the structure"),
                        (Place::Coordinates, "by coordinates"),
                    ] {
                        let can = count == 0 && (place == Place::Structure || looks);
                        let on = b.place == place;
                        let radio = egui::RadioButton::new(on, name);
                        let r = ui.add_enabled(on || can, radio);
                        let r = r.on_disabled_hover_text(if count > 0 {
                            "All boreholes the same way: there are some already"
                        } else {
                            "No line says where the structure stands and which way it looks"
                        });
                        if r.clicked() {
                            b.place = place;
                        }
                    }
                });
                if b.place == Place::Coordinates && !looks {
                    error_label(
                        ui,
                        "The boreholes have coordinates, and no line says where the structure \
                         stands: open it from its line to click on the ground",
                    );
                }
                if b.had == 0 && b.has_depths() {
                    ui.weak("The depths the layers have now go into the first borehole");
                }
                if count > b.had {
                    ui.separator();
                    let room = (view.height() - REST).max(120.0);
                    egui::ScrollArea::vertical()
                        .id_salt("foundation-boring")
                        .max_height(room)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if boreholes_from(ui, &mut b.p, b.had) {
                                ui.ctx().request_repaint();
                            }
                        });
                    let back = ui.button("Take the last one back");
                    if back.clicked() {
                        b.take_back(from);
                        ui.ctx().request_repaint();
                    }
                }
                let why = b.why_not(line);
                match &why {
                    Some(w) if w.starts_with("Cannot") || w.starts_with('"') => {
                        error_label(ui, w);
                    }
                    Some(w) => {
                        ui.weak(w);
                    }
                    None => {}
                }
                let ready = why.is_none();
                pressed = tool_window::buttons(ui, "Apply", ready, why.as_deref(), Keys::Both);
                if !egui::Popup::is_any_open(ui.ctx()) {
                    let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
                    if key(Key::Escape) {
                        pressed = Some(Pressed::Cancel);
                    } else if ready && key(Key::Enter) {
                        pressed = Some(Pressed::Action);
                    }
                }
            });
        match pressed {
            Some(Pressed::Action) => {
                let text = b.p.doc.plain().parse::<DocumentMut>();
                from.doc.end();
                let done = from.doc.edit(SET_BOREHOLES, None, |d| {
                    *d = text.map_err(|e| e.to_string())?;
                    Ok(())
                });
                from.follow();
                self.said = done.err().map(|e| (format!("Not set: {e}"), true));
                self.page = crate::pages::Page::Ground;
                self.boring = None;
            }
            Some(Pressed::Cancel) => self.boring = None,
            None => return,
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOLES: &str = "id = \"g\"\norigin = \"report\"\nsource = \"r\"\n[[layer]]\nname = \"Loam\"\n\
         weight = \"18 kN/m3\"  # as told\n[[layer]]\nname = \"Gravel\"\n";
    const DEPTHS: &str = "id = \"g\"\norigin = \"report\"\nsource = \"r\"\n[water]\ndepth = \"2 m\"\n\
         [[layer]]\nname = \"Loam\"\nto = \"1.5 m\"\n[[layer]]\nname = \"Gravel\"\n";

    fn near(a: [f64; 2], b: [f64; 2]) {
        assert!((0..2).all(|i| (a[i] - b[i]).abs() < 1e-6), "{a:?} {b:?}");
    }

    fn typed(b: &mut Boring, way: &str, v: &str) {
        b.change(|d| tree::set(d, way, v.into()));
    }

    /// Down on a plane, on a bump before it, and beside what is known.
    #[test]
    fn a_click_comes_down_on_the_ground() {
        let slope = |[x, _]: [f64; 2]| Some(0.1 * x);
        let look = [0.6, 0.0, -0.8];
        let at = comes_down([-6.0, 2.0, 8.0], look, 30.0, slope).unwrap();
        // 8 - 0.8 t = 0.1 (-6 + 0.6 t): t = 8.6 / 0.86 = 10.
        near(at, [0.0, 2.0]);
        let down = comes_down([1.0, 2.0, 8.0], [0.0, 0.0, -1.0], 30.0, slope);
        near(down.unwrap(), [1.0, 2.0]);
        // A bank 4 m high from x = -3 to -1 stands before the place behind it.
        let bank = |[x, _]: [f64; 2]| Some(if (-3.0..=-1.0).contains(&x) { 4.0 } else { 0.0 });
        let at = comes_down([-6.0, 0.0, 8.0], look, 30.0, bank).unwrap();
        near(at, [-3.0, 0.0]);
        let gap = |[x, _]: [f64; 2]| (x < -3.0).then_some(0.0);
        assert_eq!(comes_down([-6.0, 0.0, 8.0], look, 30.0, gap), None);
        // From below, and away over the edge.
        assert_eq!(
            comes_down([0.0, 0.0, -5.0], [0.0, 0.6, 0.8], 30.0, slope),
            None
        );
        assert_eq!(
            comes_down([0.0, 0.0, 5.0], [0.0, 1.0, 0.0], 30.0, slope),
            None
        );
    }

    /// There and back; ahead is north where the right points east.
    #[test]
    fn coordinates_go_with_the_line() {
        let mut line = OfLine {
            at: [2_600_000.0, 1_200_000.0, 455.0],
            right_deg: Some(0.0),
            ..OfLine::default()
        };
        near(
            to_coordinates(&line, [3.0, 4.0]).unwrap(),
            [2_600_003.0, 1_200_004.0],
        );
        line.right_deg = Some(90.0);
        let c = to_coordinates(&line, [3.0, 4.0]).unwrap();
        near(c, [2_599_996.0, 1_200_003.0]);
        near(from_coordinates(&line, c).unwrap(), [3.0, 4.0]);
        // As the calculation has them.
        let g = HOLES.to_owned()
            + "[[borehole]]\nname = \"1\"\nposition = [2599996.0, 1200003.0]\nlayer = [{ name = \
               \"Loam\", to = 2 }]\n";
        let g = GroundProfile::parse(&g).unwrap();
        let there = OfLine::on_terrain(Some(&line), &g);
        near(there.boreholes_at().unwrap()[0], [3.0, 4.0]);
        line.right_deg = None;
        assert_eq!(to_coordinates(&line, [3.0, 4.0]), None);
        near(stepped([1.234, -0.001], 5.0), [1.25, 0.0]);
        near(stepped([1.2344, -7.0], 0.0), [1.234, -7.0]);
    }

    /// Only the place is set by a click; the rest of the file stays.
    #[test]
    fn nothing_but_the_place_is_set() {
        let from = Picked::<GroundProfile>::new(HOLES.to_owned());
        let mut b = Boring::new(&from).unwrap();
        assert_eq!(b.why_not(None).unwrap(), "Click on the ground first");
        b.set([4.0, -2.5]);
        assert_eq!(b.rows()[0].as_table().unwrap().len(), 1, "{:?}", b.rows());
        assert_eq!(b.why_not(None).unwrap(), "Still needed: Name, borehole 1");
        typed(&mut b, "borehole.0.name", "BH-1");
        assert!(b.why_not(None).unwrap().contains("how deep a layer goes"));
        b.change(|d| tree::found(d, 0, "Gravel", Some("6 m".into())));
        assert_eq!(b.why_not(None), None, "{:?}", b.p.read);
        b.set([-3.0, 1.0]);
        assert!(b.why_not(None).is_some());
        // The ground changed meanwhile: they stay.
        let other = Picked::new(HOLES.replace("18 kN/m3", "19 kN/m3"));
        assert!(b.follow(&other));
        assert_eq!(b.places(None), [Some([4.0, -2.5]), Some([-3.0, 1.0])]);
        b.take_back(&other);
        assert_eq!(b.why_not(None), None);
        let text = b.p.doc.plain();
        assert!(text.contains("weight = \"19 kN/m3\"  # as told"), "{text}");
        b.take_back(&other);
        b.take_back(&other);
        assert_eq!(b.p.doc.plain(), other.doc.plain());
    }

    /// The depths of the layers go into the first one, and back with it.
    #[test]
    fn the_depths_go_into_the_first_one() {
        let from = Picked::<GroundProfile>::new(DEPTHS.to_owned());
        assert!(from.read.is_ok(), "{:?}", from.read);
        let mut b = Boring::new(&from).unwrap();
        b.set([4.0, -2.5]);
        assert_eq!((b.depths(0), b.has_depths()), (vec![1.5], false));
        assert_eq!(b.rows()[0]["water"].as_str(), Some("2 m"));
        assert_eq!(b.why_not(None).unwrap(), "Still needed: Name, borehole 1");
        typed(&mut b, "borehole.0.name", "BH-1");
        // (Where it ended.)
        assert!(
            b.why_not(None)
                .unwrap()
                .starts_with("Still needed: Down to")
        );
        typed(&mut b, "borehole.0.layer.1.to", "7 m");
        assert_eq!(b.why_not(None), None, "{:?}", b.p.read);
        let other = Picked::new(DEPTHS.replace("1.5 m", "1.6 m"));
        assert!(b.follow(&other));
        assert_eq!((b.depths(0), b.why_not(None)), (vec![1.5, 7.0], None));
        b.take_back(&other);
        assert_eq!(b.p.doc.plain(), other.doc.plain());
    }

    /// Without a layer there is nothing to say of a borehole.
    #[test]
    fn a_ground_needs_layers_first() {
        let from = Picked::<GroundProfile>::new("id = \"g\"\norigin = \"report\"\n".to_owned());
        assert!(Boring::new(&from).is_err());
    }
}
