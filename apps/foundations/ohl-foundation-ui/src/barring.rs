// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tool **Set bars**: a face of the concrete clicked in the 3D view, then
//! the cover, the bars and their spacing asked for in a small window: those
//! of the chimney, the pad below or above, the block, the beams. They are
//! drawn inside as soon as they are whole. None of them is proposed; nothing
//! changes before Apply, which is one step for all faces set.

use std::hash::{DefaultHasher, Hash, Hasher};

use eframe::egui;
use egui::{Color32, Key, Modifiers, Pos2, Stroke};
use ohl_foundation_link::steel::SteelInside;
use ohl_foundation_model::bodies::{Body, Part as Of, Shape};
use ohl_foundation_model::foundation::FoundationType;
use ohl_ui::messages::error_label;
use ohl_ui::tool_window::{self, Keys, Pressed};
use toml_edit::DocumentMut;

use crate::edit::form_at;
use crate::forms::Part;
use crate::handles::{Paper, words_beside, wrong};
use crate::inside_forms::{SET_ABOVE, SET_BEAMS, SET_BELOW, SET_CAGE};
use crate::lie::{Lie, lowest};
use crate::notes::Words;
use crate::of_line::OfLine;
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Kept, Picked, at, below};
use crate::tree;

/// Its name.
pub const SET_BARS: &str = "Set bars";

/// Its section of the user guide.
pub const BARS_GUIDE: (&str, &str) = ("user-guide/foundations-app", "set-bars");

const INTRO: &str = "Puts reinforcing bars into the concrete. Click a face in the 3D view, or pick it here, \
     then type their cover, number or spacing, and diameter.";
const MORE: &str = "The chimney and the block get upright bars and links; the upper half of the pad its upper \
     layers, the lower half its lower ones; the beams bars above and below and links. Several faces \
     can be set one after the other. The bars are drawn in the concrete as soon as all that is \
     needed is there. Nothing is proposed: no cover, number or diameter, and no least reinforcement \
     of a standard. Bends, hooks, laps and strengths are on the page Measures. All feet get the \
     same, mirrored. Apply writes them into the foundation picked, as one step.";

/// The face under the pointer.
const FACE: Color32 = Color32::from_rgb(255, 150, 30);

/// What bars are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Chimney,
    Below,
    Above,
    Block,
    Beams,
}

const ALL: [On; 5] = [On::Chimney, On::Below, On::Above, On::Block, On::Beams];

impl On {
    fn name(self) -> &'static str {
        match self {
            Self::Chimney => "Chimney",
            Self::Below => "Pad, below",
            Self::Above => "Pad, above",
            Self::Block => "Block",
            Self::Beams => "Beams",
        }
    }

    /// The table of its bars in `values`, and the first layer in it (none: it
    /// has none, or the foundation has no such body).
    fn table(self, values: &toml::Table) -> Option<(String, Option<&'static str>)> {
        let foot = ["footing", "slab"]
            .into_iter()
            .find(|k| values.contains_key(*k));
        let has = |k: &'static str| values.contains_key(k).then_some(k);
        let (of, key, layer) = match self {
            Self::Chimney => (foot?, "chimney_bars", None),
            Self::Below => (foot?, "pad_bars", Some("below_along")),
            Self::Above => (foot?, "pad_bars", Some("above_along")),
            Self::Block => (has("block")?, "bars", None),
            Self::Beams => (has("frame")?, "bars", None),
        };
        Some((below(of, key), layer))
    }

    /// What is asked for them.
    fn parts(self) -> &'static [Part] {
        match self {
            Self::Chimney | Self::Block => SET_CAGE,
            Self::Below => SET_BELOW,
            Self::Above => SET_ABOVE,
            Self::Beams => SET_BEAMS,
        }
    }
}

/// A face of the concrete that was met.
#[derive(Debug, Clone, PartialEq)]
struct Met {
    on: On,
    /// What is marked of it.
    corners: Vec<Vec<[f64; 3]>>,
}

