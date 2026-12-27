// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tool **Add micropiles**: heads set by clicks on the pad's plan, or
//! typed: one by one, in a row, or in a ring round the pad's middle. A click
//! writes into the same fields one types in. Piles that lean each another
//! way are rows of their own in the file. No number, spacing, lean or length
//! is proposed; nothing changes before Add.

use std::hash::{DefaultHasher, Hash, Hasher};

use eframe::egui;
use egui::{Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, Stroke, pos2, vec2};
use ohl_core::units::{Angle, Length};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::piles::PileRow;
use ohl_ui::messages::error_label;
use ohl_ui::tool_window::{self, Keys, Pressed};
use toml_edit::DocumentMut;

use crate::edit::{form_at, text_field};
use crate::forms::{self, Kind};
use crate::handles::wrong;
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Kept, Picked, at, below, look, put};
use crate::tree;

/// Its name.
pub const ADD_MICROPILES: &str = "Add micropiles";

/// Its section of the user guide.
pub const PILES_GUIDE: (&str, &str) = ("user-guide/foundations-app", "add-micropiles");

const INTRO: &str =
    "Puts micropiles under the pad. Click where their heads are on the plan, or type it.";
const MORE: &str = "The plan is the pad seen from above: up is ahead along the line, right is across it. \
     It is the pad of the leg ahead on the right; the others get the same piles, mirrored. Clicks go \
     in the steps set on the page Measures, with Alt without them. In a row: a click for the first \
     head, one for the last. In a ring: one click for its radius and where it begins. Nothing is \
     proposed: how many, how far apart, how they lean, how long they are and what their steel and \
     grout carry is yours to give, once for all of them. The strengths and the casing can also be \
     given later, on the page Measures; what is not given is not counted. The whole foundation is \
     drawn blue until they are added. Piles that lean each another way are rows of their own, all \
     with the same values. Nothing is calculated before Run, and nothing is written into a file before Save.";

/// Where the rows of piles are.
const ROWS: &str = "footing.pile";

/// No more at once.
const MOST: usize = 100;

/// As thin as a line, m.
const THIN: f64 = 0.001;

/// The plan's height, px.
const HIGH: f32 = 250.0;

const NEW: Color32 = Color32::from_rgb(60, 130, 240);

/// How the heads are set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Way {
    One,
    Row,
    Ring,
}

const WAYS: [(Way, &str); 3] = [
    (Way::One, "One by one"),
    (Way::Row, "In a row"),
    (Way::Ring, "In a ring"),
];

/// What is typed, or written by a click.
#[derive(Debug, Clone, Default, Hash)]
struct Typed {
    heads: String,
    number: String,
    spacing: String,
    first: String,
    last: String,
    radius: String,
    begins: String,
    rake: String,
    towards: String,
}

/// Heads that cannot be all yet: those that can be drawn, and why.
type Short = (Vec<[f64; 2]>, String);

/// The plan as last drawn.
#[derive(Debug, Clone, Copy)]
struct Plan {
    middle: Pos2,
    /// px for a metre.
    scale: f32,
}

