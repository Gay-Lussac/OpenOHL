// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tool **Add a foundation**: a shape picked, seen under the real feet
//! before it is there, its measures set one after the other with the pointer
//! in the 3D view, or typed. No measure is proposed: one not given yet is
//! drawn as thin as a line. Nothing changes before Add.

use eframe::egui;
use egui::{Key, Modifiers, Pos2};
use ohl_foundation_model::bodies::Part as Of;
use ohl_foundation_model::foundation::FoundationType;
use ohl_ui::messages::error_label;
use ohl_ui::tool_window::{self, Keys, Pressed};

use crate::copying::START_FROM_A_COPY;
use crate::edit::form_at;
use crate::forms::{self, AS_THE_BEAM, NEW, Part, new_foundation, sizes};
use crate::handles::{Paper, stepped, words_beside, write, wrong};
use crate::lie::{Lie, lowest};
use crate::measures::{Measure, measures};
use crate::of_line::OfLine;
use crate::pages::{Then, Which};
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Kept, Picked, at, below, look, put};

/// Its name.
pub const ADD_A_FOUNDATION: &str = "Add a foundation";

/// Its section of the user guide.
pub const ADD_GUIDE: (&str, &str) = ("user-guide/foundations-app", "add-a-foundation");

const INTRO: &str = "Puts a new foundation under this structure's feet. Pick its shape, then set one \
     measure after the other: move the pointer in the 3D view and click, or type it here.";
const MORE: &str = "It is seen through and blue until it is added. A measure not given yet is \
     drawn as thin as a line: none is proposed, a pad's thickness neither: it is yours to give. \
     The pointer goes in the steps set on the page Measures, with Alt without them. All feet \
     stand on the same one, mirrored. Add puts it in place of the foundation picked, whose file \
     stays as it is; what else it needs (its id, what its concrete weighs, the fill) is asked \
     for on the page Measures. Nothing is calculated before Run, and nothing is written into a \
     file before Save.";

/// As thin as a line, m.
const THIN: f64 = 0.001;

/// A foundation being added.
pub(crate) struct Adding {
    /// Its shape's place in [`NEW`].
    shape: usize,
    p: Picked<FoundationType>,
    /// The next measure as the pointer has it: the way to it, and m.
    pointed: Option<(String, f64)>,
    /// Why the last click set nothing.
    why: Option<String>,
}

fn empty(shape: usize) -> Picked<FoundationType> {
    let new = &NEW[shape];
    let mut p = Picked::new(new_foundation(new.shape, new.more));
    p.editing.of = "adding";
    p
}

impl Adding {
    fn new(shape: usize) -> Self {
        Self {
            shape,
            p: empty(shape),
            pointed: None,
            why: None,
        }
    }

    /// Another shape; the measures both have stay.
    fn take_shape(&mut self, shape: usize) {
        // (A wide beam is as wide, as high and as deep as the pads it takes
        // the place of; a thin one between pads is another thing.)
        let [had, has] = [self.shape, shape].map(|k| NEW[k].by_its_beams());
        let before = std::mem::replace(self, Self::new(shape));
        for (way, _) in ways(shape) {
            let foot = AS_THE_BEAM.iter().find(|p| p[1] == way).map(|p| p[0]);
            let from = match foot {
                Some(foot) if has && !had => foot,
                Some(_) if had && !has => continue,
                _ => way.as_str(),
            };
            let Some(v) = before.p.value(from).and_then(crate::tree::value_of) else {
                continue;
            };
            let _ = (self.p.doc).edit("", None, |d| crate::tree::set(d, &way, v));
        }
        self.p.follow();
        self.feet_follow();
    }

    /// Where the beams alone bear, the feet are as wide, as high and as deep
    /// as they: typed once.
    fn feet_follow(&mut self) {
        if !NEW[self.shape].by_its_beams() {
            return;
        }
        for [foot, beam] in AS_THE_BEAM {
            let of = |p: &Picked<FoundationType>, way| p.value(way).and_then(crate::tree::value_of);
            let Some(v) = of(&self.p, beam) else { continue };
            let _ = (self.p.doc).edit("", None, |d| crate::tree::set(d, foot, v));
        }
        self.p.follow();
    }

