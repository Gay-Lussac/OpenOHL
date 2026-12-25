// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation that goes to where another library is: the entries it names
//! and that library lacks are **offered to go along**. Asked, never silent,
//! and an entry there with the same id and something else in it is never
//! replaced: the user says which one counts.

use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_foundation_link::check_report::without_home;
use ohl_foundation_link::library;
use ohl_foundation_model::choice::StandsOn;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::parts::{self, Entry, EntryOrigin, List, PARTS_FOLDER};
use ohl_ui::messages::error_label;
use ohl_ui::tool_window::{self, Keys, Pressed};

use crate::doc::Doc;
use crate::edit::{Does, written_in};
use crate::pages::{Sure, Then, Which};
use crate::panel::{FoundationPanel, Host};
use crate::parts_page::{PARTS_GUIDE, write_entries};
use crate::picked::{Kept, LISTS, Picked};
use crate::take_in::library_of;

const WHAT: &str = "The foundation goes to where another library is, which lacks entries it names or \
     has others under their ids.";

const MORE: &str = "Nothing is written before you say so, and an entry that is there is never \
     replaced: other foundations may name it. An entry brought along is written at the end of the \
     library beside the foundation's new place.";

/// What is done with one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// Written into the library there.
    Bring,
    /// The one there counts from then on.
    There,
    /// Written there under another id, which the foundation names.
    Anew,
    /// Its values written into the foundation, its name out.
    WriteIn,
    /// Not taken along.
    Without,
}

/// What the library there has under an id.
#[derive(Debug, Clone, PartialEq)]
enum There {
    Nothing,
    /// The file and the entry.
    Is(String, Entry),
    /// Something that gives nothing: why.
    Blocked(String),
}

/// One entry the foundation names.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    list: List,
    id: String,
    /// The tables that name it, each with the key the name stands under.
    at: Vec<(String, &'static str)>,
    /// The file it is in now, and the entry (none: nowhere).
    own: Option<(String, Entry)>,
    there: There,
    /// The foundation's file is there already, its text stays.
    stays: bool,
    choice: Option<Choice>,
    /// The other id.
    anew: String,
}

/// What goes on once it is said.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum After {
    /// Used for the structure: what it stands on then, and what it did.
    Use(StandsOn, StandsOn),
    /// Saved there.
    Save(Then, Sure),
}

/// The question, while it waits.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Carry {
    rows: Vec<Row>,
    /// The foundation's file there.
    to: PathBuf,
    /// What the foundation said when it was asked: another one, another
    /// question.
    says: u64,
    after: After,
    error: Option<String>,
}

/// Whether two entries say the same: their values, and where these are from,
/// which decides what a result says of them.
fn alike(a: &Entry, b: &Entry) -> bool {
    a.same_values(b) && (a.origin, &a.source) == (b.origin, &b.source)
}

/// What two entries say otherwise: the key, the first's, the second's.
fn differences(a: &Entry, b: &Entry) -> Vec<[String; 3]> {
    let words = |v: Option<&toml::Value>| v.map_or("not given".to_owned(), parts::in_words);
    let mut keys: Vec<&String> = a.values.keys().chain(b.values.keys()).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut out: Vec<[String; 3]> = (keys.into_iter())
        .filter(|k| a.values.get(*k) != b.values.get(*k))
        .map(|k| {
            let [a, b] = [a, b].map(|e| words(e.values.get(k)));
            [k.replace('_', " "), a, b]
        })
        .collect();
    let from = |e: &Entry| {
        let origin = e.origin.map_or("not said", EntryOrigin::words);
        match e.source.as_str() {
            "" => origin.to_owned(),
            source => format!("{origin}: {source}"),
        }
    };
    if (a.origin, &a.source) != (b.origin, &b.source) {
        out.push(["values from".to_owned(), from(a), from(b)]);
    }
    out
}

impl Row {
    /// What can be done with it.
    fn choices(&self) -> Vec<Choice> {
        let library = List::OWN.contains(&self.list);
        let mut out = Vec::new();
        match &self.there {
            There::Nothing if library => out.push(Choice::Bring),
            There::Nothing => {}
            There::Is(..) => out.push(Choice::There),
            There::Blocked(_) => {}
        }
        if self.own.is_some() && !self.stays {
            if library && self.there != There::Nothing {
                out.push(Choice::Anew);
            }
            out.push(Choice::WriteIn);
        }
        if !matches!(self.there, There::Is(..)) {
            out.push(Choice::Without);
        }
        out
    }

