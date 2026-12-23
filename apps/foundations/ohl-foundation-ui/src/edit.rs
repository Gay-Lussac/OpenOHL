// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The fields of a foundation or a ground: drawn from the tables of
//! [`crate::forms`], each change written into the text ([`crate::doc`]) as it
//! is made.

use std::collections::BTreeMap;

use eframe::egui;
use ohl_ui::messages::error_label;
use ohl_ui::rows::Table;
use ohl_ui::tool_window;
use toml_edit::{DocumentMut, Value};

use crate::forms::{
    self, Either, Field, Kind, ORIGINS, Part, Rows, SHAPES, Sub, TO_CONFIRM, UNSHOWN, origin_words,
    to_confirm,
};
use crate::picked::{Kept, Picked, bare, below, option_of};
use crate::tree::{self, Move};

/// Widths of the columns: names, values, origins, documents.
const NAMES: f32 = 155.0;
const VALUES: f32 = 130.0;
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
    typing: Option<Typing>,
    /// By the way to their value.
    pub unread: BTreeMap<String, Unread>,
    /// The option chosen where the text has none yet.
    either: BTreeMap<String, usize>,
    /// The row looked at.
    row: BTreeMap<String, usize>,
}

impl Editing {
    /// What was typed belongs to a text of before.
    pub fn forget(&mut self) {
        self.typing = None;
        self.unread.clear();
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

enum Does {
    Set(String, Value),
    Remove(Vec<String>),
    Describe(String, &'static str, String),
    Table(String, bool),
    Row(String, usize, Move),
    /// The field typed in was left.
    Leave,
}

impl Does {
    fn on(&self, d: &mut DocumentMut) -> Result<(), String> {
        match self {
            Self::Set(way, v) => tree::set(d, way, v.clone()),
            Self::Remove(ways) => {
                ways.iter().for_each(|w| tree::remove(d, w));
                Ok(())
            }
            Self::Describe(way, key, text) => tree::describe(d, way, key, text),
            Self::Table(way, inline) => tree::add_table(d, way, *inline),
            Self::Row(way, k, what) => tree::row(d, way, *k, *what),
            Self::Leave => Ok(()),
        }
    }
}

/// The fields of `p`; true when its text changed.
pub(crate) fn form<T: Kept>(ui: &mut egui::Ui, p: &mut Picked<T>) -> bool {
    let mut form = Form {
        state: std::mem::take(&mut p.editing),
        acts: Vec::new(),
        p,
    };
    if let Some(all) = &form.p.values {
        form.table(ui, T::FORM, all, "");
    }
    let Form { state, acts, .. } = form;
    p.editing = state;
    let before = p.stamp;
    for a in acts {
        if matches!(a.does, Does::Leave) {
            p.doc.end();
            continue;
        }
        // (What cannot be written leaves the text as it was.)
        if let Err(e) = p.doc.edit(&a.what, a.field.as_deref(), |d| a.does.on(d)) {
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
    fn act(&mut self, what: &str, field: Option<&str>, does: Does) {
        self.acts.push(Act {
            what: what.to_owned(),
            field: field.map(str::to_owned),
            does,
        });
    }

    /// The table `t` at `way`: its keys in a grid, then what it holds.
    fn table(&mut self, ui: &mut egui::Ui, parts: &'static [Part], t: &toml::Table, way: &str) {
        self.problems(ui, way);
        egui::Grid::new(("foundation-form", T::EXTENSION, way))
            .num_columns(4)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                for part in parts {
                    match part {
                        Part::One(f) if !UNSHOWN.contains(&f.key) && offered(way, f.key, t) => {
                            self.field(ui, f, t, way);
                        }
                        Part::Either(e) => self.either(ui, e, t, way),
                        _ => {}
                    }
                }
            });
        for part in parts {
            match part {
                Part::Sub(s) => self.sub(ui, s, t, way),
                Part::Rows(r) if t.contains_key(r.key) || offered(way, r.key, t) => {
                    self.rows(ui, r, t, way);
                }
                _ => {}
            }
        }
    }

    /// What is wrong at `way`, whole tables and rows too.
    fn problems(&self, ui: &mut egui::Ui, way: &str) {
        for p in self.p.looked.problems.iter().filter(|p| p.at == way) {
            error_label(ui, &p.text);
        }
    }

    fn field(&mut self, ui: &mut egui::Ui, f: &'static Field, t: &toml::Table, way: &str) {
        let here = below(way, f.key);
        let value = t.get(f.key);
        if let Kind::Each(each) = f.kind {
            return self.each(ui, f, each, &here, value);
        }
        ui.scope(|ui| {
            ui.set_min_width(NAMES);
            tool_window::label(ui, f.label, f.help)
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
                let empty = f.without.unwrap_or("needed");
                if let Some(text) = self.typed(ui, id, &here, f.label, &now, empty, VALUES) {
                    self.write(f, &here, &text);
                }
            }
        }
        if f.given {
            self.origin(ui, f, &here, value);
        } else if f.key == "origin" {
            let own = value.and_then(toml::Value::as_str).unwrap_or_default();
            confirm(ui, to_confirm(own));
        }
        ui.end_row();
        let unread = self.state.unread.get(&here).map(|u| u.why.clone());
        let wrong = self.p.looked.problems.iter().filter(|p| p.at == here);
        for text in unread.into_iter().chain(wrong.map(|p| p.text.clone())) {
            ui.label("");
            wrong_ui(ui, text);
            ui.end_row();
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
        egui::Id::new(("foundation-field", T::EXTENSION, way))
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
        empty: &'static str,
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
        if r.lost_focus() {
            self.state.typing = None;
            self.act(what, None, Does::Leave);
        }
        changed.then_some(text)
    }

    /// `text` typed for `f`: into the text where it reads.
    fn write(&mut self, f: &Field, here: &str, text: &str) {
        self.state.unread.remove(here);
        if text.trim().is_empty() {
            self.act(f.label, Some(here), Does::Remove(vec![here.to_owned()]));
            return;
        }
        let typing = self.state.typing.as_ref();
        let (before, base) = typing.map_or(("", self.p.stamp), |t| (t.before.as_str(), t.base));
        match forms::read(f.kind, text, before) {
            Ok(v) => self.act(f.label, Some(here), Does::Set(here.to_owned(), v)),
            Err(why) => {
                let text = text.to_owned();
                (self.state.unread).insert(here.to_owned(), Unread { text, why, base });
            }
        }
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
        let shown = match (&now, f.without) {
            (Some(v), _) => {
                egui::RichText::new((all.iter().find(|c| c.0 == v)).map_or(v.as_str(), |c| c.1))
            }
            (None, Some(w)) => egui::RichText::new(w).weak(),
            (None, None) => egui::RichText::new("needed").color(ui.visuals().warn_fg_color),
        };
        let mut pick = None;
        let r = egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .width(VALUES)
            .truncate()
            .show_ui(ui, |ui| {
                if let Some(w) = f.without
                    && ui.selectable_label(now.is_none(), w).clicked()
                {
                    pick = Some(None);
                }
                for (key, words) in all {
                    let on = now.as_deref() == Some(*key);
                    if ui.selectable_label(on, *words).clicked() {
                        pick = Some(Some((*key).to_owned()));
                    }
                }
            });
        r.response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, f.label));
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
        let has = option_of(e, t);
        let now = has.unwrap_or_else(|| self.state.either.get(&here).copied().unwrap_or(0));
        ui.scope(|ui| {
            ui.set_min_width(NAMES);
            tool_window::label(ui, e.label, e.help)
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
        match t.get(s.key) {
            Some(toml::Value::Table(inner)) => {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    tool_window::heading(ui, s.title, s.help);
                    if !is_shape
                        && ui
                            .small_button("Remove")
                            .on_hover_text(format!("{}: out of the file", s.title))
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
                let r = ui.button(format!("Add: {}", s.title)).on_hover_text(s.help);
                if r.clicked() {
                    let does = Does::Table(here, s.inline);
                    self.act(&format!("{} added", s.title), None, does);
                }
            }
            None => {}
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
        let none = Vec::new();
        let rows = (t.get(r.key).and_then(toml::Value::as_array)).unwrap_or(&none);
        let mut now = self.state.row(&here).min(rows.len().saturating_sub(1));
        let mut asked = None;
        ui.indent(("foundation-rows", &here), |ui| {
            if here == "layer" {
                if let Some(k) = self.layers(ui, rows, now) {
                    now = k;
                }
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
        let mut columns = vec![
            ("Layer", "Click a layer to edit it below"),
            ("From, to", "Below the surface"),
        ];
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
                    cells.cell(|ui| ui.label(format!("{top} \u{2013} {to}")));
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
}

/// Whether a key that is not there is offered in the table `t` at `way`: what
/// the calculation would refuse is not.
fn offered(way: &str, key: &str, t: &toml::Table) -> bool {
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

fn capital(text: &str) -> String {
    let mut c = text.chars();
    (c.next()).map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// What is wrong with a field, below it: as wide as it needs, the columns stay
/// where they are.
fn wrong_ui(ui: &mut egui::Ui, text: String) {
    let colour = ui.visuals().error_fg_color;
    let font = egui::TextStyle::Body.resolve(ui.style());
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