/// Bars being set.
pub(crate) struct Barring {
    /// The foundation picked, with the bars set so far.
    p: Picked<FoundationType>,
    /// Its values without them, what was missing and what could not be.
    had: toml::Table,
    lacked: Vec<String>,
    was_wrong: Vec<String>,
    /// The text it was taken from, as a number.
    stamp: u64,
    on: Option<On>,
    met: Option<Met>,
    /// The steel in it, once per change.
    inside: (u64, Option<SteelInside>),
}

/// How far along `look` from `eye` the triangle `t` is met from its front.
fn meets(eye: [f64; 3], look: [f64; 3], normal: [f64; 3], t: [[f64; 3]; 3]) -> Option<f64> {
    let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    let less = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| a[i] - b[i]);
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    if dot(normal, look) > -1e-9 {
        return None;
    }
    let (a, b) = (less(t[1], t[0]), less(t[2], t[0]));
    let p = cross(look, b);
    let size = dot(a, p);
    if size.abs() < 1e-15 {
        return None;
    }
    let from = less(eye, t[0]);
    let u = dot(from, p) / size;
    let q = cross(from, a);
    let v = dot(look, q) / size;
    let far = dot(b, q) / size;
    (u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9 && far > 0.0).then_some(far)
}

/// The face of the concrete in `bodies` that is met first from `eye`.
fn met(bodies: &[Body], eye: [f64; 3], look: [f64; 3]) -> Option<Met> {
    const SIDES: usize = 32;
    let mut first: Option<(f64, Met)> = None;
    for b in bodies {
        let faces = b.shape.faces(SIDES);
        // (What stands in front hides it, bars or none.)
        for f in &faces {
            let far = (f.triangles()).filter_map(|t| meets(eye, look, f.normal, t));
            let Some(far) = far.min_by(f64::total_cmp) else {
                continue;
            };
            if first.as_ref().is_some_and(|(near, _)| *near <= far) {
                continue;
            }
            let z = eye[2] + far * look[2];
            let half = |keep: fn(f64, f64) -> f64, mid: f64| {
                vec![
                    f.corners
                        .iter()
                        .map(|c| [c[0], c[1], keep(c[2], mid)])
                        .collect(),
                ]
            };
            let (on, corners) = match (b.part, &b.shape) {
                (Of::Pad | Of::Slab, Shape::Box { min, max }) => {
                    let mid = (min[2] + max[2]) / 2.0;
                    if z < mid {
                        (On::Below, half(f64::min, mid))
                    } else {
                        (On::Above, half(f64::max, mid))
                    }
                }
                (Of::Chimney | Of::Block | Of::Beam, shape) => {
                    let on = match b.part {
                        Of::Chimney => On::Chimney,
                        Of::Block => On::Block,
                        _ => On::Beams,
                    };
                    let corners = match shape {
                        Shape::Box { .. } => vec![f.corners.clone()],
                        // (All of a round side that is seen.)
                        Shape::Round { .. } => (faces.iter())
                            .filter(|g| (0..3).map(|i| g.normal[i] * look[i]).sum::<f64>() < 0.0)
                            .map(|g| g.corners.clone())
                            .collect(),
                    };
                    (on, corners)
                }
                _ => continue,
            };
            first = Some((far, Met { on, corners }));
        }
    }
    first.map(|(_, m)| m)
}

/// Writes the table `t` of the file as `way`, instead of what is there.
fn lay(d: &mut DocumentMut, way: &str, t: &toml::Table) -> Result<(), String> {
    tree::remove(d, way);
    tree::add_table(d, way, false)?;
    for (key, v) in t {
        let v = tree::value_of(v).ok_or("a value of no kind known")?;
        tree::set(d, &below(way, key), v)?;
    }
    Ok(())
}

impl Barring {
    /// For the foundation `from` (none: it has no concrete bars go into).
    fn new(from: &Picked<FoundationType>) -> Option<Self> {
        let had = from.values.clone()?;
        ALL.iter().find_map(|on| on.table(&had))?;
        let mut p = from.beside();
        p.editing.of = "barring";
        Some(Self {
            had,
            lacked: (from.looked.missing.iter()).map(|m| m.0.clone()).collect(),
            was_wrong: wrong(from),
            stamp: from.stamp,
            on: None,
            met: None,
            inside: (0, None),
            p,
        })
    }

    /// The tables of all bars that can be set.
    fn tables(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for on in ALL {
            if let Some((way, _)) = on.table(&self.had)
                && !out.contains(&way)
            {
                out.push(way);
            }
        }
        out
    }