impl Plan {
    /// The pad `pad` m across and along, in `room`.
    #[allow(clippy::cast_possible_truncation)]
    fn new(room: Rect, pad: [f64; 2]) -> Self {
        let [across, along] = pad.map(|v| v.max(0.01) as f32);
        Self {
            middle: room.center(),
            scale: (room.width() / across).min(room.height() / along),
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn place(&self, [x, y]: [f64; 2]) -> Pos2 {
        self.middle + vec2(x as f32, -y as f32) * self.scale
    }

    /// The place under `p`, in steps of `cm` (0: to the mm).
    fn at(&self, p: Pos2, cm: f64) -> [f64; 2] {
        let step = if cm > 0.0 { cm / 100.0 } else { 0.001 };
        let v = (p - self.middle) / self.scale;
        [f64::from(v.x), f64::from(-v.y)].map(|v| (v / step).round() * step)
    }
}

/// What the tool comes to as it stands.
#[derive(Default)]
struct Planned {
    heads: Vec<[f64; 2]>,
    /// The way each leans to, rad (none: upright).
    towards: Vec<Option<f64>>,
    /// How many rows they are.
    rows: usize,
    /// Why they cannot be added yet.
    why: Option<String>,
    /// What they need besides.
    later: Vec<String>,
    /// The foundation with them.
    ghost: Option<FoundationType>,
}

/// Micropiles being added.
pub(crate) struct Piling {
    way: Way,
    typed: Typed,
    /// Each leans away from the pad's middle.
    away: bool,
    /// The row the values are taken from (none: they are typed here).
    like: Option<usize>,
    /// The foundation picked, with one more row: what all new piles have.
    p: Picked<FoundationType>,
    /// The foundation picked, as it was then.
    of: FoundationType,
    text: String,
    stamp: u64,
    was_wrong: Vec<String>,
    /// Where the pointer has the next head, m.
    pointed: Option<[f64; 2]>,
    plan: Option<Plan>,
    planned: (u64, Planned),
}

/// A quantity typed, in SI units (none: nothing typed).
fn typed(what: &str, text: &str, of: &'static forms::Unit) -> Result<Option<f64>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let read = forms::read(Kind::Quantity(of), text, "").map_err(|e| format!("{what}: {e}"))?;
    let read = read.as_str().unwrap_or_default();
    let length = read.parse::<Length>().map(Length::si).ok();
    Ok(length.or_else(|| read.parse::<Angle>().map(Angle::si).ok()))
}

/// Heads typed as a row of the file has them.
fn heads(what: &str, text: &str) -> Result<Vec<[f64; 2]>, String> {
    let read = forms::read(Kind::Heads(&forms::M), text, "").map_err(|e| format!("{what}: {e}"))?;
    let all = read.as_array().into_iter().flatten();
    let one = |v: Option<&toml_edit::Value>| {
        let v = v.and_then(toml_edit::Value::as_str)?;
        v.parse::<Length>().map(Length::si).ok()
    };
    Ok(all
        .filter_map(|h| Some([one(h.as_array()?.get(0))?, one(h.as_array()?.get(1))?]))
        .collect())
}

/// One head typed (none: nothing typed).
fn head(what: &str, text: &str) -> Result<Option<[f64; 2]>, String> {
    let all = heads(what, text)?;
    match all[..] {
        [] => Ok(None),
        [one] => Ok(Some(one)),
        _ => Err(format!("{what}: one place, across the line and along it")),
    }
}

/// To the mm.
fn mm(v: f64) -> f64 {
    // (No -0.)
    (v * 1000.0).round() / 1000.0 + 0.0
}

fn metres(v: f64) -> String {
    forms::typed_as(forms::length(), mm(v), "").unwrap_or_default()
}

fn written(head: [f64; 2]) -> String {
    head.map(metres).join(", ")
}

/// The way from the pad's middle to `head`, rad clockwise from ahead, to a
/// tenth of a degree (none: it is the middle).
fn away([x, y]: [f64; 2]) -> Option<f64> {
    (x.hypot(y) > 1e-6).then(|| {
        let deg = x.atan2(y).to_degrees().rem_euclid(360.0);
        ((deg * 10.0).round() / 10.0).rem_euclid(360.0).to_radians()
    })
}

impl Typed {
    /// The heads all this comes to, the next one where the pointer is.
    fn laid(&self, way: Way, pointed: Option<[f64; 2]>) -> Result<Vec<[f64; 2]>, Short> {
        let none = |why: String| (Vec::new(), why);
        let needed = |what: &str| format!("Still needed: {what}");
        let number = |drawn: &[[f64; 2]]| {
            let short = |why: String| (drawn.to_vec(), why);
            let text = self.number.trim();
            if text.is_empty() {
                return Err(short(needed("Number")));
            }
            match text.parse::<usize>() {
                Ok(n) if (2..=MOST).contains(&n) => Ok(n),
                _ => Err(short(format!("Number: a whole number from 2 to {MOST}"))),
            }
        };
        #[allow(clippy::cast_precision_loss)]
        let real = |n: usize| n as f64;
        match way {
            Way::One => {
                let mut all = heads("Heads", &self.heads).map_err(none)?;
                if all.is_empty() && pointed.is_none() {
                    return Err(none(needed("Heads")));
                }
                all.extend(pointed);
                Ok(all)
            }
            Way::Row => {
                let first = head("First head", &self.first).map_err(none)?;
                let last = head("Last head", &self.last).map_err(none)?;
                let spacing = typed("Spacing", &self.spacing, &forms::M).map_err(none)?;
                let (first, last) = match (first, last) {
                    (Some(a), b) => (a, b.or(pointed)),
                    (None, b) => (pointed.ok_or_else(|| none(needed("First head")))?, b),
                };
                let Some(last) = last else {
                    return Err((vec![first], needed("Last head")));
                };
                let n = number(&[first, last])?;
                let way = [0, 1].map(|i| last[i] - first[i]);
                let long = way[0].hypot(way[1]);
                if long < 1e-6 {
                    let why = "The first and the last head are at one place";
                    return Err((vec![first], why.to_owned()));
                }
                let step = match spacing {
                    Some(s) if s > 0.0 => s,
                    Some(_) => return Err((vec![first, last], "Spacing: above 0".to_owned())),
                    None => long / real(n - 1),
                };
                Ok((0..n)
                    .map(|k| [0, 1].map(|i| mm(first[i] + way[i] / long * step * real(k))))
                    .collect())
            }
            Way::Ring => {
                let radius = typed("Radius", &self.radius, &forms::M).map_err(none)?;
                let begins = typed("Begins at", &self.begins, &forms::DEG).map_err(none)?;
                let (radius, begins) = match (radius, pointed) {
                    (Some(r), _) if r > 0.0 => (r, begins.unwrap_or(0.0)),
                    (Some(_), _) => return Err(none("Radius: above 0".to_owned())),
                    (None, Some(p)) => (p[0].hypot(p[1]), whole(p)),
                    (None, None) => return Err(none(needed("Radius"))),
                };
                let on = |a: f64| [mm(radius * a.sin()), mm(radius * a.cos())];
                let n = number(&[on(begins)])?;
                let turn = std::f64::consts::TAU / real(n);
                Ok((0..n).map(|k| on(begins + turn * real(k))).collect())
            }
        }
    }

    /// The way each of `heads` leans to.
    fn leans(&self, away_all: bool, heads: &[[f64; 2]]) -> Result<Vec<Option<f64>>, String> {
        let rake = typed("Leans by", &self.rake, &forms::DEG)?.unwrap_or(0.0);
        if rake == 0.0 {
            return Ok(vec![None; heads.len()]);
        }
        if away_all {
            let all: Option<Vec<_>> = heads.iter().map(|h| away(*h).map(Some)).collect();
            return all.ok_or_else(|| {
                "A pile at the pad's middle has no way that leads away from it".to_owned()
            });
        }
        let one = typed("Leans towards", &self.towards, &forms::DEG)?;
        let one = one.ok_or("Still needed: Leans towards")?;
        Ok(vec![Some(one); heads.len()])
    }

    /// A click at `p`, `near`: heads as near as this are the same.
    fn click(&mut self, way: Way, p: [f64; 2], near: f64) {
        match way {
            Way::One => {
                let mut all = heads("", &self.heads).unwrap_or_default();
                let before = all.len();
                all.retain(|h| (h[0] - p[0]).hypot(h[1] - p[1]) >= near);
                if all.len() == before {
                    all.push(p);
                }
                let all: Vec<String> = all.into_iter().map(written).collect();
                self.heads = all.join("; ");
            }
            Way::Row if self.first.trim().is_empty() => self.first = written(p),
            Way::Row if self.last.trim().is_empty() => self.last = written(p),
            Way::Row => {
                self.first = written(p);
                self.last.clear();
            }
            Way::Ring => {
                self.radius = metres(p[0].hypot(p[1]));
                self.begins = format!("{} deg", whole(p).to_degrees().round());
            }
        }
    }
}

/// The way from the pad's middle to `p`, rad, to a whole degree.
fn whole(p: [f64; 2]) -> f64 {
    let deg = p[0].atan2(p[1]).to_degrees().rem_euclid(360.0);
    (deg.round() % 360.0).to_radians()
}

/// What stands in the row `like` of `of` that other piles can have too.
fn alike(of: &toml::Table, like: Option<usize>) -> toml::Table {
    let row = like.and_then(|k| at(of, &below(ROWS, k))?.as_table().cloned());
    let mut row = row.unwrap_or_default();
    for own in ["name", "at", "rake", "towards"] {
        row.remove(own);
    }
    row
}

impl Piling {
    /// For the foundation `from` (none: it has no pad to put piles under).
    fn new(from: &Picked<FoundationType>) -> Option<Self> {
        let of = from.drawn()?.clone();
        of.footing.as_ref()?;
        let mut out = Self {
            way: Way::Row,
            typed: Typed::default(),
            away: false,
            like: None,
            p: from.beside(),
            text: from.doc.plain().to_owned(),
            stamp: from.stamp,
            was_wrong: wrong(from),
            of,
            pointed: None,
            plan: None,
            planned: Default::default(),
        };
        out.p.editing.of = "piling";
        out.take(toml::Table::new());
        Some(out)
    }

    /// The place the new rows begin at.
    fn row(&self) -> usize {
        self.of.footing.as_ref().map_or(0, |f| f.piles.len())
    }

    /// `row` as what all new piles have.
    fn take(&mut self, row: toml::Table) {
        self.p.editing.forget();
        let text = self.text.parse::<DocumentMut>();
        let _ = (self.p.doc).edit("", None, |d| {
            *d = text.map_err(|e| e.to_string())?;
            let row = tree::table_of(&row).ok_or("a value of no kind known")?;
            tree::add_row(d, ROWS, row).map(|_| ())
        });
        self.p.follow();
    }

    /// The foundation picked was changed meanwhile: the piles stay as they
    /// are set. False: it has no pad any more.
    fn follow(&mut self, from: &Picked<FoundationType>) -> bool {
        if self.stamp == from.stamp {
            return true;
        }
        let row = below(ROWS, self.row());
        let row = self.p.value(&row).and_then(toml::Value::as_table).cloned();
        let Some(of) = from.drawn().filter(|f| f.footing.is_some()) else {
            return false;
        };
        self.of = of.clone();
        from.doc.plain().clone_into(&mut self.text);
        self.stamp = from.stamp;
        self.was_wrong = wrong(from);
        self.like = self.like.filter(|k| *k < self.row());
        self.take(row.unwrap_or_default());
        true
    }

    /// The rows of the file these piles are.
    fn rows(&self, heads: &[[f64; 2]], towards: &[Option<f64>]) -> Vec<toml::Table> {
        let row = below(ROWS, self.row());
        let all = self.p.value(&row).and_then(toml::Value::as_table).cloned();
        let all = all.unwrap_or_default();
        let mut groups: Vec<(Option<f64>, Vec<[f64; 2]>)> = Vec::new();
        for (h, t) in heads.iter().zip(towards) {
            match groups.iter_mut().find(|g| g.0 == *t) {
                Some(g) => g.1.push(*h),
                None => groups.push((*t, vec![*h])),
            }
        }
        let many = groups.len() > 1;
        let rake = forms::read(Kind::Quantity(&forms::DEG), &self.typed.rake, "");
        let rake = rake.ok().and_then(|v| Some(v.as_str()?.to_owned()));
        let one = |(k, (towards, heads)): (usize, (Option<f64>, Vec<[f64; 2]>))| {
            let mut out = toml::Table::new();
            if let Some(name) = all.get("name").and_then(toml::Value::as_str) {
                let name = if many {
                    format!("{name} {}", k + 1)
                } else {
                    name.to_owned()
                };
                out.insert("name".into(), name.into());
            }
            let place = |h: [f64; 2]| toml::Value::from(h.map(metres).to_vec());
            let heads: Vec<toml::Value> = heads.into_iter().map(place).collect();
            out.insert("at".into(), heads.into());
            if let (Some(t), Some(rake)) = (towards, &rake) {
                out.insert("rake".into(), rake.as_str().into());
                let t = forms::typed_as(Kind::Quantity(&forms::DEG), t, "");
                out.insert("towards".into(), t.unwrap_or_default().into());
            }
            for (key, v) in &all {
                out.entry(key.clone()).or_insert_with(|| v.clone());
            }
            out
        };
        groups.into_iter().enumerate().map(one).collect()
    }

    /// What it comes to with the pointer's place in it, or without.
    fn plan(&self, pointed: Option<[f64; 2]>) -> Planned {
        let mut out = Planned::default();
        let laid = self.typed.laid(self.way, pointed);
        (out.heads, out.why) = match laid {
            Ok(all) => (all, None),
            Err((some, why)) => (some, Some(why)),
        };
        match self.typed.leans(self.away, &out.heads) {
            Ok(all) => out.towards = all,
            Err(why) => {
                out.towards = vec![None; out.heads.len()];
                out.why = out.why.or(Some(why));
            }
        }
        if let Some(u) = self.p.editing.unread.values().next() {
            out.why = Some(format!("\"{}\" does not read: {}", u.text, u.why));
        }
        if out.heads.is_empty() {
            return out;
        }
        let rows = self.rows(&out.heads, &out.towards);
        out.rows = rows.len();
        let mut q = self.p.beside();
        // (Without the row that has no heads.)
        let text = self.text.parse::<DocumentMut>();
        let put_in = q.doc.edit("", None, |d| {
            *d = text.map_err(|e| e.to_string())?;
            add(d, &rows)
        });
        if let Err(e) = put_in {
            out.why = Some(e);
            return out;
        }
        q.follow();
        // (A measure the drawing needs, or one that can wait.)
        let mut values = q.values.clone().unwrap_or_default();
        let own = |way: &str| {
            let rest = way.strip_prefix(ROWS)?.strip_prefix('.')?;
            let (k, key) = rest.split_once('.')?;
            (k.parse::<usize>().ok()? >= self.row()).then(|| key.to_owned())
        };
        let mut drawn = None;
        for (way, name) in &q.looked.missing {
            let Some(key) = own(way) else { continue };
            if ["length", "diameter"].contains(&key.as_str()) {
                put(&mut values, way, THIN.into());
                drawn = drawn.or_else(|| Some(format!("Still needed: {name}")));
            } else {
                // (A casing has a length of its own.)
                let name = match key.strip_prefix("casing.") {
                    Some(_) => format!("{name} of the casing"),
                    None => name.clone(),
                };
                if !out.later.contains(&name) {
                    out.later.push(name);
                }
            }
        }
        let bad = (wrong(&q).into_iter()).find(|w| !self.was_wrong.contains(w));
        out.why = (out.why.or(drawn)).or_else(|| bad.map(|w| format!("Cannot be: {w}")));
        out.ghost = look::<FoundationType>(&values, &q.parts).1;
        out
    }

    /// What it comes to now, anew only where something changed.
    fn now(&mut self) -> &Planned {
        let mut h = DefaultHasher::new();
        (&self.typed, self.way, self.away, self.p.stamp).hash(&mut h);
        self.p.editing.unread.len().hash(&mut h);
        self.pointed.map(|p| p.map(f64::to_bits)).hash(&mut h);
        // (Never 0, that of nothing planned yet.)
        let key = h.finish().max(1);
        if self.planned.0 != key {
            self.planned = (key, self.plan(self.pointed));
        }
        &self.planned.1
    }

    /// Whether a click at the pointer's place sets a head not set yet.
    fn takes_more(&self) -> bool {
        match self.way {
            Way::One => true,
            Way::Row => self.typed.first.trim().is_empty() || self.typed.last.trim().is_empty(),
            Way::Ring => self.typed.radius.trim().is_empty(),
        }
    }
}

/// `rows` behind those there.
fn add(d: &mut DocumentMut, rows: &[toml::Table]) -> Result<(), String> {
    for row in rows {
        let row = tree::table_of(row).ok_or("a value of no kind known")?;
        tree::add_row(d, ROWS, row)?;
    }
    Ok(())
}

impl FoundationPanel {
    /// Opens the tool Add micropiles, for the foundation picked.
    pub fn add_micropiles(&mut self) {
        let Some(p) = &self.foundation else { return };
        match Piling::new(p) {
            Some(t) => {
                self.close_tools();
                self.said = None;
                self.piling = Some(t);
            }
            None => {
                let why = "Micropiles go under a pad: give its length, width and heights first";
                self.said = Some((why.to_owned(), true));
            }
        }
    }

    /// Whether the tool is open.
    pub fn is_piling(&self) -> bool {
        self.piling.is_some()
    }

    /// The foundation with the piles being added.
    pub(crate) fn piled(&self) -> Option<FoundationType> {
        self.piling.as_ref()?.planned.1.ghost.clone()
    }

    /// Where a head at `at` (m, across and along) is on the plan on the
    /// screen (none: it is not shown).
    pub fn plan_at(&self, at: [f64; 2]) -> Option<Pos2> {
        Some(self.piling.as_ref()?.plan?.place(at))
    }

    /// The tool's window.
    pub(crate) fn piling_ui(&mut self, ctx: &egui::Context, host: &Host, view: Rect) {
        const WIDE: f32 = 360.0;
        // (The plan, what is said and the buttons: always seen.)
        const REST: f32 = 590.0;
        let cm = self.settings.steps_cm();
        let (Some(t), Some(p)) = (&mut self.piling, &mut self.foundation) else {
            self.piling = None;
            return;
        };
        if !t.follow(p) {
            self.piling = None;
            return;
        }
        let mut pressed = None;
        egui::Window::new(ADD_MICROPILES)
            .id(egui::Id::new("foundation-piling"))
            .collapsible(false)
            .resizable(false)
            .default_pos(view.left_top() + vec2(60.0, 4.0))
            .default_width(WIDE)
            .show(ctx, |ui| {
                ui.set_max_width(WIDE);
                tool_window::intro(ui, INTRO, MORE, "foundation-piling", || {
                    (host.guide)(PILES_GUIDE)
                });
                ui.horizontal(|ui| {
                    for (way, name) in WAYS {
                        ui.radio_value(&mut t.way, way, name);
                    }
                });
                t.plan_ui(ui, cm, host.feet.len() > 1);
                // (So that it is never pushed up: the plan stays under the pointer.)
                let room = (view.height() - REST).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("foundation-piling")
                    .max_height(room)
                    .auto_shrink([false, true])
                    .show(ui, |ui| t.fields(ui));
                let n = t.now();
                if let Some(said) = n.said() {
                    ui.weak(said);
                }
                if !n.later.is_empty() {
                    let later = n.later.join(", ");
                    ui.weak(format!("Asked for on the page Measures: {later}"));
                }
                let why = n.why.clone();
                match &why {
                    Some(w) if w.starts_with("Still needed") => {
                        ui.weak(w);
                    }
                    Some(w) => {
                        error_label(ui, w);
                    }
                    None => {}
                }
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
        if let Some(library) = t.p.editing.wants.take() {
            p.editing.wants = Some(library);
        }
        match pressed {
            Some(Pressed::Action) => self.take_piles(),
            Some(Pressed::Cancel) => self.piling = None,
            None => return,
        }
        ctx.request_repaint();
    }

    /// Writes the piles into the foundation picked, as one step.
    fn take_piles(&mut self) {
        let (Some(t), Some(p)) = (&mut self.piling, &mut self.foundation) else {
            return;
        };
        // (What the pointer is over is not set.)
        let n = t.plan(None);
        if n.why.is_some() {
            return;
        }
        let rows = t.rows(&n.heads, &n.towards);
        p.doc.end();
        let done = (p.doc).edit(ADD_MICROPILES, None, |d| {
            FoundationType::change(d, |d| add(d, &rows))
        });
        p.follow();
        self.page = crate::pages::Page::Foundation;
        self.said = done.err().map(|e| (format!("Not added: {e}"), true));
        self.piling = None;
    }
}

impl Planned {
    /// How many piles in how many rows.
    fn said(&self) -> Option<String> {
        let n = self.heads.len();
        if self.why.is_some() && n < 3 || n == 0 {
            return None;
        }
        let piles = if n == 1 {
            "1 pile".to_owned()
        } else {
            format!("{n} piles")
        };
        let apart = (1..n)
            .map(|k| {
                let [a, b] = [self.heads[k - 1], self.heads[k]];
                (a[0] - b[0]).hypot(a[1] - b[1])
            })
            .fold(f64::INFINITY, f64::min);
        let apart = if apart.is_finite() {
            format!(", {} from middle to middle", metres(apart))
        } else {
            String::new()
        };
        let rows = if self.rows > 1 {
            format!(". {} rows: one for each way they lean", self.rows)
        } else {
            String::new()
        };
        Some(format!("{piles} under each pad{apart}{rows}"))
    }
}

impl Piling {
    /// The pad from above: a click sets a head.
    fn plan_ui(&mut self, ui: &mut egui::Ui, cm: f64, legs: bool) {
        let Some(f) = self.of.footing.clone() else {
            return;
        };
        let size = vec2(ui.available_width(), HIGH);
        let (room, r) = ui.allocate_exact_size(size, egui::Sense::click());
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Plan of the pad")
        });
        let pad = [f.width.si(), f.length.si()];
        let plan = Plan::new(room.shrink(22.0), pad);
        self.plan = Some(plan);
        let free = ui.input(|i| i.modifiers.alt);
        let cm = if free { 0.0 } else { cm };
        let over = r.hover_pos().map(|p| plan.at(p, cm));
        if let Some(p) = over.filter(|_| r.clicked()) {
            // (As near as a hand can be told apart.)
            let near = f64::from(6.0 / plan.scale).max(0.001);
            self.typed.click(self.way, p, near);
        }
        // (A head just set or to be taken out again is not drawn twice.)
        let set = heads("", &self.typed.heads).unwrap_or_default();
        let on_one = |p: &[f64; 2]| {
            let near = f64::from(6.0 / plan.scale).max(0.001);
            self.way == Way::One && set.iter().any(|h| (h[0] - p[0]).hypot(h[1] - p[1]) < near)
        };
        let next = over.filter(|p| self.takes_more() && !on_one(p) && !r.clicked());
        if next != self.pointed {
            self.pointed = next;
            ui.ctx().request_repaint();
        }

        let visuals = ui.visuals().clone();
        let paint = ui.painter_at(room);
        let line = Stroke::new(1.0, visuals.text_color());
        paint.rect_filled(room, 3.0, visuals.extreme_bg_color);
        let half = pad.map(|v| v / 2.0);
        let rect = |h: [f64; 2]| Rect::from_two_pos(plan.place([-h[0], -h[1]]), plan.place(h));
        paint.rect_filled(rect(half), 0.0, visuals.faint_bg_color);
        paint.rect_stroke(rect(half), 0.0, line, egui::StrokeKind::Middle);
        let thin = Stroke::new(1.0, visuals.weak_text_color());
        #[allow(clippy::cast_possible_truncation)]
        let px = |m: f64| m as f32 * plan.scale;
        if let Some(w) = f.chimney_width {
            let w = [w.si() / 2.0; 2];
            paint.rect_stroke(rect(w), 0.0, thin, egui::StrokeKind::Middle);
        } else if let Some(d) = f.chimney_diameter {
            paint.circle_stroke(plan.middle, px(d.si() / 2.0), thin);
        }
        let cross = 4.0;
        for v in [vec2(cross, 0.0), vec2(0.0, cross)] {
            paint.line_segment([plan.middle - v, plan.middle + v], thin);
        }
        let small = FontId::proportional(11.0);
        let weak = visuals.weak_text_color();
        // (Arrows drawn: the font has none.)
        let top = pos2(room.center().x, room.top() + 3.0);
        let said = paint.text(top, Align2::CENTER_TOP, "ahead", small.clone(), weak);
        let from = said.right_center() + vec2(8.0, 6.0);
        paint.arrow(from, vec2(0.0, -12.0), thin);
        let across = if legs { "outwards" } else { "right" };
        let right = room.right_bottom() - vec2(24.0, 4.0);
        let said = paint.text(right, Align2::RIGHT_BOTTOM, across, small.clone(), weak);
        paint.arrow(said.right_center() + vec2(5.0, 0.0), vec2(14.0, 0.0), thin);

        // The lean: as far as the toe goes, or as there is room for.
        let pile = |h: [f64; 2], wide: f64, lean: Option<[f64; 2]>, colour: Color32| {
            let at = plan.place(h);
            let radius = px(wide / 2.0).max(3.0);
            paint.circle_filled(at, radius, colour.gamma_multiply(0.35));
            paint.circle_stroke(at, radius, Stroke::new(1.5, colour));
            if let Some(toe) = lean {
                let way = plan.place([h[0] + toe[0], h[1] + toe[1]]) - at;
                if way.length() > 1.0 {
                    let way = way.normalized() * way.length().clamp(radius + 6.0, 45.0);
                    paint.arrow(at, way, Stroke::new(1.5, colour));
                }
            }
        };
        for row in &f.piles {
            let [x, y, _] = row.axis().map(|v| v * row.length.si());
            let lean = row.towards.map(|_| [x, y]);
            for h in &row.at {
                let h = h.map(Length::si);
                pile(h, row.diameter.si(), lean, weak);
            }
        }
        let first = self.row();
        let rake = (typed("", &self.typed.rake, &forms::DEG).ok().flatten()).unwrap_or(0.0);
        let n = self.now();
        let bad = n.why.as_ref().is_some_and(|w| !w.starts_with("Still"));
        let colour = if bad { visuals.error_fg_color } else { NEW };
        let row: Option<&PileRow> =
            (n.ghost.as_ref()).and_then(|g| g.footing.as_ref()?.piles.get(first));
        let (wide, long) = row.map_or((0.0, 0.0), |r| (r.diameter.si(), r.length.si()));
        let far = (rake.sin() * long).max(0.05);
        for (h, t) in n.heads.iter().zip(&n.towards) {
            let lean = t.map(|t| [far * t.sin(), far * t.cos()]);
            pile(*h, wide, lean, colour);
        }
        if let Some(p) = over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            let left = room.left_bottom() + vec2(6.0, -4.0);
            let ink = visuals.text_color();
            paint.text(left, Align2::LEFT_BOTTOM, written(p), small, ink);
        }
    }

    /// The fields: where, how they lean, and what all have.
    fn fields(&mut self, ui: &mut egui::Ui) {
        let t = &mut self.typed;
        egui::Grid::new("foundation-piling-fields")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                let mut row = |name: &str, help: &str, text: &mut String, empty: &str| {
                    text_field(ui, name, help, text, empty, 180.0);
                    ui.end_row();
                };
                match self.way {
                    Way::One => row(
                        "Heads",
                        "From the pad's middle: across the line, then along it; a semicolon \
                         between two: 0.7 m, 0.7 m; 0.7 m, -0.7 m. A click on one takes it out",
                        &mut t.heads,
                        "needed",
                    ),
                    Way::Row => {
                        row("Number", "Of piles in the row", &mut t.number, "needed");
                        row(
                            "First head",
                            "From the pad's middle: across the line, then along it: 0.7 m, 0.7 m",
                            &mut t.first,
                            "needed",
                        );
                        row(
                            "Last head",
                            "As the first. With a spacing typed: the way the row goes",
                            &mut t.last,
                            "needed",
                        );
                        row(
                            "Spacing",
                            "From middle to middle. Not given: the piles are spread evenly from \
                             the first head to the last",
                            &mut t.spacing,
                            "as the two heads give it",
                        );
                    }
                    Way::Ring => {
                        row("Number", "Of piles in the ring", &mut t.number, "needed");
                        row(
                            "Radius",
                            "From the pad's middle to the middle of the heads",
                            &mut t.radius,
                            "needed",
                        );
                        row(
                            "Begins at",
                            "Where the first head is, from the line ahead, clockwise from above: \
                             90 deg is across the line",
                            &mut t.begins,
                            "0 deg, ahead",
                        );
                    }
                }
                row(
                    "Leans by",
                    "Off the upright. Not given: upright",
                    &mut t.rake,
                    "0 deg, upright",
                );
                let leans = typed("", &t.rake, &forms::DEG);
                if !matches!(leans, Ok(None)) && leans != Ok(Some(0.0)) {
                    tool_window::label(
                        ui,
                        "Leans",
                        "Away from the middle: each its own way, straight out from the pad's \
                         middle. Else all one way",
                    );
                    ui.checkbox(&mut self.away, "each away from the pad's middle");
                    ui.end_row();
                    if !self.away {
                        text_field(
                            ui,
                            "Leans towards",
                            "The way the toe goes, from the line ahead, clockwise from above: 90 \
                             deg is outwards across the line",
                            &mut t.towards,
                            "needed",
                            180.0,
                        );
                        ui.end_row();
                    }
                }
            });
        ui.separator();
        self.like_ui(ui);
        let row = below(ROWS, self.row());
        if form_at(ui, &mut self.p, forms::PILE_ALIKE, &row) {
            ui.ctx().request_repaint();
        }
    }

    /// Which row the other values are taken from.
    fn like_ui(&mut self, ui: &mut egui::Ui) {
        let titles: Vec<String> = (self.of.footing.iter())
            .flat_map(|f| f.piles.iter().enumerate())
            .map(|(k, r)| r.title(k))
            .collect();
        if titles.is_empty() {
            return;
        }
        let none = "not of a row";
        let now = self.like.and_then(|k| titles.get(k));
        let mut pick = None;
        ui.horizontal(|ui| {
            let help = "Takes the length, hole, bar, casing and all else of a row there is; it can \
                        be changed below";
            tool_window::label(ui, "Values of", help);
            let r = egui::ComboBox::from_id_salt("foundation-piling-like")
                .selected_text(now.map_or(none, String::as_str))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(now.is_none(), none).clicked() {
                        pick = Some(None);
                    }
                    for (k, title) in titles.iter().enumerate() {
                        if ui.selectable_label(self.like == Some(k), title).clicked() {
                            pick = Some(Some(k));
                        }
                    }
                });
            r.response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Values of")
            });
        });
        if let Some(like) = pick {
            self.like = like;
            let all = self.text.parse::<toml::Table>().unwrap_or_default();
            self.take(alike(&all, like));
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: &str = "id = \"f\"\n[footing]\nlength = \"2 m\"\nwidth = \"2 m\"\npad_height = \
         \"0.6 m\"\nchimney_width = \"0.6 m\"\ndepth = \"1.6 m\"\n[[footing.pile]]\nname = \
         \"middle\"\nat = [[\"0 m\", \"0 m\"]]\nlength = \"8 m\"\nbond_length = \"5 m\"\ndiameter \
         = \"150 mm\"\nbar_diameter = \"30 mm\"\n[concrete]\ndensity = \"2400 kg/m3\"\n";

    fn tool() -> Piling {
        let p = Picked::new(PAD.to_owned());
        assert!(p.read.is_ok(), "{:?}", p.read);
        Piling::new(&p).unwrap()
    }

    fn typed_in(t: &mut Typed, all: &[(&str, &str)]) {
        for (key, v) in all {
            let field = match *key {
                "number" => &mut t.number,
                "first" => &mut t.first,
                "last" => &mut t.last,
                "spacing" => &mut t.spacing,
                "radius" => &mut t.radius,
                "begins" => &mut t.begins,
                "rake" => &mut t.rake,
                "towards" => &mut t.towards,
                _ => &mut t.heads,
            };
            (*v).clone_into(field);
        }
    }

    #[test]
    fn a_row_goes_from_head_to_head_or_by_its_spacing() {
        let mut t = Typed::default();
        let short = |t: &Typed| t.laid(Way::Row, None).unwrap_err().1;
        assert_eq!(short(&t), "Still needed: First head");
        t.click(Way::Row, [-0.8, 0.7], 0.0);
        assert_eq!(short(&t), "Still needed: Last head");
        t.click(Way::Row, [0.8, 0.7], 0.0);
        assert_eq!(
            (t.first.as_str(), t.last.as_str()),
            ("-0.8 m, 0.7 m", "0.8 m, 0.7 m")
        );
        assert_eq!(short(&t), "Still needed: Number");
        t.number = "5".into();
        let all = t.laid(Way::Row, None).unwrap();
        assert_eq!(all, [-0.8, -0.4, 0.0, 0.4, 0.8].map(|x| [x, 0.7]));
        t.spacing = "300 mm".into();
        let all = t.laid(Way::Row, None).unwrap();
        assert_eq!(all, [-0.8, -0.5, -0.2, 0.1, 0.4].map(|x| [x, 0.7]));
        for (key, v) in [
            ("spacing", "-1 m"),
            ("number", "1"),
            ("number", "2.5"),
            ("last", "3 kg"),
        ] {
            let mut t = t.clone();
            typed_in(&mut t, &[(key, v)]);
            assert!(!short(&t).starts_with("Still"), "{key} {v}");
        }
        // A third click begins anew.
        t.click(Way::Row, [0.1, 0.2], 0.0);
        assert_eq!((t.first.as_str(), t.last.as_str()), ("0.1 m, 0.2 m", ""));
    }

    #[test]
    fn a_ring_goes_round_the_middle() {
        let mut t = Typed::default();
        t.click(Way::Ring, [0.0, 0.8], 0.0);
        assert_eq!((t.radius.as_str(), t.begins.as_str()), ("0.8 m", "0 deg"));
        t.number = "4".into();
        let all = t.laid(Way::Ring, None).unwrap();
        assert_eq!(all, [[0.0, 0.8], [0.8, 0.0], [0.0, -0.8], [-0.8, 0.0]]);
        t.begins = "45".into();
        let all = t.laid(Way::Ring, None).unwrap();
        assert_eq!(all[0], [0.566, 0.566]);
    }

    #[test]
    fn a_click_on_a_head_takes_it_out() {
        let mut t = Typed::default();
        for p in [[0.5, 0.5], [-0.5, 0.5], [0.51, 0.5]] {
            t.click(Way::One, p, 0.05);
        }
        assert_eq!(t.heads, "-0.5 m, 0.5 m");
        assert_eq!(t.laid(Way::One, None).unwrap(), [[-0.5, 0.5]]);
    }

    /// A ring leaning outwards: a row for each way, the values of all in each,
    /// and the file as it was besides.
    #[test]
    fn piles_that_lean_each_another_way_are_rows_of_their_own() {
        let mut t = tool();
        t.way = Way::Ring;
        typed_in(
            &mut t.typed,
            &[("number", "4"), ("radius", "0.8"), ("rake", "10")],
        );
        assert_eq!(t.plan(None).why.unwrap(), "Still needed: Leans towards");
        t.away = true;
        assert_eq!(t.plan(None).why.unwrap(), "Still needed: Length");
        let all = t.text.parse::<toml::Table>().unwrap();
        t.take(alike(&all, Some(0)));
        let n = t.plan(None);
        assert_eq!((n.why.as_deref(), n.rows), (None, 4));
        let mut p = Picked::<FoundationType>::new(PAD.to_owned());
        let rows = t.rows(&n.heads, &n.towards);
        p.doc.edit("piles", None, |d| add(d, &rows)).unwrap();
        p.follow();
        let f = p.read.as_ref().unwrap().footing.as_ref().unwrap();
        assert_eq!(f.piles.len(), 5);
        for r in &f.piles[1..] {
            let [x, y] = r.at[0].map(Length::si);
            let [right, ahead, _] = r.axis();
            assert!(right * x + ahead * y > 0.8 * 0.17, "outwards");
            assert_eq!((r.length.si(), r.diameter.si()), (8.0, 0.15));
        }
        assert!(
            p.doc
                .plain()
                .starts_with(&PAD[..PAD.find("[concrete]").unwrap()])
        );
        // One at the middle has no way of its own.
        t.way = Way::One;
        t.typed.heads = "0 m, 0 m".into();
        assert!(t.plan(None).why.unwrap().contains("no way that leads away"));
        // All one way: one row.
        t.away = false;
        typed_in(
            &mut t.typed,
            &[("heads", "0.7, 0.7; 0.7, -0.7"), ("towards", "90")],
        );
        let n = t.plan(None);
        assert_eq!((n.why, n.rows), (None, 1));
        // Where no pile can be.
        for heads in ["0.05 m, 0 m", "0.98 m, 0 m"] {
            t.typed.heads = heads.into();
            assert!(
                t.plan(None).why.unwrap().starts_with("Cannot be"),
                "{heads}"
            );
        }
    }

    /// What the steel and the grout carry and the casing, given once, are in
    /// every row; without them the piles can be added too.
    #[test]
    fn strengths_and_casing_are_asked_for_once() {
        let mut t = tool();
        t.way = Way::Ring;
        t.away = true;
        typed_in(
            &mut t.typed,
            &[("number", "6"), ("radius", "0.75"), ("rake", "10")],
        );
        let pile = "length = \"8 m\"\nbond_length = \"5 m\"\ndiameter = \"200 mm\"\nbar_diameter = \
                    \"50 mm\"\n";
        t.take(pile.parse().unwrap());
        let n = t.plan(None);
        assert_eq!((n.why.as_deref(), n.rows), (None, 6));
        assert!(n.later.is_empty(), "{:?}", n.later);
        // A casing begun.
        let more = "bar_yield = \"500 MPa\"\nbar_tensile = \"600 MPa\"\nelasticity = \"210 \
                    GPa\"\ngrout_strength = \"30 MPa\"\ngrout_elasticity = \"25 GPa\"\n";
        let begun = format!("{pile}{more}[casing]\ndiameter = \"140 mm\"\nwall = \"8 mm\"\n");
        t.take(begun.parse().unwrap());
        let n = t.plan(None);
        assert_eq!(n.why, None);
        assert_eq!(
            n.later,
            ["Length of the casing", "Yield strength of the casing"]
        );
        t.take(
            format!("{begun}length = \"4 m\"\nyield = \"355 MPa\"\n")
                .parse()
                .unwrap(),
        );
        let n = t.plan(None);
        assert_eq!((n.why.as_deref(), n.later.len()), (None, 0));
        let mut p = Picked::<FoundationType>::new(PAD.to_owned());
        let rows = t.rows(&n.heads, &n.towards);
        p.doc.edit("piles", None, |d| add(d, &rows)).unwrap();
        p.follow();
        let f = p.read.as_ref().unwrap().footing.as_ref().unwrap();
        assert_eq!(f.piles.len(), 7);
        // (Every field of the window is one of the page.)
        let given = t.p.value("footing.pile.1").unwrap().as_table().unwrap();
        for k in 1..7 {
            let row = p.value(&format!("footing.pile.{k}")).unwrap();
            for (key, v) in given {
                assert_eq!(row.get(key), Some(v), "row {k}: {key}");
            }
            assert!(row.get("casing").and_then(|c| c.get("yield")).is_some());
        }
        assert!(f.piles[0].casing.is_none(), "the row there was");
    }

    /// The foundation changed meanwhile: what is set stays.
    #[test]
    fn a_change_of_the_pad_keeps_what_is_set() {
        let mut t = tool();
        t.typed.number = "3".into();
        let mut row = toml::Table::new();
        row.insert("length".into(), "7 m".into());
        t.take(row);
        let p = Picked::new(PAD.replace("width = \"2 m\"", "width = \"3 m\""));
        assert!(t.follow(&p));
        assert!((t.of.footing.as_ref().unwrap().width.si() - 3.0).abs() < 1e-9);
        assert_eq!(
            t.p.value("footing.pile.1.length").unwrap().as_str(),
            Some("7 m")
        );
        assert_eq!(t.typed.number, "3");
        let block =
            "id = \"b\"\n[block]\nlength = 1\nwidth = 1\ndepth = 2\n[concrete]\ndensity = 2400\n";
        assert!(!t.follow(&Picked::new(block.to_owned())));
    }
}