    fn words(&self, c: Choice) -> String {
        match c {
            Choice::Bring => "Bring it along".into(),
            Choice::There => "Take the one there: the foundation's results change with it".into(),
            Choice::Anew => "Bring it along under another id:".into(),
            Choice::WriteIn => {
                "Write its values into the foundation, which names no entry then".into()
            }
            Choice::Without => "Leave it: the foundation cannot be calculated there".into(),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        let title = format!("{} {}", self.list.words(), self.id);
        ui.strong(title);
        if let Some((file, e)) = &self.own {
            let short = e.in_short();
            let short = if short.is_empty() {
                String::new()
            } else {
                format!(": {short}")
            };
            ui.weak(format!("In {file}{short}"));
        }
        let warn = ui.visuals().warn_fg_color;
        match (&self.there, &self.own) {
            (There::Is(file, there), Some((_, own))) => {
                let text = format!("{file} there has another one with this id");
                ui.colored_label(warn, text);
                egui::Grid::new(("foundation-carry-differs", &self.id))
                    .num_columns(3)
                    .spacing([12.0, 2.0])
                    .show(ui, |ui| {
                        for head in ["", "This one", "The one there"] {
                            ui.weak(head);
                        }
                        ui.end_row();
                        for row in differences(own, there) {
                            for cell in row {
                                ui.label(cell);
                            }
                            ui.end_row();
                        }
                    });
            }
            (There::Is(file, there), None) => {
                let text = format!(
                    "Not found where the foundation is now; {file} there has one: {}",
                    there.in_short()
                );
                ui.colored_label(warn, text);
            }
            (There::Blocked(why), _) => {
                ui.colored_label(warn, format!("There: {why}"));
            }
            (There::Nothing, _) if !List::OWN.contains(&self.list) => {
                let text = format!(
                    "Not there, and {} is the structures' own: it is not written from here",
                    self.list.library()
                );
                ui.colored_label(warn, text);
            }
            (There::Nothing, _) => {}
        }
        for c in self.choices() {
            ui.horizontal(|ui| {
                let words = self.words(c);
                ui.radio_value(&mut self.choice, Some(c), words);
                if c == Choice::Anew {
                    let field = egui::TextEdit::singleline(&mut self.anew).desired_width(160.0);
                    if ui.add(field).changed() {
                        self.choice = Some(c);
                    }
                }
            });
        }
    }
}

/// The entries `p` names of which something is to be said before it stands in
/// the file `to`; `stays`: it does already, and its text there is not changed.
fn rows(p: &Picked<FoundationType>, to: &Path, stays: bool) -> Vec<Row> {
    let Some(values) = &p.values else {
        return Vec::new();
    };
    let files = library::files_of(&library::folders_of(to), &LISTS);
    let there = library::read_files(&files);
    let mut out: Vec<Row> = Vec::new();
    for place in parts::places(values) {
        let Some(id) = place.id else { continue };
        let at = (place.way, place.key);
        if let Some(r) = (out.iter_mut()).find(|r| r.list == place.list && r.id == id) {
            r.at.push(at);
            continue;
        }
        let own = p.parts.one(place.list, &id).ok();
        let own_ids = |l: List| List::OWN.contains(&l);
        let has = |e: &Entry| {
            e.id == id && (e.list == place.list || own_ids(e.list) && own_ids(place.list))
        };
        let there = match there.one(place.list, &id) {
            Ok((file, e)) => There::Is(file.to_owned(), e.clone()),
            Err(why) if there.all().any(|(_, e)| has(e)) => There::Blocked(why),
            Err(_) => There::Nothing,
        };
        let anew = format!("{id}-2");
        out.push(Row {
            list: place.list,
            id,
            at: vec![at],
            own: own.map(|(file, e)| (file.to_owned(), e.clone())),
            there,
            stays,
            choice: None,
            anew,
        });
    }
    out.retain(|r| match (&r.own, &r.there) {
        (Some((_, own)), There::Is(_, there)) => !alike(own, there),
        (own, There::Is(..)) => own.is_none(),
        // (Found nowhere, now as then.)
        (own, _) => own.is_some(),
    });
    for r in &mut out {
        if r.choices().first() == Some(&Choice::Bring) {
            r.choice = Some(Choice::Bring);
        }
    }
    out
}

impl Carry {
    /// The question before `p` goes to the file `to` (none: every entry it
    /// names is there, the same); `stays`: it stands there already.
    pub fn of(p: &Picked<FoundationType>, to: PathBuf, stays: bool, after: After) -> Option<Self> {
        let rows = rows(p, &to, stays);
        (!rows.is_empty()).then_some(Self {
            rows,
            to,
            says: p.says(),
            after,
            error: None,
        })
    }