    fn change(&mut self, change: impl FnOnce(&mut DocumentMut) -> Result<(), String>) {
        // (Only tried: what cannot be written leaves it as it was.)
        let _ = (self.p.doc).edit("", None, |d| FoundationType::change(d, change));
        self.p.follow();
    }

    /// The bars of `on` next: their table made where there is none; one left
    /// empty is taken out again.
    fn pick(&mut self, on: On) {
        let Some((way, layer)) = on.table(&self.had) else {
            return;
        };
        self.tidy();
        self.on = Some(on);
        let layer = layer.map(|l| below(&way, l));
        let missing: Vec<(String, bool)> = [(Some(way), false), (layer, true)]
            .into_iter()
            .filter_map(|(w, inline)| Some((w?, inline)))
            .filter(|(w, _)| self.p.value(w).is_none())
            .collect();
        if !missing.is_empty() {
            self.change(|d| {
                (missing.iter()).try_for_each(|(w, inline)| tree::add_table(d, w, *inline))
            });
        }
    }

    /// Takes out the tables nothing was typed into.
    fn tidy(&mut self) {
        let mut empty = Vec::new();
        for way in self.tables() {
            let Some(t) = self.p.value(&way).and_then(toml::Value::as_table) else {
                continue;
            };
            let nothing = |way: &str, v: &toml::Value| {
                v.as_table().is_some_and(toml::Table::is_empty) && at(&self.had, way).is_none()
            };
            let inner = (t.iter()).map(|(k, v)| (below(&way, k), v));
            let inner: Vec<String> = (inner.filter(|(w, v)| nothing(w, v)))
                .map(|(w, _)| w)
                .collect();
            if inner.len() == t.len() && at(&self.had, &way).is_none() {
                empty.push(way);
            } else {
                empty.extend(inner);
            }
        }
        if !empty.is_empty() {
            self.change(|d| {
                empty.iter().for_each(|w| tree::remove(d, w));
                Ok(())
            });
        }
    }

    /// The foundation picked was changed meanwhile: the bars stay as they are
    /// set. False: what they are in is not there any more.
    fn follow(&mut self, from: &Picked<FoundationType>) -> bool {
        if self.stamp == from.stamp {
            return true;
        }
        let set: Vec<(String, toml::Table)> = (self.tables().into_iter())
            .filter(|w| self.p.value(w) != at(&self.had, w))
            .filter_map(|w| Some((w.clone(), self.p.value(&w)?.as_table()?.clone())))
            .collect();
        let on = self.on;
        let Some(new) = Self::new(from) else {
            return false;
        };
        *self = new;
        let there = self.tables();
        if set.iter().any(|(w, _)| !there.contains(w)) {
            return false;
        }
        self.change(|d| set.iter().try_for_each(|(w, t)| lay(d, w, t)));
        if let Some(on) = on {
            self.pick(on);
        }
        true
    }

    /// The first that bars set here lack to be drawn. (In the file all of it
    /// may be left out; a tool that says nothing of it would leave half a
    /// cage.)
    fn lacks(&self) -> Option<String> {
        const LAYERS: [(&str, &str); 7] = [
            ("below_along", "Below, along the line"),
            ("below_across", "Below, across the line"),
            ("above_along", "Above, along the line"),
            ("above_across", "Above, across the line"),
            ("above", "Upper bars"),
            ("below", "Lower bars"),
            ("links", "Links"),
        ];
        for way in self.tables() {
            let now = self.p.value(&way).and_then(toml::Value::as_table);
            let had = at(&self.had, &way).and_then(toml::Value::as_table);
            let Some(t) = now.filter(|t| Some(*t) != had) else {
                continue;
            };
            let cage = [
                ("cover", "Cover"),
                ("number", "Upright bars"),
                ("diameter", "Their diameter"),
            ];
            let beams = [("cover", "Cover"), ("into", "Into the footings")];
            let of_all: &[(&str, &str)] = match way.as_str() {
                "frame.bars" => &beams,
                w if w.ends_with("pad_bars") => &cage[..1],
                _ => &cage,
            };
            if let Some((_, name)) = of_all.iter().find(|(k, _)| !t.contains_key(*k)) {
                return Some((*name).to_owned());
            }
            let mut layers = 0;
            for (key, title) in LAYERS {
                let Some(l) = t.get(key).and_then(toml::Value::as_table) else {
                    continue;
                };
                layers += usize::from(key != "links");
                if had.and_then(|h| h.get(key)?.as_table()) == Some(l) {
                    continue;
                }
                if !l.contains_key("diameter") {
                    return Some(format!("{title}: Diameter"));
                }
                if !l.contains_key("number") && !l.contains_key("spacing") {
                    let how = match key {
                        "above" | "below" => "Number",
                        "links" => "Spacing",
                        _ => "Spacing or number",
                    };
                    return Some(format!("{title}: {how}"));
                }
            }
            if layers == 0 && of_all.len() < cage.len() {
                return Some("a layer of bars".to_owned());
            }
        }
        None
    }