    /// The measures it still needs, in the order they are asked for: the way
    /// to each and its name.
    fn needed(&self) -> Vec<(String, &'static str)> {
        let Some(values) = &self.p.values else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (table, _, parts) in sizes(self.shape) {
            let there = at(values, table).and_then(toml::Value::as_table);
            let nothing = toml::Table::new();
            let t = there.unwrap_or(&nothing);
            for part in parts {
                match part {
                    Part::One(f) if f.without.is_none() && !t.contains_key(f.key) => {
                        out.push((below(table, f.key), f.label));
                    }
                    Part::Either(e) => {
                        let one = self.p.editing.option(e, t, table);
                        let fields = e.options[one].1.iter();
                        for f in fields.filter(|f| !t.contains_key(f.key)) {
                            let name = if e.options[one].1.len() > 1 {
                                f.label
                            } else {
                                e.label
                            };
                            out.push((below(table, f.key), name));
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// It with what is given so far and the measure `pointed` at, the rest
    /// thin; for the drawing alone.
    fn ghost(&self, pointed: Option<&(String, f64)>) -> Option<FoundationType> {
        let mut values = self.p.values.clone()?;
        for (way, _) in self.needed() {
            if way.ends_with(".at") {
                continue;
            }
            let pointed = pointed.filter(|(w, _)| *w == way);
            put(&mut values, &way, pointed.map_or(THIN, |p| p.1).into());
        }
        if NEW[self.shape].by_its_beams() {
            for [foot, beam] in AS_THE_BEAM {
                if let Some(v) = at(&values, beam).cloned() {
                    put(&mut values, foot, v);
                }
            }
        }
        look::<FoundationType>(&values, &self.p.parts).1
    }

    /// Why it cannot be added yet.
    fn why_not(&self) -> Option<String> {
        if let Some(u) = self.p.editing.unread.values().next() {
            return Some(format!("\"{}\" does not read: {}", u.text, u.why));
        }
        if let Some((_, name)) = self.needed().first() {
            return Some(format!("Still needed: {name}"));
        }
        (wrong(&self.p).into_iter().next()).map(|w| format!("Cannot be: {w}"))
    }

    /// The foundation to be put in place, all of it one step.
    pub fn made(self) -> Option<Picked<FoundationType>> {
        let new = &NEW[self.shape];
        let mut p = Picked::new(new_foundation(new.shape, new.more));
        let text = self.p.doc.plain().parse::<toml_edit::DocumentMut>().ok()?;
        (p.doc.edit(ADD_A_FOUNDATION, None, |d| {
            *d = text;
            Ok(())
        }))
        .ok()?;
        p.follow();
        Some(p)
    }
}

/// The ways to all measures of a shape, and whether each is needed.
fn ways(shape: usize) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for (table, _, parts) in sizes(shape) {
        for part in parts {
            match part {
                Part::One(f) => out.push((below(table, f.key), f.without.is_none())),
                Part::Either(e) => {
                    let all = e.options.iter().flat_map(|o| o.1);
                    out.extend(all.map(|f| (below(table, f.key), true)));
                }
                _ => {}
            }
        }
    }
    out
}

/// Why the shape cannot stand under `feet`.
fn unfit(shape: usize, feet: &[[f64; 3]]) -> Option<String> {
    let new = &NEW[shape];
    unfit_table(new.shape, new.framed(), feet)
}

/// Why a foundation whose measures are in `table`, tied by beams where
/// `frame`, cannot stand under `feet`.
pub(crate) fn unfit_table(table: &str, frame: bool, feet: &[[f64; 3]]) -> Option<String> {
    match table {
        "embedded" | "block" if feet.len() != 1 => Some(format!(
            "It carries a structure with one foot; this one has {}",
            feet.len()
        )),
        "slab" => (!ties(feet)).then(|| NO_RECTANGLE.to_owned()),
        _ if frame => (!ties(feet)).then(|| NO_RECTANGLE.to_owned()),
        _ => None,
    }
}

/// The shape to start with under `feet`.
fn first_for(feet: &[[f64; 3]]) -> Option<usize> {
    let of_a_pole = |k: &usize| matches!(NEW[*k].shape, "embedded" | "block");
    (0..NEW.len()).find(|k| of_a_pole(k) == (feet.len() == 1) && unfit(*k, feet).is_none())
}

const NO_RECTANGLE: &str = "It ties four feet on the corners of a rectangle along and across the \
     line, all at one height; this structure's are not";

/// Whether one body can lie under all `feet`: as the drawing has it.
fn ties(feet: &[[f64; 3]]) -> bool {
    const SLAB: &str = "id = \"-\"\n[slab]\nlength = 1\nwidth = 1\npad_height = 1\nchimney_width = \
         1\ndepth = 1\n";
    toml::from_str::<FoundationType>(SLAB)
        .is_ok_and(|f| f.bodies(feet, None).iter().any(|b| b.part == Of::Slab))
}

impl FoundationPanel {
    /// Opens the tool Add a foundation: with the first shape that can stand
    /// under the feet, under a pole the first that is made for one.
    pub fn add_foundation(&mut self, host: &Host) {
        if self.adding.is_some() || host.feet.is_empty() {
            return;
        }
        self.close_tools();
        self.adding = first_for(&host.feet).map(Adding::new);
    }

    /// Whether the tool is open.
    pub fn is_adding(&self) -> bool {
        self.adding.is_some()
    }

    /// The foundation a tool is about to make, for the drawings.
    pub(crate) fn ghost(&self) -> Option<FoundationType> {
        if let Some(c) = &self.copying {
            return c.ghost();
        }
        if self.is_piling() {
            return self.piled();
        }
        let a = self.adding.as_ref()?;
        a.ghost(a.pointed.as_ref())
    }

    /// The tool over the 3D view: the next measure goes with the pointer, a
    /// click sets it.
    pub(crate) fn add_in_space(
        &mut self,
        ui: &mut egui::Ui,
        host: &Host,
        r: &egui::Response,
        paper: &dyn Paper,
    ) {
        let cm = self.settings.steps_cm();
        let next = self.next_size(host, r.hover_pos().filter(|_| self.ask.is_none()), paper);
        let Some(a) = &mut self.adding else { return };
        let free = ui.input(|i| i.modifiers.alt);
        let pointed = next.map(|(m, by)| {
            let value = stepped(&m, m.moved(by), if free { 0.0 } else { cm });
            (m, value)
        });
        let now = pointed.as_ref().map(|(m, v)| (m.way.clone(), *v));
        if a.pointed != now {
            a.pointed = now;
            ui.ctx().request_repaint();
        }
        if let (Some((m, value)), Some(at)) = (pointed, r.hover_pos()) {
            let kind = forms::field(FoundationType::FORM, &m.way).map(|f| f.kind);
            let text = kind.and_then(|k| forms::typed_as(k, value, ""));
            let text = text.unwrap_or_default();
            if r.clicked() {
                let known = wrong(&a.p);
                let field = format!("add {}", m.way);
                match write(&mut a.p, &m, text.as_str().into(), None, &field, &known) {
                    Ok(()) => {
                        a.why = None;
                        a.feet_follow();
                    }
                    Err(why) => {
                        a.p.doc.give_up(&field);
                        a.p.follow();
                        a.why = Some(format!("{}: {why}", m.name));
                    }
                }
                a.p.doc.end();
                a.pointed = None;
                ui.ctx().request_repaint();
            }
            let lines = [
                (format!("{}: {text}", m.name), None),
                (
                    "Click to set it".to_owned(),
                    Some(ui.visuals().weak_text_color()),
                ),
            ];
            words_beside(ui, r.rect, at, &lines);
        }
        self.adding_ui(ui.ctx(), host, r.rect);
    }

    /// The next measure the pointer sets, under the foot nearest to it, and
    /// how far the pointer has it.
    fn next_size(
        &self,
        host: &Host,
        pointer: Option<Pos2>,
        paper: &dyn Paper,
    ) -> Option<(Measure, f64)> {
        let a = self.adding.as_ref()?;
        let pointer = pointer?;
        // (From nothing, not from where the pointer had it.)
        let ghost = a.ghost(None)?;
        let ground = (self.ground.as_ref().and_then(Picked::shown))
            .map(|g| OfLine::on_terrain(host.of_line.as_ref(), g));
        let feet = &host.feet;
        let lie = Lie::new(ground.as_deref(), Some(&ghost), feet, lowest(feet));
        let all = measures(&ghost, &lie.bodies(&ghost, feet, host.pole), feet);
        let needed = a.needed();
        let way = &needed
            .iter()
            .find(|(w, _)| all.iter().any(|m| m.way == *w))?
            .0;
        (all.into_iter().filter(|m| m.way == *way))
            .filter_map(|m| {
                let far = paper.place(m.at)?.distance(pointer);
                let by = paper.pull(&m, pointer)?;
                // (To either side of the middle.)
                let by = if m.out[2] == 0.0 { by.abs() } else { by };
                Some((far, m, by))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, m, by)| (m, by))
    }

    /// The tool's window.
    fn adding_ui(&mut self, ctx: &egui::Context, host: &Host, view: egui::Rect) {
        const WIDE: f32 = 340.0;
        // (Its question first.)
        if self.ask.is_some() {
            return;
        }
        let Some(a) = &mut self.adding else { return };
        let mut pressed = None;
        let mut shape = a.shape;
        let mut copy = false;
        egui::Window::new(ADD_A_FOUNDATION)
            .id(egui::Id::new("foundation-adding"))
            .collapsible(false)
            .resizable(false)
            // (By its right side: the feet are in the middle of the view.)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(view.right_top() + egui::vec2(-10.0, 40.0))
            .default_width(WIDE)
            .show(ctx, |ui| {
                ui.set_max_width(WIDE);
                tool_window::intro(ui, INTRO, MORE, "foundation-adding", || {
                    (host.guide)(ADD_GUIDE)
                });
                for (k, new) in NEW.iter().enumerate() {
                    let why = unfit(k, &host.feet);
                    let r =
                        ui.add_enabled(why.is_none(), egui::RadioButton::new(shape == k, new.name));
                    let r = r.on_hover_text(new.when);
                    if r.on_disabled_hover_text(why.unwrap_or_default()).clicked() {
                        shape = k;
                    }
                }
                copy = ui
                    .button(format!("{START_FROM_A_COPY}\u{2026}"))
                    .on_hover_text("Another structure's foundation, or one of your own files")
                    .clicked();
                ui.separator();
                for (table, title, parts) in sizes(a.shape) {
                    if let Some(t) = title {
                        ui.add_space(4.0);
                        ui.strong(t);
                    }
                    if form_at(ui, &mut a.p, parts, table) {
                        a.why = None;
                        a.feet_follow();
                        ui.ctx().request_repaint();
                    }
                }
                if let Some(why) = &a.why {
                    error_label(ui, format!("Not set: {why}"));
                }
                let next = match a.needed().first() {
                    Some((way, name)) if way.ends_with(".at") => format!("Next: {name}, typed"),
                    Some((_, name)) => {
                        format!("Next: {name}. Move the pointer in the 3D view and click")
                    }
                    None => "All measures are set. Those that can stay empty say what is taken \
                             then"
                        .to_owned(),
                };
                ui.weak(next);
                let why = a.why_not();
                let ready = why.is_none();
                pressed = tool_window::buttons(ui, "Add", ready, why.as_deref(), Keys::Both);
                if !egui::Popup::is_any_open(ui.ctx()) {
                    let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
                    if key(Key::Escape) {
                        pressed = Some(Pressed::Cancel);
                    } else if ready && key(Key::Enter) {
                        pressed = Some(Pressed::Action);
                    }
                }
            });
        if shape != a.shape {
            a.take_shape(shape);
        }
        if copy {
            self.start_from_a_copy(host);
            ctx.request_repaint();
            return;
        }
        match pressed {
            Some(Pressed::Action) => self.leave(Which::Foundation, Then::Add),
            Some(Pressed::Cancel) => self.adding = None,
            None => return,
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEET: [[f64; 3]; 4] = [
        [3.0, 3.0, 0.0],
        [-3.0, 3.0, 0.0],
        [-3.0, -3.0, 0.0],
        [3.0, -3.0, 0.0],
    ];

    /// Every shape is drawn from the start, thin where nothing is given, and
    /// each measure it needs but the heads of piles is set with the pointer.
    #[test]
    fn every_measure_is_seen_before_it_is_given() {
        for (k, new) in NEW.iter().enumerate() {
            let name = new.name;
            let feet = match unfit(k, &FEET) {
                None => &FEET[..],
                Some(_) => &FEET[..1],
            };
            assert!(unfit(k, feet).is_none(), "{name}");
            let mut a = Adding::new(k);
            assert!(a.why_not().unwrap().starts_with("Still needed: "));
            let mut set = 0;
            loop {
                let needed = a.needed();
                let Some((way, _)) = needed.iter().find(|n| !n.0.ends_with(".at")) else {
                    break;
                };
                let ghost = a.ghost(None).unwrap();
                let all = measures(&ghost, &ghost.bodies(feet, Some(0.4)), feet);
                // (The hole of a pile has no face to drag: it is typed.)
                if way != "footing.pile.0.diameter" {
                    let m = all.iter().find(|m| m.way == *way);
                    let m = m.unwrap_or_else(|| panic!("{name}: {way}"));
                    assert!((m.value - THIN).abs() < 1e-9, "{way}: {}", m.value);
                }
                let _ = (a.p.doc).edit("", None, |d| crate::tree::set(d, way, "0.5 m".into()));
                a.p.follow();
                set += 1;
            }
            assert!(set >= 1, "{name}");
            assert!(a.ghost(None).is_some());
        }
    }

    /// Another shape keeps what both have; all of it is one step once added.
    #[test]
    fn another_shape_keeps_the_measures_it_has_too() {
        let mut a = Adding::new(0);
        for (way, v) in [("width", "2 m"), ("depth", "1.5 m")] {
            let way = below("footing", way);
            a.p.doc
                .edit("", None, |d| crate::tree::set(d, &way, v.into()))
                .unwrap();
        }
        a.p.follow();
        a.take_shape(5);
        assert_eq!(a.p.value("footing.width").unwrap().as_str(), Some("2 m"));
        assert!(a.needed().iter().any(|n| n.0 == "footing.pile.0.at"));
        a.take_shape(7);
        assert_eq!(a.needed().len(), 3, "nothing of a pad is a block's");
        a.take_shape(0);
        let p = a.made();
        // (Nothing given: nothing was changed.)
        assert!(p.unwrap().doc.undo_name().is_none());
    }

    /// The three usual ones: the sizes set for one are there for the next.
    #[test]
    fn pads_and_beams_hand_over_their_sizes() {
        let set = |a: &mut Adding, way: &str, v: &str| {
            (a.p.doc)
                .edit("", None, |d| crate::tree::set(d, way, v.into()))
                .unwrap();
            a.p.follow();
            a.feet_follow();
        };
        let value = |a: &Adding, way: &str| {
            (a.p.value(way).and_then(toml::Value::as_str)).map(str::to_owned)
        };
        let mut a = Adding::new(0);
        for (way, v) in [
            ("width", "2 m"),
            ("length", "2 m"),
            ("pad_height", "0.8 m"),
            ("depth", "1.5 m"),
            ("chimney_width", "0.6 m"),
        ] {
            set(&mut a, &below("footing", way), v);
        }
        for shape in [1, 2] {
            a.take_shape(shape);
            assert_eq!(value(&a, "frame.width").as_deref(), Some("2 m"));
            assert_eq!(value(&a, "frame.height").as_deref(), Some("0.8 m"));
            assert_eq!(value(&a, "frame.underside").as_deref(), Some("1.5 m"));
            assert!(a.needed().is_empty(), "{:?}", a.needed());
        }
        set(&mut a, "frame.width", "2.6 m");
        // Pads tied by thin beams: no thin beam is made of a wide one.
        a.take_shape(3);
        assert_eq!(value(&a, "footing.width").as_deref(), Some("2.6 m"));
        assert_eq!(value(&a, "frame.width"), None);
        a.take_shape(0);
        assert_eq!(value(&a, "footing.length").as_deref(), Some("2.6 m"));
        assert_eq!(value(&a, "footing.pad_height").as_deref(), Some("0.8 m"));
    }

    #[test]
    fn a_shape_says_why_it_cannot_stand_there() {
        let first = |feet: &[[f64; 3]]| first_for(feet).map(|k| NEW[k].name);
        assert_eq!(first(&FEET), Some("One footing for each foot"));
        assert_eq!(first(&FEET[..1]), Some("Pole in the ground"));
        let whole = |k: usize, feet: &[[f64; 3]]| unfit(k, feet).is_none();
        assert!((0..6).all(|k| whole(k, &FEET)) && !whole(6, &FEET) && !whole(7, &FEET));
        assert!((6..8).all(|k| whole(k, &FEET[..1])) && !(1..5).any(|k| whole(k, &FEET[..1])));
        let mut off = FEET;
        off[0][0] = 4.0;
        assert!(whole(0, &off) && whole(5, &off) && !(1..5).any(|k| whole(k, &off)));
    }

    /// Feet that bear by their beams: the beam is typed once, a changed one
    /// takes them along, and what is made has them.
    #[test]
    fn the_feet_are_as_wide_as_their_beam() {
        for k in [1, 2] {
            let mut a = Adding::new(k);
            for (way, v) in [
                ("frame.width", "2 m"),
                ("frame.underside", "3.5 m"),
                ("frame.height", "1 m"),
                ("footing.chimney_width", "0.7 m"),
                ("frame.width", "2.4 m"),
            ] {
                a.p.doc
                    .edit("", None, |d| crate::tree::set(d, way, v.into()))
                    .unwrap();
                a.p.follow();
                a.feet_follow();
            }
            assert!(a.why_not().is_none(), "{:?}", a.why_not());
            let made = a.made().unwrap();
            for (way, v) in [
                ("footing.width", "2.4 m"),
                ("footing.length", "2.4 m"),
                ("footing.pad_height", "1 m"),
                ("footing.depth", "3.5 m"),
            ] {
                assert_eq!(made.value(way).unwrap().as_str(), Some(v), "{way}");
            }
            assert_eq!(made.value("frame.ties").is_some(), k == 1);
        }
    }
}