    /// Why it cannot go on yet.
    fn why_not(&self) -> Option<String> {
        let open = self.rows.iter().find(|r| r.choice.is_none());
        if let Some(r) = open {
            return Some(format!("Say what is to be done with {}", r.id));
        }
        (self.rows.iter())
            .find(|r| r.choice == Some(Choice::Anew) && r.anew.trim() == r.id)
            .map(|r| format!("{} is taken there: another id", r.id))
    }

    /// The entries written there.
    fn entries(&self) -> Vec<Entry> {
        (self.rows.iter())
            .filter_map(|r| {
                let (_, own) = r.own.as_ref()?;
                match r.choice? {
                    Choice::Bring => Some(own.clone()),
                    Choice::Anew => Some(Entry {
                        id: r.anew.trim().to_owned(),
                        ..own.clone()
                    }),
                    _ => None,
                }
            })
            .collect()
    }

    /// What changes in the foundation there.
    fn changes(&self, p: &Picked<FoundationType>) -> Vec<Does> {
        (self.rows.iter())
            .flat_map(|r| r.at.iter().map(move |(way, key)| (r, way, key)))
            .filter_map(|(r, way, key)| {
                let name = format!("{way}.{key}");
                match r.choice? {
                    Choice::Anew => Some(Does::Set(name, r.anew.trim().into())),
                    Choice::WriteIn => written_in(p, way, &name),
                    _ => None,
                }
            })
            .collect()
    }
}

/// Does `changes` to the text of a foundation.
pub(crate) fn change(doc: &mut Doc, changes: &[Does]) -> Result<(), String> {
    if changes.is_empty() {
        return Ok(());
    }
    doc.edit("Entries for the library there", None, |d| {
        FoundationType::change(d, |d| changes.iter().try_for_each(|c| c.on(d)))
    })
}

impl FoundationPanel {
    /// The question, while it waits.
    pub(crate) fn carry_ui(&mut self, ctx: &egui::Context, host: &Host) {
        let says = self.foundation.as_ref().map(Picked::says);
        self.carry = (self.carry.take()).filter(|c| Some(c.says) == says);
        let Some(c) = &mut self.carry else { return };
        let mut pressed = None;
        let action = match c.after {
            After::Use(..) => "Use it so",
            After::Save(..) => "Save it so",
        };
        egui::Window::new("Entries the foundation names")
            .id(egui::Id::new("foundation-carry"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(560.0);
                tool_window::intro(ui, WHAT, MORE, "carry", || (host.guide)(PARTS_GUIDE));
                ui.weak(format!("To {}", without_home(&c.to)));
                egui::ScrollArea::vertical()
                    .max_height(380.0)
                    .show(ui, |ui| {
                        for (k, r) in c.rows.iter_mut().enumerate() {
                            if k > 0 {
                                ui.separator();
                            }
                            ui.push_id(k, |ui| r.ui(ui));
                        }
                    });
                if let Some(e) = &c.error {
                    error_label(ui, e);
                }
                let why = c.why_not();
                let keys = Keys::Escape;
                pressed = tool_window::buttons(ui, action, why.is_none(), why.as_deref(), keys);
            });
        match pressed {
            Some(Pressed::Action) => self.carry_on(host),
            Some(Pressed::Cancel) => self.carry = None,
            None => {}
        }
    }

    /// Does what was said, and goes on.
    fn carry_on(&mut self, host: &Host) {
        let (Some(c), Some(p)) = (&mut self.carry, &mut self.foundation) else {
            self.carry = None;
            return;
        };
        let (entries, changes) = (c.entries(), c.changes(p));
        if !entries.is_empty() {
            let done = library_of(Some(&c.to), None)
                .ok_or_else(|| "no folder for the library".to_owned())
                .and_then(|dir| write_entries(&dir.join(PARTS_FOLDER), &entries));
            if let Err(e) = done {
                c.error = Some(e);
                return;
            }
        }
        let Some(c) = self.carry.take() else { return };
        let ids: Vec<String> = entries.into_iter().map(|e| e.id).collect();
        match c.after {
            After::Use(want, says) => {
                let Some(at) = &host.choice else { return };
                self.use_them(host, at, want, says, Some((ids, changes)));
            }
            After::Save(then, sure) => {
                if let Err(e) = change(&mut p.doc, &changes) {
                    self.said = Some((format!("Not saved: {e}"), true));
                    return;
                }
                let sure = Sure {
                    of_entries: true,
                    ..sure
                };
                self.save_file(Which::Foundation, Some(c.to), then, sure);
                if let Some((said, false)) = &mut self.said
                    && !ids.is_empty()
                {
                    *said += &format!("; into the library there: {}", ids.join(", "));
                }
            }
        }
    }
}