    /// Why they cannot be written yet.
    fn why_not(&self) -> Option<String> {
        if let Some(u) = self.p.editing.unread.values().next() {
            return Some(format!("\"{}\" does not read: {}", u.text, u.why));
        }
        if let Some(name) = self.lacks() {
            return Some(format!("Still needed: {name}"));
        }
        let mut missing = self.p.looked.missing.iter();
        if let Some((_, name)) = missing.find(|m| !self.lacked.contains(&m.0)) {
            return Some(format!("Still needed: {name}"));
        }
        let mut bad = wrong(&self.p).into_iter();
        if let Some(bad) = bad.find(|w| !self.was_wrong.contains(w)) {
            return Some(format!("Cannot be: {bad}"));
        }
        (self.p.values.as_ref() == Some(&self.had)).then(|| match self.on {
            None => "Click a face first".to_owned(),
            Some(_) => "Nothing is changed yet".to_owned(),
        })
    }

    /// The bars as they are set, where they are whole.
    pub fn inside(&self) -> Option<(u64, &SteelInside)> {
        Some((self.inside.0, self.inside.1.as_ref()?))
    }
}

impl FoundationPanel {
    /// Opens the tool Set bars, for the foundation picked.
    pub fn set_bars(&mut self, host: &Host) {
        if self.barring.is_some() || host.feet.is_empty() {
            return;
        }
        let new = self.foundation.as_ref().and_then(Barring::new);
        if new.is_none() {
            let why = "Bars go into a chimney, a pad, a block or beams: pick a foundation that has \
                       one, or add one";
            self.said = Some((why.to_owned(), true));
            return;
        }
        self.close_tools();
        self.said = None;
        self.barring = new;
    }

    /// Whether the tool is open.
    pub fn is_barring(&self) -> bool {
        self.barring.is_some()
    }

