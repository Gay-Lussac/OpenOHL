// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The fields of a foundation or a ground: drawn from the tables of
//! [`crate::forms`], each change written into the text ([`crate::doc`]) as it
//! is made.

use std::borrow::Cow;
use std::collections::BTreeMap;

use eframe::egui;
use ohl_foundation_model::corner::Corners;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::parts::{self, List, Own};
use ohl_ui::messages::{error_label, message};
use ohl_ui::rows::Table;
use ohl_ui::tool_window;
use toml_edit::{DocumentMut, Value};

use crate::corner;
use crate::forms::{
    self, AS_THE_BEAM, BOREHOLE, Either, Field, Kind, ORIGINS, Part, Rows, SHAPES, Same, Sub,
    TO_CONFIRM, UNSHOWN, origin_words, to_confirm,
};
use crate::inside_forms::USUAL_DENSITY;
use crate::picked::{Kept, Picked, bare, below, option_of};
use crate::piling::ADD_MICROPILES;
use crate::tree::{self, Move};

/// Widths of the columns: names, values, origins, documents.
const NAMES: f32 = 155.0;
const VALUES: f32 = 130.0;
/// Of a list of points, px.
const POINTS: f32 = 400.0;
/// (Wider: the id of an entry.)
const ENTRY: f32 = 190.0;
const ORIGIN: f32 = 115.0;
const DOCUMENT: f32 = 70.0;

/// A field being typed in.
struct Typing {
    way: String,
    text: String,
    /// What stood there before.
    before: String,
    /// The text's stamp then.
    base: u64,
}

/// What was typed and does not read: not in the text.
pub(crate) struct Unread {
    pub text: String,
    pub why: String,
    /// The text's stamp before it was typed.
    pub base: u64,
}

/// What the fields keep beside the text.
#[derive(Default)]
pub(crate) struct Editing {
    /// Its fields' own among those of others drawn at once.
    pub of: &'static str,
    typing: Option<Typing>,
    /// By the way to their value.
    pub unread: BTreeMap<String, Unread>,
    /// The option chosen where the text has none yet.
    either: BTreeMap<String, usize>,
    /// The row looked at.
    row: BTreeMap<String, usize>,
    /// The corner's own sides are shown, though it is as wide as its beam.
    wider: bool,
    /// What the program round the fields is asked for.
    pub wants: Option<Wants>,
}

/// What a row *Entry* asks for that is not in its own file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Wants {
    /// The library, at the entry of this id.
    Library(Option<String>),
    /// The values of the table at the way made an entry of the list.
    TakeIn(String, List),
    /// The tool that sets micropiles.
    Piles,
}

impl Editing {
    /// What was typed belongs to a text of before.
    pub fn forget(&mut self) {
        self.typing = None;
        self.unread.clear();
    }

    /// Nobody types any more: the field says what the text has.
    pub fn leave(&mut self) {
        self.typing = None;
    }

    /// Whether somebody types in one of its fields.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// The option of `e` in the table `t` at `way`: the one it has keys of,
    /// else the one chosen.
    pub fn option(&self, e: &Either, t: &toml::Table, way: &str) -> usize {
        let chosen = || self.either.get(&below(way, e.label)).copied();
        option_of(e, t).or_else(chosen).unwrap_or(0)
    }

    /// The row of `way` looked at.
    pub fn row(&self, way: &str) -> usize {
        self.row.get(way).copied().unwrap_or(0)
    }
}

/// What a field asks to be done with the text.
struct Act {
    what: String,
    /// The field it is typed in (none: a step of its own).
    field: Option<String>,
    does: Does,
}