    /// The tool over the 3D view: the face under the pointer is marked, a
    /// click picks it. `ray`: from the eye through a place on the screen.
    pub(crate) fn bars_in_space(
        &mut self,
        ui: &mut egui::Ui,
        host: &Host,
        r: &egui::Response,
        paper: &dyn Paper,
        ray: &dyn Fn(Pos2) -> Option<([f64; 3], [f64; 3])>,
    ) {
        let (Some(b), Some(from)) = (&mut self.barring, &self.foundation) else {
            self.barring = None;
            return;
        };
        if !b.follow(from) {
            self.barring = None;
            return;
        }
        let ground = (self.ground.as_ref().and_then(Picked::shown))
            .map(|g| OfLine::on_terrain(host.of_line.as_ref(), g));
        let feet = &host.feet;
        let pointer = r.hover_pos().filter(|_| !r.dragged() && self.ask.is_none());
        let now = pointer.and_then(ray).and_then(|(eye, look)| {
            let f = from.drawn()?;
            let lie = Lie::new(ground.as_deref(), Some(f), feet, lowest(feet));
            met(&lie.bodies(f, feet, host.pole), eye, look)
        });
        if b.met != now {
            b.met = now;
            ui.ctx().request_repaint();
        }
        let painter = ui.painter_at(r.rect);
        for face in b.met.iter().flat_map(|m| &m.corners) {
            let all: Option<Vec<Pos2>> = face.iter().map(|c| paper.place(*c)).collect();
            if let Some(all) = all {
                let line = Stroke::new(1.5, FACE);
                painter.add(egui::Shape::convex_polygon(
                    all,
                    FACE.gamma_multiply(0.3),
                    line,
                ));
            }
        }
        if let (Some(m), Some(at)) = (b.met.clone(), pointer) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if b.on != Some(m.on) {
                let weak = ui.visuals().weak_text_color();
                let lines = [
                    (format!("Bars: {}", b.p.corners().said(m.on.name())), None),
                    ("Click to set them".to_owned(), Some(weak)),
                ];
                words_beside(ui, r.rect, at, &lines);
            }
            if r.clicked() {
                b.pick(m.on);
                ui.ctx().request_repaint();
            }
        }
        // Where they lie, once per change.
        let mut h = DefaultHasher::new();
        (self.now, b.p.stamp).hash(&mut h);
        (feet.iter().flatten()).for_each(|v| v.to_bits().hash(&mut h));
        let of = h.finish();
        if b.inside.0 != of {
            // (Not of one that has stand-ins in it.)
            let whole = b.p.read.as_ref().ok();
            let steel =
                whole.and_then(|f| SteelInside::of(f, feet, ground.as_deref(), host.profiles));
            let words = whole.map_or_else(Words::default, Words::of_foundation);
            b.p.found = (steel.as_ref()).map_or(Vec::new(), |s| words.at_fields(&s.said));
            b.inside = (of, steel);
            ui.ctx().request_repaint();
        }
        self.barring_ui(ui.ctx(), host, r.rect);
    }

    /// The tool's window.
    fn barring_ui(&mut self, ctx: &egui::Context, host: &Host, view: egui::Rect) {
        const WIDE: f32 = 360.0;
        // (What is said and the buttons: always seen.)
        const REST: f32 = 320.0;
        let (Some(b), Some(from)) = (&mut self.barring, &mut self.foundation) else {
            return;
        };
        let mut pressed = None;
        let mut pick = None;
        egui::Window::new(SET_BARS)
            .id(egui::Id::new("foundation-barring"))
            .collapsible(false)
            .resizable(false)
            // (By its right side: the feet are in the middle of the view.)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(view.right_top() + egui::vec2(-10.0, 40.0))
            .default_width(WIDE)
            .show(ctx, |ui| {
                ui.set_max_width(WIDE);
                let more = b.p.corners().said(MORE);
                tool_window::intro(ui, INTRO, &more, "foundation-barring", || {
                    (host.guide)(BARS_GUIDE)
                });
                ui.horizontal_wrapped(|ui| {
                    for on in ALL.into_iter().filter(|on| on.table(&b.had).is_some()) {
                        if ui
                            .radio(b.on == Some(on), b.p.corners().said(on.name()))
                            .clicked()
                        {
                            pick = Some(on);
                        }
                    }
                });
                if let Some(on) = b.on
                    && let Some((way, _)) = on.table(&b.had)
                {
                    ui.separator();
                    if at(&b.had, &way).is_some() {
                        ui.weak("It has bars already: they are changed");
                    }
                    let room = (view.height() - REST).max(120.0);
                    egui::ScrollArea::vertical()
                        .id_salt("foundation-barring")
                        .max_height(room)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if form_at(ui, &mut b.p, on.parts(), &way) {
                                ui.ctx().request_repaint();
                            }
                        });
                }
                if from.drawn_early() {
                    ui.weak(
                        "The bars are drawn once all is there that the page Measures lists as \
                         needed",
                    );
                }
                let why = b.why_not();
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
        if let Some(on) = pick {
            b.pick(on);
            ctx.request_repaint();
        }
        if let Some(library) = b.p.editing.wants.take() {
            from.editing.wants = Some(library);
            self.page = crate::pages::Page::Foundation;
        }
        match pressed {
            Some(Pressed::Action) => {
                b.tidy();
                let text = b.p.doc.plain().parse::<DocumentMut>();
                from.doc.end();
                let done = from.doc.edit(SET_BARS, None, |d| {
                    *d = text.map_err(|e| e.to_string())?;
                    Ok(())
                });
                from.follow();
                self.said = done.err().map(|e| (format!("Not set: {e}"), true));
                self.page = crate::pages::Page::Foundation;
                self.barring = None;
            }
            Some(Pressed::Cancel) => self.barring = None,
            None => return,
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: &str = "id = \"f\"\n[footing]\nlength = \"2 m\"\nwidth = \"2 m\"\npad_height = \
         \"0.6 m\"\nchimney_width = \"0.6 m\"\ndepth = \"1.6 m\"  # as drawn\n[concrete]\ndensity \
         = \"2400 kg/m3\"\n";
    const FEET: [[f64; 3]; 1] = [[0.0; 3]];

    fn set(b: &mut Barring, way: &str, v: &str) {
        b.change(|d| tree::set(d, way, v.into()));
    }

    /// Each face leads to the bars behind it; the ground's fill to none.
    #[test]
    fn a_face_leads_to_its_bars() {
        let f = FoundationType::parse(PAD).unwrap();
        let bodies = f.bodies(&FEET, None);
        let pad = (bodies.iter())
            .find_map(|b| match (b.part, b.shape) {
                (Of::Pad, Shape::Box { min, max }) => Some((min[2], max[2])),
                _ => None,
            })
            .unwrap();
        let side = |z: f64| met(&bodies, [9.0, 0.1, z], [-1.0, 0.0, 0.0]).map(|m| m.on);
        assert_eq!(side(pad.0 + 0.1), Some(On::Below));
        assert_eq!(side(pad.1 - 0.1), Some(On::Above));
        assert_eq!(side(pad.1 + 0.2), Some(On::Chimney));
        assert_eq!(side(pad.0 - 0.1), None);
        let down = met(&bodies, [0.9, 0.9, 9.0], [0.0, 0.0, -1.0]);
        assert_eq!(down.unwrap().on, On::Above);
        let up = met(&bodies, [0.0, 0.0, -9.0], [0.0, 0.0, 1.0]);
        assert_eq!(up.unwrap().on, On::Below);
    }

    /// Only what was typed goes into the file; the rest of it stays.
    #[test]
    fn what_is_left_empty_is_taken_out() {
        let from = Picked::new(PAD.to_owned());
        assert!(from.read.is_ok(), "{:?}", from.read);
        let mut b = Barring::new(&from).unwrap();
        assert_eq!(b.why_not().unwrap(), "Click a face first");
        b.pick(On::Chimney);
        assert!(b.p.value("footing.chimney_bars").is_some());
        assert!(b.why_not().unwrap().starts_with("Still needed: "));
        b.pick(On::Below);
        assert!(b.p.value("footing.chimney_bars").is_none());
        assert!(b.p.value("footing.pad_bars.below_along").is_some());
        set(&mut b, "footing.pad_bars.cover", "50 mm");
        set(&mut b, "footing.pad_bars.below_along.diameter", "16 mm");
        assert!(b.why_not().unwrap().starts_with("Still needed: "));
        set(&mut b, "footing.pad_bars.below_along.spacing", "150 mm");
        assert_eq!(b.why_not(), None, "{:?}", b.p.read);
        b.pick(On::Above);
        assert!(b.why_not().is_some());
        // The pad changed meanwhile: the bars stay.
        let wider = Picked::new(PAD.replace("width = \"2 m\"", "width = \"3 m\""));
        assert!(b.follow(&wider));
        b.tidy();
        assert_eq!(b.why_not(), None);
        let text = b.p.doc.plain();
        assert!(text.contains("depth = \"1.6 m\"  # as drawn") && !text.contains("above"));
        assert!(text.contains("width = \"3 m\""), "{text}");
        let f = b.p.read.as_ref().unwrap();
        assert!(f.footing.as_ref().unwrap().pad_bars.is_some());
        // Of a block there is no pad.
        let block =
            "id = \"b\"\n[block]\nlength = 1\nwidth = 1\ndepth = 2\n[concrete]\ndensity = 2400\n";
        assert!(!b.follow(&Picked::new(block.to_owned())));
    }

    /// A pole in the ground has nothing to put bars in.
    #[test]
    fn only_concrete_takes_bars() {
        let pole = Picked::new("id = \"p\"\n[embedded]\ndepth = 2\n".to_owned());
        assert!(Barring::new(&pole).is_none());
    }
}