pub(crate) enum Does {
    Set(String, Value),
    Remove(Vec<String>),
    Describe(String, &'static str, String),
    Table(String, bool),
    Row(String, usize, Move),
    /// How deep a layer goes in a borehole (none: not there).
    Found(usize, String, Option<Value>),
    /// A new name of a layer, in the boreholes too.
    Rename(usize, String),
    FirstBorehole,
    /// Tables made like others: from, to.
    Same(Vec<(String, String)>),
    /// The values of an entry written in, instead of its name (the way to it),
    /// with a comment at the first.
    WriteIn(String, Vec<(String, Value)>, String),
    /// The field typed in was left.
    Leave,
}

impl Does {
    pub fn on(&self, d: &mut DocumentMut) -> Result<(), String> {
        match self {
            Self::Set(way, v) => tree::set(d, way, v.clone()),
            Self::Remove(ways) => {
                ways.iter().for_each(|w| tree::remove(d, w));
                Ok(())
            }
            Self::Describe(way, key, text) => tree::describe(d, way, key, text),
            Self::Table(way, inline) => {
                tree::add_table(d, way, *inline)?;
                let (key, usual) = USUAL_DENSITY;
                match key.split_once('.') {
                    Some((steel, _)) if steel == way => tree::set(d, key, usual.into()),
                    _ => Ok(()),
                }
            }
            Self::Row(way, k, what) => tree::row(d, way, *k, *what),
            Self::Found(k, name, to) => tree::found(d, *k, name, to.clone()),
            Self::Rename(k, name) => tree::rename_layer(d, *k, name),
            Self::FirstBorehole => tree::first_borehole(d),
            Self::Same(pairs) => pairs.iter().try_for_each(|(a, b)| tree::copy(d, a, b)),
            Self::WriteIn(name, values, note) => {
                tree::remove(d, name);
                for (way, v) in values {
                    tree::set(d, way, v.clone())?;
                }
                if let Some((way, _)) = values.first() {
                    tree::comment(d, way, note);
                }
                Ok(())
            }
            Self::Leave => Ok(()),
        }
    }
}

/// The values the table `way` of `p` takes from its entry written in, instead
/// of the name at `name` (none: it takes none).
pub(crate) fn written_in<T: Kept>(p: &Picked<T>, way: &str, name: &str) -> Option<Does> {
    let t = p.looked.taken.iter().find(|t| t.way == way)?;
    let of = |k: &str| match k.starts_with("steel.") {
        true => k.to_owned(),
        false => below(way, k),
    };
    let values = (t.values.iter())
        .filter_map(|(k, _)| {
            let at = of(k);
            let v = tree::value_of(crate::picked::at(&p.looked.filled, &at)?)?;
            Some((at, v))
        })
        .collect();
    let note = format!("of the entry {t}").replace('\n', " ");
    Some(Does::WriteIn(name.to_owned(), values, note))
}

/// The fields of `p`; true when its text changed.
pub(crate) fn form<T: Kept>(ui: &mut egui::Ui, p: &mut Picked<T>) -> bool {
    form_at(ui, p, T::FORM, "")
}

/// The fields `parts` of the table at `way` of `p` alone.
pub(crate) fn form_at<T: Kept>(
    ui: &mut egui::Ui,
    p: &mut Picked<T>,
    parts: &'static [Part],
    way: &str,
) -> bool {
    fields_of(p, |form| {
        let table = form.p.values.as_ref().and_then(|all| match way {
            "" => Some(all),
            way => crate::picked::at(all, way)?.as_table(),
        });
        if let Some(t) = table {
            form.table(ui, parts, t, way);
        }
    })
}

/// The boreholes of `p` from the one numbered `from` on, one a column: whether
/// anything was changed.
pub(crate) fn boreholes_from(
    ui: &mut egui::Ui,
    p: &mut Picked<GroundProfile>,
    from: usize,
) -> bool {
    fields_of(p, |form| {
        let rows = form.p.value("borehole").and_then(toml::Value::as_array);
        if let Some(rows) = rows.filter(|r| r.len() > from) {
            form.boreholes(ui, BOREHOLE, rows, usize::MAX, Some(from));
        }
    })
}

/// Shows fields of `p` and does what was typed in them: whether anything was.
fn fields_of<T: Kept>(p: &mut Picked<T>, show: impl FnOnce(&mut Form<'_, T>)) -> bool {
    let mut form = Form {
        state: std::mem::take(&mut p.editing),
        acts: Vec::new(),
        p,
    };
    show(&mut form);
    let Form { state, acts, .. } = form;
    p.editing = state;
    let before = p.stamp;
    for a in acts {
        if matches!(a.does, Does::Leave) {
            p.doc.end();
            p.shape_again();
            continue;
        }
        // (What cannot be written leaves the text as it was.)
        if let Err(e) = p.doc.edit(&a.what, a.field.as_deref(), |d| {
            T::change(d, |d| a.does.on(d))
        }) {
            p.said = Some(format!("{}: not changed: {e}", a.what));
        }
        p.follow();
    }
    p.stamp != before
}

struct Form<'a, T> {
    p: &'a Picked<T>,
    state: Editing,
    acts: Vec<Act>,
}

impl<T: Kept> Form<'_, T> {
    /// The program's own `text` as it is shown: with corners for pads where
    /// beams are the foundation.
    fn say<'t>(&self, text: &'t str) -> Cow<'t, str> {
        match self.p.by_beams {
            true => Corners::when(true).said(text).into(),
            false => text.into(),
        }
    }

    /// Whether the corner's own sides are shown.
    fn wider(&self) -> bool {
        self.state.wider || (self.p.values.as_ref()).is_some_and(corner::is_wider)
    }

    /// The ways to what goes with the beam's value at `here` and is not shown.
    fn with_it(&self, here: &str) -> Vec<&'static str> {
        if !self.p.by_beams {
            return Vec::new();
        }
        let sides = if self.wider() { 2 } else { 0 };
        (AS_THE_BEAM[sides..].iter())
            .filter(|[_, beam]| *beam == here)
            .map(|[foot, _]| *foot)
            .collect()
    }

    fn act(&mut self, what: &str, field: Option<&str>, does: Does) {
        self.acts.push(Act {
            what: self.say(what).into_owned(),
            field: field.map(str::to_owned),
            does,
        });
    }

    /// The table `t` at `way`: its keys in a grid, then what it holds.
    fn table(&mut self, ui: &mut egui::Ui, parts: &'static [Part], t: &toml::Table, way: &str) {
        self.problems(ui, way);
        // (Where beams are the foundation they come first, and of the corner
        // only what is not theirs.)
        let by_beams = self.p.by_beams;
        let corner = by_beams && way == "footing" && field(parts, "length");
        egui::Grid::new(("foundation-form", T::EXTENSION, way))
            .num_columns(4)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                if corner {
                    self.corner(ui, parts, t);
                }
                for part in parts.iter().filter(|p| !(corner && of_the_corner(p))) {
                    match part {
                        Part::One(f)
                            if !UNSHOWN.contains(&f.key)
                                && offered(way, f.key, t)
                                && !self.with_boreholes(way, f.key, t) =>
                        {
                            self.field(ui, f, t, way);
                        }
                        Part::Either(e) => {
                            let elsewhere = |f: &Field| self.with_boreholes(way, f.key, t);
                            if !e.options.iter().any(|o| o.1.iter().all(elsewhere)) {
                                self.either(ui, e, t, way);
                            }
                        }
                        _ => {}
                    }
                }
            });
        let is_beams = |p: &&Part| matches!(p, Part::Sub(s) if s.key == "frame");
        let first = parts.iter().filter(|p| by_beams && is_beams(p));
        for part in first.chain(parts.iter().filter(|p| !(by_beams && is_beams(p)))) {
            match part {
                // (Not calculated with beams.)
                Part::Rows(r) if corner && !t.contains_key(r.key) => {}
                Part::Sub(s) => self.sub(ui, s, t, way),
                Part::Rows(r) if t.contains_key(r.key) || offered(way, r.key, t) => {
                    self.rows(ui, r, t, way);
                }
                Part::Same(all) => self.same(ui, all, t, way),
                _ => {}
            }
        }
    }

    /// The chimney of the footing `t`, and whether its corner is wider than the
    /// beam, with its sides then.
    fn corner(&mut self, ui: &mut egui::Ui, parts: &'static [Part], t: &toml::Table) {
        const FOOT: &str = "footing";
        const WIDER: &str = "Wider corner";
        for p in parts {
            match p {
                Part::Either(e) => self.either(ui, e, t, FOOT),
                Part::One(f) if f.key == "above_ground" => self.field(ui, f, t, FOOT),
                _ => {}
            }
        }
        let was = self.wider();
        let mut on = was;
        ui.scope(|ui| {
            ui.set_min_width(NAMES);
            tool_window::label(
                ui,
                WIDER,
                "Not ticked, the corner under each leg is as wide as the beam and goes with it. \
                 Ticked, it has sides of its own; those that are still the beam's go with it on",
            )
        });
        let r = ui.checkbox(&mut on, "");
        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, WIDER));
        ui.end_row();
        if on {
            for p in parts {
                match p {
                    Part::One(f) if ["length", "width"].contains(&f.key) => {
                        self.field(ui, f, t, FOOT);
                    }
                    _ => {}
                }
            }
        }
        if on == was {
            return;
        }
        self.state.wider = on;
        let [side, other] = [AS_THE_BEAM[0], AS_THE_BEAM[1]];
        for [foot, _] in [side, other] {
            self.state.unread.remove(foot);
        }
        if !on && (self.p.values.as_ref()).is_some_and(corner::is_wider) {
            let does = match self.p.value(side[1]) {
                Some(_) => Does::Same(
                    [side, other]
                        .map(|[foot, beam]| (beam.to_owned(), foot.to_owned()))
                        .into(),
                ),
                None => Does::Remove([side, other].map(|p| p[0].to_owned()).into()),
            };
            self.act("Corner as wide as the beam", None, does);
        }
    }

    /// Whether `key` of the table `t` at `way` stands with the ground's
    /// boreholes, and not here too.
    fn with_boreholes(&self, way: &str, key: &str, t: &toml::Table) -> bool {
        let theirs = match way {
            "water" => ["depth", "none_down_to", "slope", "slope_direction"].contains(&key),
            _ if way.starts_with("layer.") => ["to", "slope", "slope_direction"].contains(&key),
            _ => false,
        };
        theirs && !t.contains_key(key) && self.p.value("borehole").is_some()
    }

    /// What is wrong at `way`, whole tables and rows too.
    fn problems(&self, ui: &mut egui::Ui, way: &str) {
        for p in self.p.looked.problems.iter().filter(|p| p.at == way) {
            error_label(ui, &p.text);
        }
        for p in self.p.found.iter().filter(|p| p.at == way) {
            let colour = crate::notes::colour(ui, &p.text);
            message(ui, &p.text, Some(colour));
        }
    }

    fn field(&mut self, ui: &mut egui::Ui, f: &'static Field, t: &toml::Table, way: &str) {
        let here = below(way, f.key);
        let value = t.get(f.key);
        if let Kind::Each(each) = f.kind {
            return self.each(ui, f, each, &here, value);
        }
        if let Some((key, list)) = names_entry::<T>(way)
            && key == f.key
        {
            return self.entry(ui, f, list, way, value);
        }
        let of_entry = self.of_entry(&here);
        ui.scope(|ui| {
            ui.set_min_width(NAMES);
            tool_window::label(ui, &self.say(f.label), &self.say(f.help))
        });
        let id = self.id(&here);
        match f.kind {
            Kind::Choice(all) => self.choice(ui, id, f, &here, all, value),
            Kind::YesNo([yes, no]) => {
                let all = [("true", yes), ("false", no)];
                self.choice(ui, id, f, &here, &all, value);
            }
            _ => {
                let now = (value.and_then(bare)).map_or(String::new(), |v| forms::shown(f.kind, v));
                let lacks = self.p.looked.missing.iter().any(|m| m.0 == here);
                let without = f.without.filter(|_| !lacks).unwrap_or("needed");
                let without = self.say(without);
                let empty = of_entry.as_deref().unwrap_or(&without);
                let wide = match f.kind {
                    Kind::Points(_) => POINTS,
                    _ => VALUES,
                };
                if let Some(text) = self.typed(ui, id, &here, &self.say(f.label), &now, empty, wide)
                {
                    self.write(f, &here, &text);
                }
            }
        }
        self.beside_entry(ui, f, &here, of_entry.is_some());
        if f.given {
            self.origin(ui, f, &here, value);
        } else if f.key == "origin" {
            let own = value.and_then(toml::Value::as_str).unwrap_or_default();
            confirm(ui, to_confirm(own));
        }
        ui.end_row();
        let unread = self.state.unread.get(&here).map(|u| u.why.clone());
        let with_it = self.with_it(&here);
        let mut wrong: Vec<String> = (self.p.looked.problems.iter())
            .filter(|p| p.at == here || with_it.contains(&p.at.as_str()))
            .map(|p| p.text.clone())
            .collect();
        // (Said of both sides of a corner.)
        wrong.dedup();
        for text in unread.into_iter().chain(wrong) {
            ui.label("");
            wrong_ui(ui, text);
            ui.end_row();
        }
        for p in self.p.found.iter().filter(|p| p.at == here) {
            ui.label("");
            ui.colored_label(crate::notes::colour(ui, &p.text), &p.text);
            ui.end_row();
        }
    }

    /// What an entry named in the file gives at `here`.
    fn of_entry(&self, here: &str) -> Option<String> {
        self.p.looked.taken.iter().find_map(|t| {
            let key = beside(&t.way, here);
            let (_, v) = t.values.iter().find(|(k, _)| k == key)?;
            Some(v.clone())
        })
    }

    /// What the file says at `here` instead of its entry.
    fn own_instead(&self, here: &str) -> Option<Own> {
        self.p.looked.taken.iter().find_map(|t| {
            let key = beside(&t.way, here);
            t.own.iter().find(|o| o.key == key).cloned()
        })
    }

    /// Beside a field: that its value is the entry's, or how to get that back.
    fn beside_entry(&mut self, ui: &mut egui::Ui, f: &Field, here: &str, of_entry: bool) {
        if f.given {
            return;
        }
        if of_entry {
            ui.weak("entry").on_hover_text(
                "Taken from the entry named above. A value typed here counts instead, for this \
                 foundation",
            );
            return;
        }
        if let Some(own) = self.own_instead(here) {
            let r = ui.small_button(format!("Back to {}", own.entry));
            let tip = format!(
                "{} is this foundation's own; the entry says {}. Back to the entry's",
                own.own, own.entry
            );
            if r.on_hover_text(tip).clicked() {
                self.state.unread.remove(here);
                self.state.typing = None;
                let what = format!("{}, back to the entry's", f.label);
                self.act(&what, None, Does::Remove(vec![here.to_owned()]));
            }
            return;
        }
        let falls = self.p.looked.taken.iter().find_map(|t| {
            let key = beside(&t.way, here);
            t.left
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        });
        if let Some(v) = falls {
            ui.weak("not the entry's").on_hover_text(format!(
                "The entry's {v} does not count: it belongs to a value this foundation has of its \
                 own"
            ));
        }
    }

    /// The row that names an entry of a library for the table at `way`.
    fn entry(
        &mut self,
        ui: &mut egui::Ui,
        f: &'static Field,
        list: List,
        way: &str,
        value: Option<&toml::Value>,
    ) {
        let here = below(way, f.key);
        let now = value.map(|v| forms::shown(Kind::Text, v));
        let now = now.filter(|v| !v.trim().is_empty());
        ui.scope(|ui| {
            ui.set_min_width(NAMES);
            tool_window::label(ui, f.label, f.help)
        });
        let mut pick: Option<Option<String>> = None;
        let shown = match &now {
            None => egui::RichText::new("none").weak(),
            Some(id) => {
                let text = egui::RichText::new(id);
                match self.p.parts.one(list, id) {
                    Ok(_) => text,
                    Err(_) => text.color(ui.visuals().error_fg_color),
                }
            }
        };
        // (The buttons below the choice: beside it they would push the last
        // column out of the window.)
        ui.vertical(|ui| {
            let r = egui::ComboBox::from_id_salt(self.id(&here))
                .selected_text(shown)
                .width(ENTRY)
                .truncate()
                .show_ui(ui, |ui| {
                    if ui.selectable_label(now.is_none(), "none").clicked() {
                        pick = Some(None);
                    }
                    let mut any = false;
                    for (file, e) in self.p.parts.all().filter(|(_, e)| e.list == list) {
                        any = true;
                        let on = now.as_deref() == Some(&e.id);
                        let mut text = e.title().to_owned();
                        let short = e.in_short();
                        if !short.is_empty() {
                            text += &format!("  \u{2014}  {short}");
                        }
                        let mut tip = format!("{} in {file}", e.id);
                        if let Some(o) = e.origin {
                            tip += &format!("\n{}: {}", o.words(), e.source);
                        }
                        if ui.selectable_label(on, text).on_hover_text(tip).clicked() {
                            pick = Some(Some(e.id.clone()));
                        }
                    }
                    if !any {
                        let none =
                            format!("No {} in {} beside this file", list.words(), list.library());
                        ui.weak(none);
                    }
                });
            r.response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, f.label)
            });
            self.entry_buttons(ui, list, way, &here, now.as_ref());
        });
        ui.end_row();
        match pick {
            Some(None) => self.act(f.label, None, Does::Remove(vec![here.clone()])),
            Some(Some(id)) => self.act(f.label, None, Does::Set(here.clone(), id.into())),
            None => {}
        }
        let wrong = self.p.looked.problems.iter().filter(|p| p.at == here);
        for text in wrong.map(|p| p.text.clone()) {
            ui.label("");
            wrong_ui(ui, text);
            ui.end_row();
        }
        let Some(t) = self.p.looked.taken.iter().find(|t| t.way == way) else {
            return;
        };
        if let Some(o) = t.origin {
            ui.label("");
            let colour = match o.to_confirm() {
                true => ui.visuals().warn_fg_color,
                false => ui.visuals().weak_text_color(),
            };
            let text = format!("{}: {}", o.words(), t.source);
            said_ui(ui, text, colour, egui::TextStyle::Small);
            ui.end_row();
        }
        for n in &t.notes {
            ui.label("");
            let colour = crate::notes::colour(ui, n);
            said_ui(ui, n.clone(), colour, egui::TextStyle::Body);
            ui.end_row();
        }
    }

    /// What can be done with the entry named, and with own values.
    fn entry_buttons(
        &mut self,
        ui: &mut egui::Ui,
        list: List,
        way: &str,
        here: &str,
        now: Option<&String>,
    ) {
        let typed = (self.p.value(way).and_then(toml::Value::as_table))
            .is_some_and(|t| !parts::values_for(list, t).is_empty());
        if List::OWN.contains(&list) {
            ui.horizontal(|ui| {
                let r = ui.small_button("Library\u{2026}");
                let tip = "The library of foundation parts, to look at it or to add to it";
                if r.on_hover_text(tip).clicked() {
                    self.state.wants = Some(Wants::Library(now.cloned()));
                }
                // (What a tool is about to add is in no file yet.)
                if !typed || !self.state.of.is_empty() {
                    return;
                }
                let r = ui.small_button("Make an entry\u{2026}");
                let tip = "The values of this table written into the library as an entry, which \
                           this foundation names from then on";
                if r.on_hover_text(tip).clicked() {
                    self.state.wants = Some(Wants::TakeIn(way.to_owned(), list));
                }
            });
        }
        if let Some(does) = written_in(self.p, way, here) {
            let r = ui.small_button("Write the values in");
            let tip = "The entry's values into this file and its name out: the foundation can be \
                       passed on alone, and does not change with the library any more";
            if r.on_hover_text(tip).clicked() {
                self.act("The entry's values written in", None, does);
            }
        }
    }

    /// The numbers of a list, each with its name in a row of its own.
    fn each(
        &mut self,
        ui: &mut egui::Ui,
        f: &'static Field,
        each: &'static forms::Each,
        here: &str,
        value: Option<&toml::Value>,
    ) {
        let mut all = value.map(|v| each.shown(v)).unwrap_or_default();
        all.resize(each.names.len(), String::new());
        for (k, name) in each.names.iter().enumerate() {
            ui.scope(|ui| {
                ui.set_min_width(NAMES);
                tool_window::label(ui, name, f.help)
            });
            let field = format!("{here}.{k}");
            let id = self.id(&field);
            let empty = f.without.unwrap_or("needed");
            if let Some(text) = self.typed(ui, id, &field, name, &all[k], empty, VALUES) {
                let mut now = all.clone();
                text.trim().clone_into(&mut now[k]);
                self.state.unread.remove(&field);
                let nothing = f.without.is_some()
                    && (now.iter()).all(|t| t.is_empty() || t.parse::<f64>() == Ok(0.0));
                match each.read(&now) {
                    _ if nothing => {
                        self.act(name, Some(&field), Does::Remove(vec![here.to_owned()]));
                    }
                    Ok(v) => self.act(name, Some(&field), Does::Set(here.to_owned(), v)),
                    Err(why) => {
                        let base = (self.state.typing.as_ref()).map_or(self.p.stamp, |t| t.base);
                        (self.state.unread).insert(field.clone(), Unread { text, why, base });
                    }
                }
            }
            ui.end_row();
            if let Some(why) = self.state.unread.get(&field).map(|u| u.why.clone()) {
                ui.label("");
                wrong_ui(ui, why);
                ui.end_row();
            }
        }
        for p in self.p.looked.problems.iter().filter(|p| p.at == here) {
            ui.label("");
            wrong_ui(ui, p.text.clone());
            ui.end_row();
        }
    }

    fn id(&self, way: &str) -> egui::Id {
        egui::Id::new(("foundation-field", T::EXTENSION, self.state.of, way))
    }

    /// A box to type in: what it says now, when it was typed in.
    #[allow(clippy::too_many_arguments)]
    fn typed(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        here: &str,
        what: &str,
        now: &str,
        empty: &str,
        width: f32,
    ) -> Option<String> {
        // (Left while it was not drawn, on another page or tab.)
        let in_it = self.state.typing.as_ref().is_some_and(|t| t.way == here);
        if in_it && !ui.memory(|m| m.has_focus(id)) {
            self.state.typing = None;
            self.act(what, None, Does::Leave);
        }
        let typing = self.state.typing.as_ref().filter(|t| t.way == here);
        let mut text = match (typing, self.state.unread.get(here)) {
            (Some(t), _) => t.text.clone(),
            (None, Some(u)) => u.text.clone(),
            (None, None) => now.to_owned(),
        };
        let wrong = self.state.unread.contains_key(here)
            || self.p.looked.problems.iter().any(|p| p.at == here);
        let mut edit = egui::TextEdit::singleline(&mut text)
            .id(id)
            .hint_text(empty)
            .desired_width(width);
        if wrong {
            edit = edit.text_color(ui.visuals().error_fg_color);
        }
        let r = ui
            .scope(|ui| {
                // (A grid gives its last column no room of its own.)
                ui.set_min_width(width);
                if empty == "needed" {
                    let v = ui.visuals_mut();
                    v.weak_text_color = Some(v.warn_fg_color);
                }
                ui.add(edit)
            })
            .inner;
        r.widget_info(|| {
            let mut i = egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, what);
            i.current_text_value = Some(text.clone());
            i
        });
        let changed = r.changed();
        if changed {
            let (before, base) = match self.state.typing.take().filter(|t| t.way == here) {
                Some(t) => (t.before, t.base),
                None => (now.to_owned(), self.p.stamp),
            };
            self.state.typing = Some(Typing {
                way: here.to_owned(),
                text: text.clone(),
                before,
                base,
            });
        }
        // (Not where the typing had ended before: a drag may be on.)
        if r.lost_focus() && self.state.typing.take().is_some() {
            self.act(what, None, Does::Leave);
        }
        changed.then_some(text)
    }

    /// `text` typed for `f`: into the text where it reads.
    fn write(&mut self, f: &Field, here: &str, text: &str) {
        self.state.unread.remove(here);
        // (A layer's name is what the boreholes know it by.)
        let layer = (here
            .strip_prefix("layer.")
            .and_then(|w| w.strip_suffix(".name")))
        .and_then(|k| k.parse::<usize>().ok())
        .filter(|_| self.p.value("borehole").is_some());
        if let Some(k) = layer {
            let name = text.trim().to_owned();
            let all = self.p.value("layer").and_then(toml::Value::as_array);
            let other = (all.into_iter().flatten().enumerate())
                .any(|(j, l)| j != k && l.get("name").and_then(toml::Value::as_str) == Some(&name));
            let why = match (name.is_empty(), other) {
                (true, _) => "the boreholes know the layer by its name",
                (_, true) => "another layer has this name: the boreholes tell them apart by it",
                _ => return self.act(f.label, Some(here), Does::Rename(k, name)),
            };
            return self.unread(here, text, why.to_owned());
        }
        if text.trim().is_empty() {
            self.act(f.label, Some(here), Does::Remove(vec![here.to_owned()]));
            return;
        }
        let before = (self.state.typing.as_ref()).map_or("", |t| t.before.as_str());
        match forms::read(f.kind, text, before) {
            Ok(v) => self.act(f.label, Some(here), Does::Set(here.to_owned(), v)),
            Err(why) => self.unread(here, text, why),
        }
    }

    /// `text` typed at `here` is not taken, and why.
    fn unread(&mut self, here: &str, text: &str, why: String) {
        let base = (self.state.typing.as_ref()).map_or(self.p.stamp, |t| t.base);
        let text = text.to_owned();
        (self.state.unread).insert(here.to_owned(), Unread { text, why, base });
    }

    fn choice(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        f: &Field,
        here: &str,
        all: &[forms::Choice],
        value: Option<&toml::Value>,
    ) {
        let now = value.map(|v| forms::shown(f.kind, v));
        let of_entry = self.of_entry(here).map(|v| {
            // (What a file writes as true, an entry's values say as yes.)
            let key = match (f.kind, v.as_str()) {
                (Kind::YesNo(_), "yes") => "true",
                (Kind::YesNo(_), _) => "false",
                (_, v) => v,
            };
            let words = all.iter().find(|c| c.0 == key).map(|c| c.1.to_owned());
            words.unwrap_or(v)
        });
        let shown = match (&now, f.without) {
            (Some(v), _) => egui::RichText::new(
                (all.iter().find(|c| c.0 == v)).map_or(Cow::from(v.as_str()), |c| self.say(c.1)),
            ),
            (None, _) if of_entry.is_some() => {
                egui::RichText::new(of_entry.unwrap_or_default()).weak()
            }
            (None, Some(w)) => egui::RichText::new(self.say(w)).weak(),
            (None, None) => egui::RichText::new("needed").color(ui.visuals().warn_fg_color),
        };
        let mut pick = None;
        let r = egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .width(VALUES)
            .truncate()
            .show_ui(ui, |ui| {
                if let Some(w) = f.without
                    && ui.selectable_label(now.is_none(), self.say(w)).clicked()
                {
                    pick = Some(None);
                }
                for (key, words) in all {
                    let on = now.as_deref() == Some(*key);
                    if ui.selectable_label(on, self.say(words)).clicked() {
                        pick = Some(Some((*key).to_owned()));
                    }
                }
            });
        r.response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, self.say(f.label))
        });
        match pick {
            Some(None) => self.act(f.label, None, Does::Remove(vec![here.to_owned()])),
            Some(Some(v)) => {
                if let Ok(v) = forms::read(f.kind, &v, "") {
                    self.act(f.label, None, Does::Set(here.to_owned(), v));
                }
            }
            None => {}
        }
    }

    /// Where a value is from: its own origin or its table's, its document,
    /// and whether it has still to be confirmed.
    fn origin(&mut self, ui: &mut egui::Ui, f: &Field, here: &str, value: Option<&toml::Value>) {
        let there = value.and_then(bare).is_some();
        let own = |key: &str| {
            let v = value.and_then(|v| v.as_table()?.get(key)?.as_str());
            v.unwrap_or_default().to_owned()
        };
        let (origin, source) = (own("origin"), own("source"));
        let of_table = self.origin_of_table(here);
        let used = if origin.is_empty() {
            &of_table
        } else {
            &origin
        };
        let open = there && to_confirm(used);
        let mut pick = None;
        ui.add_enabled_ui(there, |ui| {
            let shown = if origin.is_empty() {
                let text = origin_words(&of_table);
                let text = if text.is_empty() { "origin" } else { text };
                egui::RichText::new(text).weak()
            } else {
                egui::RichText::new(origin_words(&origin))
            };
            let shown = if open {
                shown.color(ui.visuals().warn_fg_color)
            } else {
                shown
            };
            let r = egui::ComboBox::from_id_salt(("origin", here))
                .selected_text(shown)
                .width(ORIGIN)
                .truncate()
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(origin.is_empty(), "as Values from")
                        .on_hover_text("The origin of all values without one of their own")
                        .clicked()
                    {
                        pick = Some("");
                    }
                    for (key, words) in ORIGINS {
                        if ui.selectable_label(origin == *key, *words).clicked() {
                            pick = Some(key);
                        }
                    }
                });
            r.response
                .on_hover_text("Where this value comes from")
                .widget_info(|| {
                    let name = format!("{}, origin", f.label);
                    egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, there, name)
                });
        });
        if let Some(o) = pick {
            let does = Does::Describe(here.to_owned(), "origin", o.to_owned());
            self.act(&format!("{}, origin", f.label), None, does);
        }
        ui.horizontal(|ui| {
            let way = format!("{here}#source");
            let id = self.id(&way);
            let name = format!("{}, document", f.label);
            let typed = ui.add_enabled_ui(there, |ui| {
                self.typed(ui, id, &way, &name, &source, "document", DOCUMENT)
            });
            if let Some(text) = typed.inner {
                let does = Does::Describe(here.to_owned(), "source", text.trim().to_owned());
                self.act(&name, Some(&way), does);
            }
            confirm(ui, open);
        });
    }

    /// The origin of values without one of their own at `here`: that of the
    /// nearest table round them that has one.
    fn origin_of_table(&self, here: &str) -> String {
        let mut way = here;
        while let Some((up, _)) = way.rsplit_once('.') {
            if let Some(o) = self.p.value(&below(up, "origin")) {
                return o.as_str().unwrap_or_default().to_owned();
            }
            way = up;
        }
        let all = self.p.values.as_ref().and_then(|v| v.get("origin"));
        (all.and_then(toml::Value::as_str))
            .unwrap_or_default()
            .to_owned()
    }

    fn either(&mut self, ui: &mut egui::Ui, e: &'static Either, t: &toml::Table, way: &str) {
        let here = below(way, e.label);
        let of_entry = |k: &usize| {
            let mut fields = e.options[*k].1.iter();
            fields.any(|f| self.of_entry(&below(way, f.key)).is_some())
        };
        let now = (option_of(e, t).or_else(|| self.state.either.get(&here).copied()))
            .or_else(|| (0..e.options.len()).find(of_entry))
            .unwrap_or(0);
        ui.scope(|ui| {
            ui.set_min_width(NAMES);
            tool_window::label(ui, &self.say(e.label), &self.say(e.help))
        });
        ui.horizontal(|ui| {
            for (k, (name, _)) in e.options.iter().enumerate() {
                if ui.radio(now == k, *name).clicked() && now != k {
                    // (The others' keys go: one step to undo.)
                    let others = (e.options.iter().enumerate())
                        .filter(|(j, _)| *j != k)
                        .flat_map(|(_, o)| o.1.iter())
                        .filter(|f| t.contains_key(f.key))
                        .map(|f| below(way, f.key))
                        .collect::<Vec<_>>();
                    for (_, fields) in e.options {
                        for f in *fields {
                            self.state.unread.remove(&below(way, f.key));
                        }
                    }
                    if !others.is_empty() {
                        self.act(e.label, None, Does::Remove(others));
                    }
                    self.state.either.insert(here.clone(), k);
                }
            }
        });
        ui.end_row();
        for (k, (_, fields)) in e.options.iter().enumerate() {
            for f in *fields {
                if k == now || t.contains_key(f.key) {
                    self.field(ui, f, t, way);
                }
            }
        }
    }

    fn sub(&mut self, ui: &mut egui::Ui, s: &'static Sub, t: &toml::Table, way: &str) {
        let here = below(way, s.key);
        let is_shape = way.is_empty() && SHAPES.iter().any(|(k, _)| *k == s.key);
        let (title, help) = forms::heading_of(s, way.is_empty() && self.p.by_beams);
        let (title, help) = (self.say(title), self.say(help));
        match t.get(s.key) {
            Some(toml::Value::Table(inner)) => {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    tool_window::heading(ui, &title, &help);
                    if !is_shape
                        && ui
                            .small_button("Remove")
                            .on_hover_text(format!("{title}: out of the file"))
                            .clicked()
                    {
                        self.gone(&here);
                        let does = Does::Remove(vec![here.clone()]);
                        self.act(&format!("{} removed", s.title), None, does);
                    }
                });
                ui.indent(("foundation-sub", &here), |ui| {
                    self.table(ui, s.parts, inner, &here);
                });
            }
            Some(_) => {
                error_label(ui, format!("[{here}] is no table"));
            }
            None if offered(way, s.key, t) => {
                self.problems(ui, &here);
                let r = ui.button(format!("Add: {title}")).on_hover_text(help);
                if r.clicked() {
                    let does = Does::Table(here, s.inline);
                    self.act(&format!("{} added", s.title), None, does);
                }
            }
            None => {}
        }
    }

    /// The buttons that make tables of `t` like others of it: those that would
    /// change something.
    fn same(&mut self, ui: &mut egui::Ui, all: &'static [Same], t: &toml::Table, way: &str) {
        let mut asked = None;
        ui.horizontal_wrapped(|ui| {
            for s in all {
                let pairs: Vec<_> = (s.pairs.iter())
                    .filter(|(from, to)| {
                        let v = t
                            .get(*from)
                            .filter(|v| v.as_table().is_some_and(|v| !v.is_empty()));
                        v.is_some() && t.get(*to) != v
                    })
                    .map(|(from, to)| (below(way, from), below(way, to)))
                    .collect();
                if !pairs.is_empty()
                    && ui
                        .button(self.say(s.label))
                        .on_hover_text(self.say(s.help))
                        .clicked()
                {
                    asked = Some((s.label, pairs));
                }
            }
        });
        if let Some((what, pairs)) = asked {
            pairs.iter().for_each(|(_, to)| self.gone(to));
            self.act(what, None, Does::Same(pairs));
        }
    }

    /// Nothing typed below `way` is kept.
    fn gone(&mut self, way: &str) {
        let of = format!("{way}.");
        self.state.unread.retain(|w, _| !w.starts_with(&of));
        self.state.either.retain(|w, _| !w.starts_with(&of));
        self.state.row.retain(|w, _| !w.starts_with(&of));
        self.state.typing = None;
    }

    fn rows(&mut self, ui: &mut egui::Ui, r: &'static Rows, t: &toml::Table, way: &str) {
        let here = below(way, r.key);
        ui.add_space(6.0);
        tool_window::heading(ui, r.title, r.help);
        self.problems(ui, &here);
        if let Some(v) = self.of_entry(&here) {
            ui.add(
                egui::Label::new(egui::RichText::new(format!("Of the entry: {v}")).weak()).wrap(),
            );
        }
        let none = Vec::new();
        let rows = (t.get(r.key).and_then(toml::Value::as_array)).unwrap_or(&none);
        let mut now = self.state.row(&here).min(rows.len().saturating_sub(1));
        let mut asked = None;
        ui.indent(("foundation-rows", &here), |ui| {
            if here == "borehole" {
                now = self.boreholes(ui, r.parts, rows, now, None).unwrap_or(now);
                asked = row_buttons(ui, r, rows.len(), now);
                return;
            }
            if here == "layer" {
                now = self.layers(ui, rows, now).unwrap_or(now);
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (k, row) in rows.iter().enumerate() {
                        let name = format!("{}: {}", k + 1, row_name(r, row));
                        if ui.selectable_label(k == now, name).clicked() {
                            now = k;
                        }
                    }
                });
            }
            asked = row_buttons(ui, r, rows.len(), now);
            if here == "footing.pile"
                && ui
                    .button(format!("{ADD_MICROPILES}\u{2026}"))
                    .on_hover_text("By clicks on the pad's plan: one by one, in a row or in a ring")
                    .clicked()
            {
                self.state.wants = Some(Wants::Piles);
            }
            if let Some(toml::Value::Table(row)) = rows.get(now) {
                ui.add_space(4.0);
                let row_way = format!("{here}.{now}");
                ui.strong(format!("{} {} of {}", capital(r.one), now + 1, rows.len()));
                self.table(ui, r.parts, row, &row_way);
            }
        });
        if let Some(what) = asked {
            self.gone(&here);
            let (name, next) = match what {
                Move::Add => ("added", if rows.is_empty() { 0 } else { now + 1 }),
                Move::Copy => ("copied", now + 1),
                Move::Remove => ("removed", now.min(rows.len().saturating_sub(2))),
                Move::Up => ("moved up", now - 1),
                Move::Down => ("moved down", now + 1),
            };
            let what_now = format!("{} {} {name}", r.one, now + 1);
            self.act(&what_now, None, Does::Row(here.clone(), now, what));
            now = next;
        }
        self.state.row.insert(here, now);
    }

    /// The layers one below the other, each value with its origin: the one
    /// clicked.
    fn layers(&self, ui: &mut egui::Ui, rows: &[toml::Value], now: usize) -> Option<usize> {
        let fields: Vec<&'static Field> = (T::FORM.iter())
            .find_map(|p| match p {
                Part::Rows(r) if r.key == "layer" => Some(r.parts),
                _ => None,
            })?
            .iter()
            .filter_map(|p| match p {
                Part::One(f) if f.given => Some(f),
                _ => None,
            })
            .collect();
        let has = |f: &&Field| rows.iter().any(|r| r.get(f.key).is_some());
        let (there, nowhere): (Vec<_>, Vec<_>) = fields.into_iter().partition(has);
        let holes = self.p.value("borehole").is_some();
        let mut columns = vec![("Layer", "Click a layer to edit it below")];
        if !holes {
            columns.push(("From, to", "Below the surface"));
        }
        columns.extend(there.iter().map(|f| (f.label, f.help)));
        let mut clicked = None;
        egui::ScrollArea::horizontal()
            .id_salt("foundation-layers")
            .show(ui, |ui| {
                let mut t = Table::new(ui, "foundation-layers", columns.len())
                    .resizable(ui, "foundation-layers");
                t.header(ui, &columns);
                let warn = ui.visuals().warn_fg_color;
                let mut top = "0 m".to_owned();
                t.rows(ui, rows.len(), None, |cells, k| {
                    let row = &rows[k];
                    let text = |key: &str| {
                        row.get(key)
                            .map(|v| forms::shown(Kind::Text, v))
                            .unwrap_or_default()
                    };
                    let name = format!("{} {}", k + 1, text("name"));
                    if cells
                        .cell(|ui| ui.selectable_label(k == now, name))
                        .clicked()
                    {
                        clicked = Some(k);
                    }
                    let to = text("to");
                    top = if k == 0 {
                        "0 m".to_owned()
                    } else {
                        rows[k - 1]
                            .get("to")
                            .map_or("?".to_owned(), |v| forms::shown(Kind::Text, v))
                    };
                    let to = if to.is_empty() { "down".to_owned() } else { to };
                    if !holes {
                        cells.cell(|ui| ui.label(format!("{top} \u{2013} {to}")));
                    }
                    for f in &there {
                        let v = row.get(f.key);
                        let Some(value) = v.and_then(bare) else {
                            cells.cell(|ui| ui.weak("not given"));
                            continue;
                        };
                        let own = v.and_then(|v| v.as_table()?.get("origin")?.as_str());
                        let origin = own.map_or_else(
                            || self.origin_of_table(&format!("layer.{k}.{}", f.key)),
                            str::to_owned,
                        );
                        let value = forms::shown(f.kind, value);
                        let words = origin_words(&origin);
                        cells.cell(|ui| {
                            if to_confirm(&origin) {
                                ui.colored_label(warn, format!("{value} ({words})"))
                                    .on_hover_text(TO_CONFIRM)
                            } else {
                                ui.label(format!("{value} ({words})"))
                            }
                        });
                    }
                });
            });
        if !nowhere.is_empty() && !rows.is_empty() {
            let names: Vec<&str> = nowhere.iter().map(|f| f.label).collect();
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Given in no layer: {}", names.join(", ")))
                        .small()
                        .weak(),
                )
                .wrap(),
            );
        }
        clicked
    }

    /// The boreholes, one a column: the one picked. Under it the depths of
    /// the ground's layers, one row each. `from`: only those from that one on,
    /// the way their places are given chosen elsewhere.
    fn boreholes(
        &mut self,
        ui: &mut egui::Ui,
        parts: &'static [Part],
        rows: &[toml::Value],
        now: usize,
        from: Option<usize>,
    ) -> Option<usize> {
        let first = from.unwrap_or(0);
        let layers = names_of(self.p.value("layer"));
        if rows.is_empty() {
            let depths = (self.p.value("layer").and_then(toml::Value::as_array))
                .is_some_and(|l| l.iter().any(|l| l.get("to").is_some()));
            let first = ui.add_enabled(depths, egui::Button::new("Make the depths a borehole"));
            let first = first.on_hover_text(
                "The first borehole, in the structure's middle, with the depths the layers and \
                 the water have now. Its place and where it ended are yours to say",
            );
            if first.clicked() {
                self.act("depths made a borehole", None, Does::FirstBorehole);
            }
            return None;
        }
        // The rows: a key each, the layers after the surface's height.
        enum Row {
            Key(&'static Field),
            Layer(String),
        }
        let has = |f: &Field| rows.iter().any(|b| b.get(f.key).is_some());
        let mut all: Vec<Row> = Vec::new();
        for part in parts {
            match part {
                Part::One(f) => all.push(Row::Key(f)),
                Part::Either(e) if e.label == "Place" => {
                    let place = below("borehole", e.label);
                    let given = (e.options.iter()).position(|o| o.1.iter().any(&has));
                    let mut by = (given.or(self.state.either.get(&place).copied())).unwrap_or(0);
                    if from.is_some() {
                        all.extend(e.options[by].1.iter().map(Row::Key));
                        continue;
                    }
                    ui.horizontal(|ui| {
                        tool_window::label(ui, e.label, e.help);
                        for (k, (name, _)) in e.options.iter().enumerate() {
                            let r = ui.add_enabled(
                                given.is_none() || by == k,
                                egui::RadioButton::new(by == k, *name),
                            );
                            let r = r.on_disabled_hover_text(
                                "All boreholes the same way: empty the places given first",
                            );
                            if r.clicked() {
                                by = k;
                            }
                        }
                    });
                    self.state.either.insert(place, by);
                    for (k, (_, fields)) in e.options.iter().enumerate() {
                        all.extend((fields.iter()).filter(|f| k == by || has(f)).map(Row::Key));
                    }
                }
                Part::Either(e) => {
                    all.extend(e.options.iter().flat_map(|o| o.1).map(Row::Key));
                }
                Part::Rows(_) | Part::Sub(_) | Part::Same(_) => {}
            }
        }
        let mut names = layers.clone();
        for b in rows {
            for n in names_of(b.get("layer")) {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        let after = (all.iter())
            .position(|r| matches!(r, Row::Key(f) if f.key == "surface"))
            .map_or(all.len(), |k| k + 1);
        all.splice(after..after, names.into_iter().map(Row::Layer));
        let titles: Vec<String> = (rows.iter().enumerate())
            .map(|(k, b)| {
                let name = b
                    .get("name")
                    .and_then(toml::Value::as_str)
                    .unwrap_or_default();
                format!("{} {name}", k + 1)
            })
            .collect();
        let mut clicked = None;
        egui::ScrollArea::horizontal()
            .id_salt("foundation-boreholes")
            .show(ui, |ui| {
                egui::Grid::new("foundation-boreholes")
                    .num_columns(rows.len() - first + 1)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("");
                        for (k, title) in titles.iter().enumerate().skip(first) {
                            if from.is_some() {
                                ui.strong(title);
                                continue;
                            }
                            let pick = ui.selectable_label(k == now, title);
                            if pick
                                .on_hover_text("The one the buttons below are for")
                                .clicked()
                            {
                                clicked = Some(k);
                            }
                        }
                        ui.end_row();
                        for row in &all {
                            match row {
                                Row::Key(f) => {
                                    ui.scope(|ui| {
                                        ui.set_min_width(NAMES);
                                        tool_window::label(ui, f.label, f.help)
                                    });
                                }
                                Row::Layer(name) => {
                                    let known = layers.contains(name);
                                    let text = format!("{name} down to");
                                    let help = if known { DEPTH } else { NO_LAYER };
                                    ui.scope(|ui| {
                                        ui.set_min_width(NAMES);
                                        tool_window::label(ui, &text, help)
                                    });
                                }
                            }
                            for (k, b) in rows.iter().enumerate().skip(first) {
                                match row {
                                    Row::Key(f) => self.cell(ui, f, k, b),
                                    Row::Layer(name) => self.depth(ui, name, k, b),
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        // (What is wrong with one, below all: the columns stay narrow.)
        let of = |way: &str| {
            let mut steps = way.strip_prefix("borehole.")?.splitn(2, '.');
            let k = steps.next()?.parse::<usize>().ok()?;
            // (One just set has no layer yet: that is asked for, not wrong.)
            let asked = from.is_some() && steps.next() == Some("layer");
            titles.get(k).filter(|_| k >= first && !asked)
        };
        let typed = self.state.unread.iter().map(|(w, u)| (w, &u.why));
        let wrong = self.p.looked.problems.iter().map(|p| (&p.at, &p.text));
        for (way, text) in typed.chain(wrong) {
            if let Some(b) = of(way) {
                error_label(ui, format!("Borehole {b}: {text}"));
            }
        }
        clicked
    }

    /// The value of `f` in borehole `k`.
    fn cell(&mut self, ui: &mut egui::Ui, f: &'static Field, k: usize, b: &toml::Value) {
        let here = format!("borehole.{k}.{}", f.key);
        let id = self.id(&here);
        let value = b.get(f.key);
        if let Kind::Choice(all) = f.kind {
            return self.choice(ui, id, f, &here, all, value);
        }
        let now = value.map_or(String::new(), |v| forms::shown(f.kind, v));
        let what = format!("{}, borehole {}", f.label, k + 1);
        let empty = f.without.unwrap_or("needed");
        if let Some(text) = self.typed(ui, id, &here, &what, &now, empty, VALUES) {
            self.write(f, &here, &text);
        }
    }

    /// How deep the layer `name` goes in borehole `k`.
    fn depth(&mut self, ui: &mut egui::Ui, name: &str, k: usize, b: &toml::Value) {
        // (Its place in the file changes while it is typed: the name stays.)
        let here = format!("borehole.{k}.of {name}");
        let id = self.id(&here);
        let found = names_of(b.get("layer"));
        let j = found.iter().position(|n| n == name);
        let row = j.and_then(|j| b.get("layer")?.get(j));
        let kind = forms::length();
        let now = (row.and_then(|r| r.get("to"))).map_or(String::new(), |v| forms::shown(kind, v));
        let order = names_of(self.p.value("layer"));
        let place = |n: &str| order.iter().position(|o| o == n);
        let empty = match j {
            Some(_) => "needed",
            None if found.iter().any(|n| place(n) > place(name)) => "not there",
            None if found.is_empty() => "",
            None => "not reached",
        };
        let what = format!("{name} down to, borehole {}", k + 1);
        let Some(text) = self.typed(ui, id, &here, &what, &now, empty, VALUES) else {
            return;
        };
        self.state.unread.remove(&here);
        let before = (self.state.typing.as_ref()).map_or("", |t| t.before.as_str());
        let to = match text.trim() {
            "" => Ok(None),
            t => forms::read(kind, t, before).map(Some),
        };
        match to {
            Ok(to) => self.act(&what, Some(&here), Does::Found(k, name.to_owned(), to)),
            Err(why) => self.unread(&here, &text, why),
        }
    }
}

const DEPTH: &str = "The depth of its underside below the surface at the borehole. The lowest one \
                     is the end of the borehole, in that layer. Empty: the layer is not there, or \
                     lies below the end";
const NO_LAYER: &str = "The ground has no layer of this name: name one so above, or empty the row";

/// The key the table at `way` of a foundation names an entry by, and of which
/// list.
fn names_entry<T: Kept>(way: &str) -> Option<(&'static str, List)> {
    (T::EXTENSION == crate::files::FOUNDATIONS)
        .then(|| parts::name_key(way))
        .flatten()
}

/// The way `here` as seen from the table at `way`, where it leads into it.
fn beside<'a>(way: &str, here: &'a str) -> &'a str {
    (here.strip_prefix(way))
        .and_then(|h| h.strip_prefix('.'))
        .unwrap_or(here)
}

/// The names of rows, "" where one has none.
fn names_of(rows: Option<&toml::Value>) -> Vec<String> {
    let name = |r: &toml::Value| {
        r.get("name")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
    };
    (rows.and_then(toml::Value::as_array).into_iter().flatten())
        .map(|r| name(r).unwrap_or_default())
        .collect()
}

/// Whether one of `parts` is the field `key`.
fn field(parts: &[Part], key: &str) -> bool {
    parts
        .iter()
        .any(|p| matches!(p, Part::One(f) if f.key == key))
}

/// Whether `p` of a footing is shown with its corner, or by its beam.
fn of_the_corner(p: &Part) -> bool {
    const ITS: [&str; 5] = ["length", "width", "pad_height", "depth", "above_ground"];
    match p {
        Part::One(f) => ITS.contains(&f.key),
        Part::Either(_) => true,
        _ => false,
    }
}

/// Whether a key that is not there is offered in the table `t` at `way`: what
/// the calculation would refuse is not.
fn offered(way: &str, key: &str, t: &toml::Table) -> bool {
    if let Some(yes) = crate::inside_forms::offered(way, key, t) {
        return yes;
    }
    let has = |k: &str| t.contains_key(k);
    match (way, key) {
        ("", "embedded" | "block" | "footing" | "slab") => !SHAPES.iter().any(|s| has(s.0)),
        ("", "frame") => has("footing"),
        ("", "concrete") => !has("embedded"),
        ("slab", "pile") => false,
        ("footing" | "slab", "pad_carries") => has("pad_carries") || has("pile"),
        _ => true,
    }
}

/// A row's name: its own, or its depth.
fn row_name(r: &Rows, row: &toml::Value) -> String {
    let text = |k: &str| row.get(k).map(|v| forms::shown(Kind::Text, v));
    let own = text("name").or_else(|| text("joint"));
    (own.or_else(|| text("at").filter(|_| r.key == "bending_stiffness")))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| r.one.to_owned())
}

/// A row of a tool's window: its name with a hover, and a box to type in;
/// `empty`: said while nothing is typed. Whether it was typed in.
pub(crate) fn text_field(
    ui: &mut egui::Ui,
    name: &str,
    help: &str,
    text: &mut String,
    empty: &str,
    width: f32,
) -> bool {
    tool_window::label(ui, name, help);
    let r = ui
        .scope(|ui| {
            if empty == "needed" {
                let v = ui.visuals_mut();
                v.weak_text_color = Some(v.warn_fg_color);
            }
            let edit = egui::TextEdit::singleline(text);
            ui.add(edit.hint_text(empty).desired_width(width))
        })
        .inner;
    r.widget_info(|| {
        let mut i = egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, name);
        i.current_text_value = Some(text.clone());
        i
    });
    r.changed()
}

/// The buttons under the rows.
fn row_buttons(ui: &mut egui::Ui, r: &Rows, rows: usize, now: usize) -> Option<Move> {
    let mut out = None;
    ui.horizontal(|ui| {
        let mut button = |text: String, on: bool, tip: &str, what: Move| {
            if ui
                .add_enabled(on, egui::Button::new(text))
                .on_hover_text(tip)
                .clicked()
            {
                out = Some(what);
            }
        };
        let one = r.one;
        let some = rows > 0;
        button(
            format!("Add a {one}"),
            true,
            "An empty one below the one picked",
            Move::Add,
        );
        button(
            format!("Copy the {one}"),
            some,
            "One like it below it",
            Move::Copy,
        );
        button(
            format!("Remove the {one}"),
            some,
            "The one picked",
            Move::Remove,
        );
        if r.key == "borehole" {
            return;
        }
        button("Up".into(), now > 0, "Before the one above", Move::Up);
        button(
            "Down".into(),
            now + 1 < rows,
            "Behind the one below",
            Move::Down,
        );
    });
    out
}

pub(crate) fn capital(text: &str) -> String {
    let mut c = text.chars();
    (c.next()).map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// What is wrong with a field, below it: as wide as it needs, the columns stay
/// where they are.
fn wrong_ui(ui: &mut egui::Ui, text: String) {
    let colour = ui.visuals().error_fg_color;
    said_ui(ui, text, colour, egui::TextStyle::Body);
}

/// `text` over the columns beside, without making its own one wider.
fn said_ui(ui: &mut egui::Ui, text: String, colour: egui::Color32, style: egui::TextStyle) {
    let font = style.resolve(ui.style());
    let g = ui.painter().layout(text.clone(), font, colour, 430.0);
    let (at, r) = ui.allocate_exact_size(egui::vec2(VALUES, g.size().y), egui::Sense::hover());
    ui.painter().galley(at.left_top(), g, colour);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
}

/// The mark beside a value that has still to be confirmed.
fn confirm(ui: &mut egui::Ui, yes: bool) {
    if yes {
        ui.colored_label(ui.visuals().warn_fg_color, TO_CONFIRM)
            .on_hover_text("At the site: it is from a map, a typical value or assumed");
    }
}
