// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library of foundation parts as a page of its own: its entries by list,
//! each with its fields, its drawing and the foundations that name it; below
//! them the entries that plugins, the libraries shipped to start with, the
//! program's examples and files opened offer. Those are never named by a foundation directly: taken into the
//! library they are the project's own, and stay as they are when the plugin
//! changes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_core::files::files_with_extension;
use ohl_foundation_link::library::{Offer, folders_from, of_plugins};
use ohl_foundation_model::parts::{
    self, Entry, EntryOrigin, Library, List, PARTS_FILE_EXTENSION, PARTS_FILE_FORMAT,
    PARTS_FILE_VERSION, PARTS_FOLDER, in_words,
};
use ohl_ui::messages::{error_label, message};
use ohl_ui::tool_window::{self, Keys, Pressed};

use crate::doc::{Disk, NotSaved};
use crate::edit::form_at;
use crate::files::{FOUNDATIONS, beside, written};
use crate::forms::NOT_GIVEN;
use crate::parts_drawing;
use crate::parts_forms::{help, of, title};
use crate::picked::Picked;
use crate::tree::{self, Move};

/// Its page and section of the user guide.
pub const PARTS_GUIDE: (&str, &str) = ("user-guide/foundations-app", "the-library-of-parts");

const INTRO: &str = "Concretes, reinforcing steels, micropiles and anchor bolts that foundations name instead of \
     repeating their values.";
const MORE: &str = "A foundation takes the values of an entry it names; a value typed in the foundation counts \
     instead of the entry's, and is said. An entry changed here changes every foundation that names \
     it, and their results are out of date: the page says which they are. Say for each where its \
     values come from. The grey entries below are offered by plugins, as libraries to start \
     with and as examples: take one into the library to use it. Those to start with are common \
     sizes and classes from free data, not a maker's table: compare every value with your \
     supplier's before a real design. The examples are invented, for no real foundation. Nothing \
     is written before Save.";

/// The name of a library's file where there is none yet.
const FIRST: &str = "foundation-parts";

/// How often the files are looked at.
const LOOK: Duration = Duration::from_secs(1);

/// What the page asks of the program round it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// Back to where it was opened from.
    Back,
}

/// The entry looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// Of the library: file, list, row.
    Own(usize, List, usize),
    /// Of those offered.
    Offer(usize),
}

/// A question.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    /// Saved, foundations change: the lines that say which.
    Save(Vec<String>),
    /// File `.0` was written or removed by someone else.
    Changed(usize),
    /// An entry foundations name taken out: which row, and who names it.
    Remove(usize, List, usize, String),
}

/// A foundation's file, when it was written, and the entries it names.
type Names = (Option<SystemTime>, Vec<(List, String)>);

/// A folder of libraries shipped with the program, to be taken from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shipped {
    /// Common sizes and classes to start with.
    ToStartWith(PathBuf),
    /// Invented examples.
    Examples(PathBuf),
}

impl Shipped {
    fn folder(&self) -> &Path {
        match self {
            Self::ToStartWith(d) | Self::Examples(d) => d,
        }
    }

    /// Whose the entries of `file` in it are, in words.
    fn words(&self, file: &Path) -> String {
        if matches!(self, Self::Examples(_)) {
            return "examples of the program, invented".to_owned();
        }
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        let words: Vec<&str> = (stem.split('-'))
            .map(|w| match w {
                "european" => "European",
                "fhwa" => "FHWA",
                w => w,
            })
            .collect();
        format!("{} shipped to start with", words.join(" "))
    }
}

/// The page's state.
#[derive(Default)]
pub struct PartsPage {
    /// The folder of the structures it is the library of.
    dir: Option<PathBuf>,
    /// The folders of what is shipped.
    shipped: Vec<Shipped>,
    files: Vec<Picked<Library>>,
    offered: Vec<Offer>,
    /// Why something offered cannot be read.
    problems: Vec<String>,
    /// Files opened to take entries from.
    opened: Vec<PathBuf>,
    /// What each foundation of the folder names.
    names: BTreeMap<PathBuf, Names>,
    looked: Option<Instant>,
    search: String,
    at: Option<At>,
    ask: Option<Ask>,
    said: Option<(String, bool)>,
}

/// The text of a new library.
fn new_text() -> String {
    format!("format = \"{PARTS_FILE_FORMAT}\"\nversion = {PARTS_FILE_VERSION}\n")
}

/// The folder a library beside the structures in `dir` is kept in: the one
/// there is, else the one it gets.
pub(crate) fn folder_of(dir: &Path) -> PathBuf {
    let all: Vec<PathBuf> = (folders_from(dir).iter())
        .map(|f| f.join(PARTS_FOLDER))
        .collect();
    (all.iter().find(|f| f.is_dir()))
        .or(all.first())
        .cloned()
        .unwrap_or_else(|| dir.join(PARTS_FOLDER))
}

/// Writes `entries` into the library in `folder`, the first file of it (made
/// where there is none), all or none: the file. Refused where an id is there
/// already, and where the file does not read.
pub(crate) fn write_entries(folder: &Path, entries: &[Entry]) -> Result<PathBuf, String> {
    let all = files_with_extension(folder, PARTS_FILE_EXTENSION);
    for f in &all {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let read = parts::read_file(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        if let Some(e) = entries.iter().find(|e| read.iter().any(|r| r.id == e.id)) {
            return Err(format!(
                "{} has an entry {} already: give it another id",
                f.display(),
                e.id
            ));
        }
    }
    let file = (all.first().cloned())
        .unwrap_or_else(|| folder.join(format!("{FIRST}.{PARTS_FILE_EXTENSION}")));
    let mut p = if all.is_empty() {
        Picked::<Library>::new(new_text())
    } else {
        Picked::<Library>::open(file.clone())
    };
    for e in entries {
        add(&mut p, e)?;
    }
    p.read.as_ref().map_err(Clone::clone)?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    match p.doc.save(Some(&file), false) {
        Ok(f) => Ok(f),
        Err(NotSaved::Failed(e)) => Err(e),
        Err(_) => Err(format!(
            "{}: written by another program just now",
            file.display()
        )),
    }
}

/// Puts `entry` behind the others of its list in `p`: its row.
fn add(p: &mut Picked<Library>, entry: &Entry) -> Result<usize, String> {
    let t = tree::table_of(&entry.table()).ok_or("a value of it cannot be written")?;
    let mut row = 0;
    let what = format!("{} {} added", entry.list.words(), entry.id);
    p.doc.edit(&what, None, |d| {
        row = tree::add_row(d, entry.list.key(), t)?;
        Ok(())
    })?;
    p.follow();
    Ok(row)
}

/// The rows of `p` as its text has them now.
fn rows(p: &Picked<Library>) -> Vec<(List, usize, Entry)> {
    of_values(p.values.as_ref())
}

fn of_values(values: Option<&toml::Table>) -> Vec<(List, usize, Entry)> {
    let library = values.and_then(|v| toml::Value::Table(v.clone()).try_into::<Library>().ok());
    (library.iter())
        .flat_map(|l| l.rows().map(|(l, k, t)| (l, k, Entry::of(l, t))))
        .collect()
}

/// A file's name.
fn file_name(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// The first few of `names`.
fn some(names: &[String]) -> String {
    const SOME: usize = 6;
    let shown = names[..names.len().min(SOME)].join(", ");
    match names.len().saturating_sub(SOME) {
        0 => shown,
        n => format!("{shown} and {n} more"),
    }
}

impl PartsPage {
    /// The library beside the structures in the folder `dir`, with what is
    /// `shipped` offered. Changes not saved of another folder's stay where
    /// they are, and that one is shown.
    pub fn open(&mut self, dir: &Path, shipped: Vec<Shipped>) {
        let same = self.dir.as_deref() == Some(dir);
        if !same && self.unsaved().is_empty() {
            *self = Self {
                dir: Some(dir.to_path_buf()),
                opened: std::mem::take(&mut self.opened),
                search: std::mem::take(&mut self.search),
                ..Self::default()
            };
        } else if !same {
            let text = "Shown is the library with changes not saved: save them first";
            self.said = Some((text.to_owned(), true));
        }
        self.shipped = shipped;
        self.look(true);
        self.offers();
    }

    /// The folder of the structures it is the library of.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The entry with this id shown.
    pub fn show(&mut self, id: &str) {
        let found = self.files.iter().enumerate().find_map(|(f, p)| {
            let all = rows(p);
            all.iter()
                .find(|(_, _, e)| e.id == id)
                .map(|(l, k, _)| At::Own(f, *l, *k))
        });
        self.at = found.or(self.at);
        self.search.clear();
    }

    /// Everything offered, read anew.
    fn offers(&mut self) {
        let Some(dir) = &self.dir else { return };
        let (mut out, mut problems) = of_plugins(&[dir]);
        let mut from_file = |from: &str, file: &Path| match Offer::of_file(from, file) {
            Ok(all) => out.extend(all),
            Err(e) => problems.push(e),
        };
        for f in &self.opened {
            from_file(&format!("file {}", file_name(f)), f);
        }
        let shipped = (self.shipped.iter())
            .flat_map(|s| {
                let files = files_with_extension(s.folder(), PARTS_FILE_EXTENSION);
                files.into_iter().map(|f| (s.words(&f), f))
            })
            .collect::<Vec<_>>();
        for (from, f) in shipped {
            // (In the examples' own folder they are the library itself.)
            let own = |p: &Picked<Library>| p.doc.path().and_then(|p| p.canonicalize().ok());
            let at = f.canonicalize().ok();
            if at.is_none() || !self.files.iter().any(|p| own(p) == at) {
                from_file(&from, &f);
            }
        }
        if let Some(At::Offer(k)) = self.at
            && self.offered.get(k) != out.get(k)
        {
            self.at = None;
        }
        (self.offered, self.problems) = (out, problems);
    }

    /// Everything on the disk looked at that can have changed.
    fn look(&mut self, now: bool) {
        if !now && self.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return;
        }
        self.looked = Some(Instant::now());
        let Some(dir) = self.dir.clone() else { return };
        for p in &mut self.files {
            p.look(None);
        }
        // Files that came, and those that went without a change here.
        let there = files_with_extension(&folder_of(&dir), PARTS_FILE_EXTENSION);
        let at = self.at;
        let shown = match at {
            Some(At::Own(f, ..)) => {
                (self.files.get(f)).map(|p| p.doc.path().map(Path::to_path_buf))
            }
            _ => None,
        };
        self.files.retain(|p| {
            let known = (p.doc.path()).is_none_or(|f| there.iter().any(|t| t == f));
            known || p.unsaved()
        });
        for f in &there {
            if !self.files.iter().any(|p| p.doc.path() == Some(f)) {
                self.files.push(Picked::open(f.clone()));
            }
        }
        if let (Some(At::Own(_, l, k)), Some(path)) = (at, shown) {
            let f = (self.files.iter()).position(|p| p.doc.path() == path.as_deref());
            self.at = f.map(|f| At::Own(f, l, k));
        }
        // What the foundations name.
        let files = beside(Some(&dir), FOUNDATIONS);
        self.names.retain(|f, _| files.contains(f));
        for f in files {
            let at = written(&f);
            if self.names.get(&f).is_some_and(|(t, _)| *t == at) {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            let values: toml::Table = toml::from_str(&text).unwrap_or_default();
            let named = (parts::places(&values).into_iter())
                .filter_map(|p| Some((p.list, p.id?)))
                .collect();
            self.names.insert(f, (at, named));
        }
    }

    /// The foundations of the folder that name the entry `id`.
    fn used_by(&self, id: &str) -> Vec<String> {
        (self.names.iter())
            .filter(|(_, (_, all))| (all.iter()).any(|(l, i)| i == id && List::OWN.contains(l)))
            .map(|(f, _)| crate::files::name(f))
            .collect()
    }

    /// The names of the files with changes not saved.
    pub fn unsaved(&self) -> Vec<String> {
        (self.files.iter())
            .filter(|p| p.unsaved())
            .map(|p| {
                p.doc
                    .path()
                    .map_or_else(|| "new library".to_owned(), file_name)
            })
            .collect()
    }

    /// Drops them.
    pub fn drop_changes(&mut self) {
        self.files.clear();
        (self.at, self.ask, self.looked) = (None, None, None);
    }

    /// Whether a question waits.
    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }

    /// Escape on it: nothing is done.
    pub fn cancel_question(&mut self) {
        self.ask = None;
    }

    /// The file whose steps undo and redo go through.
    fn edited(&self) -> Option<usize> {
        match self.at {
            Some(At::Own(f, ..)) => Some(f),
            _ => (self.files.iter()).position(|p| p.doc.undo_name().is_some()),
        }
        .filter(|f| *f < self.files.len())
    }

    /// What undo would take back.
    pub fn undo_name(&self) -> Option<String> {
        (self.files[self.edited()?].doc.undo_name()).map(str::to_owned)
    }

    /// What redo would make again.
    pub fn redo_name(&self) -> Option<String> {
        (self.files[self.edited()?].doc.redo_name()).map(str::to_owned)
    }

    /// Takes the last step back.
    pub fn undo(&mut self) {
        self.step(|p| p.doc.undo());
    }

    /// Makes it again.
    pub fn redo(&mut self) {
        self.step(|p| p.doc.redo());
    }

    fn step(&mut self, does: impl FnOnce(&mut Picked<Library>) -> Option<String>) {
        if let Some(f) = self.edited() {
            let p = &mut self.files[f];
            p.editing.forget();
            does(p);
            p.follow();
        }
        self.said = None;
    }

    /// Saves all changes, asked first where they change foundations: whether
    /// nothing is left to save.
    pub fn save(&mut self) -> bool {
        let words = self.changes();
        if words.is_empty() {
            self.write(None)
        } else {
            self.ask = Some(Ask::Save(words));
            false
        }
    }

    /// What saving changes for the foundations, a line each entry.
    fn changes(&self) -> Vec<String> {
        // (All files together: an entry moved from one to the other is there.)
        let now: Vec<Entry> = (self.files.iter())
            .flat_map(|p| rows(p).into_iter().map(|r| r.2))
            .collect();
        let mut out = Vec::new();
        for p in self.files.iter().filter(|p| p.unsaved()) {
            let base: Option<toml::Table> = p.doc.base().parse().ok();
            for (_, _, e) in of_values(base.as_ref()) {
                let by = self.used_by(&e.id);
                if by.is_empty() {
                    continue;
                }
                let same = |n: &&Entry| n.list == e.list && n.id == e.id;
                match now.iter().find(same) {
                    Some(n) if n.canonical() == e.canonical() => {}
                    Some(_) => out.push(format!(
                        "{} is changed: the results of {} are out of date then",
                        e.id,
                        some(&by)
                    )),
                    None => out.push(format!(
                        "{} is not there any more: {} find nothing under its name",
                        e.id,
                        some(&by)
                    )),
                }
            }
        }
        out
    }

    /// Writes every file with changes; `over`: this one whatever is on the
    /// disk.
    fn write(&mut self, over: Option<usize>) -> bool {
        let Some(dir) = self.dir.clone() else {
            return false;
        };
        let folder = folder_of(&dir);
        let mut saved = Vec::new();
        for f in 0..self.files.len() {
            let p = &mut self.files[f];
            if !p.unsaved() {
                continue;
            }
            let why = (p.editing.unread.values().next())
                .map(|u| format!("\"{}\" does not read: {}", u.text, u.why))
                .or_else(|| {
                    let e = p.read.as_ref().err()?;
                    Some(format!(
                        "{e}. No foundation could read any entry of the file then"
                    ))
                });
            if let Some(why) = why {
                self.said = Some((format!("Not saved: {why}"), true));
                return false;
            }
            let to = match p.doc.path() {
                Some(f) => f.to_path_buf(),
                None => folder.join(format!("{FIRST}.{PARTS_FILE_EXTENSION}")),
            };
            if let Err(e) = std::fs::create_dir_all(&folder) {
                self.said = Some((format!("Not saved: {}: {e}", folder.display()), true));
                return false;
            }
            // (Made by someone else since the page was opened.)
            if p.doc.path().is_none() && to.exists() {
                let text = format!("Not saved: {} is there by now", to.display());
                self.said = Some((text, true));
                return false;
            }
            match p.doc.save(Some(&to), over == Some(f)) {
                Ok(f) => saved.push(file_name(&f)),
                Err(NotSaved::Failed(e)) => {
                    self.said = Some((format!("Not saved: {e}"), true));
                    return false;
                }
                Err(_) => {
                    self.ask = Some(Ask::Changed(f));
                    return false;
                }
            }
        }
        if !saved.is_empty() {
            self.said = Some((format!("Saved: {}", saved.join(", ")), false));
        }
        true
    }

    /// The file new entries go into: the one looked at, else the first, else a
    /// new one.
    fn target(&mut self) -> usize {
        if let Some(At::Own(f, ..)) = self.at
            && f < self.files.len()
        {
            return f;
        }
        if self.files.is_empty() {
            self.files.push(Picked::new(new_text()));
        }
        0
    }

    /// Whether the library has the id already, and as what.
    fn there(&self, id: &str) -> Option<Entry> {
        (self.files.iter())
            .flat_map(rows)
            .map(|r| r.2)
            .find(|e| e.id == id)
    }

    /// Takes the entry offered into the library.
    fn take(&mut self, k: usize) {
        let Some(o) = self.offered.get(k) else {
            return;
        };
        let e = o.taken();
        if self.there(&e.id).is_some() {
            return;
        }
        let f = self.target();
        self.said = Some(match add(&mut self.files[f], &e) {
            Ok(row) => {
                self.at = Some(At::Own(f, e.list, row));
                (
                    format!("{} taken into the library: Save writes it", e.id),
                    false,
                )
            }
            Err(why) => (format!("{} not taken: {why}", e.id), true),
        });
    }

    /// Takes the entry with this id from what is offered.
    pub fn take_offered(&mut self, id: &str) {
        if let Some(k) = self.offered.iter().position(|o| o.entry.id == id) {
            self.take(k);
        }
    }

    /// A new entry of `list`, empty.
    pub fn new_entry(&mut self, list: List) {
        let f = self.target();
        let p = &mut self.files[f];
        let row = rows(p).iter().filter(|r| r.0 == list).count();
        let done = p.doc.edit(&format!("{} added", list.words()), None, |d| {
            tree::row(d, list.key(), row.saturating_sub(1), Move::Add)
        });
        p.follow();
        match done {
            Ok(()) => self.at = Some(At::Own(f, list, row)),
            Err(e) => self.said = Some((e, true)),
        }
        self.search.clear();
    }

    fn copy(&mut self, f: usize, list: List, k: usize) {
        let Some((_, _, e)) = rows(&self.files[f])
            .into_iter()
            .find(|r| (r.0, r.1) == (list, k))
        else {
            return;
        };
        let id = (1..)
            .map(|n| match n {
                1 => format!("{}-copy", e.id),
                n => format!("{}-copy-{n}", e.id),
            })
            .find(|id| self.there(id).is_none())
            .unwrap_or_default();
        let copy = Entry { id, ..e };
        match add(&mut self.files[f], &copy) {
            Ok(row) => self.at = Some(At::Own(f, list, row)),
            Err(e) => self.said = Some((e, true)),
        }
    }

    fn remove(&mut self, f: usize, list: List, k: usize) {
        let p = &mut self.files[f];
        p.editing.forget();
        let done = p.doc.edit(&format!("{} removed", list.words()), None, |d| {
            tree::row(d, list.key(), k, Move::Remove)
        });
        p.follow();
        self.at = None;
        if let Err(e) = done {
            self.said = Some((e, true));
        }
    }

    fn import(&mut self) {
        let dialog = rfd::FileDialog::new().add_filter("Foundation parts", &[PARTS_FILE_EXTENSION]);
        if let Some(f) = dialog.pick_file() {
            self.offer_file(f);
        }
    }

    /// The entries of `file` offered too.
    pub fn offer_file(&mut self, file: PathBuf) {
        if !self.opened.contains(&file) {
            self.opened.push(file);
        }
        self.offers();
    }

    fn export(&mut self) {
        let Some(f) = self.edited().or((!self.files.is_empty()).then_some(0)) else {
            return;
        };
        let p = &self.files[f];
        let name = p
            .doc
            .path()
            .map_or_else(|| format!("{FIRST}.{PARTS_FILE_EXTENSION}"), file_name);
        let dialog = rfd::FileDialog::new()
            .add_filter("Foundation parts", &[PARTS_FILE_EXTENSION])
            .set_file_name(name);
        if let Some(asked) = dialog.save_file() {
            let to = asked.with_extension(PARTS_FILE_EXTENSION);
            let at = to.display();
            // (The dialog asked for the name typed only.)
            let written = if to != asked && to.exists() {
                Err("there already, choose it by its whole name".to_owned())
            } else {
                ohl_structure_edit::write_whole(&to, p.doc.text().as_bytes())
                    .map_err(|e| e.to_string())
            };
            self.said = Some(match written {
                Ok(()) => (format!("A copy written: {at}"), false),
                Err(e) => (format!("{at}: {e}"), true),
            });
        }
    }

    /// The page.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        guide: &dyn Fn((&'static str, &'static str)) -> Result<(), String>,
    ) -> Option<Wanted> {
        self.look(false);
        ui.ctx().request_repaint_after(LOOK);
        let mut wanted = None;
        tool_window::intro(ui, INTRO, MORE, "foundation-parts", || guide(PARTS_GUIDE));
        self.buttons(ui, &mut wanted);
        if let Some((text, error)) = &self.said {
            if *error {
                error_label(ui, text);
            } else {
                message(ui, egui::RichText::new(text).weak(), None);
            }
        }
        for p in &self.files {
            if p.values.is_none() || p.doc.unread.is_some() {
                let why = p.read.as_ref().err().cloned().unwrap_or_default();
                error_label(ui, why);
            }
        }
        for p in &self.problems {
            error_label(ui, format!("Not offered: {p}"));
        }
        ui.separator();
        egui::Panel::left("foundation-parts-list")
            .resizable(true)
            .default_size(330.0)
            .show(ui, |ui| self.list(ui));
        egui::ScrollArea::both()
            .id_salt("foundation-parts-entry")
            .auto_shrink([false, false])
            .show(ui, |ui| self.entry(ui));
        self.question(ui.ctx());
        wanted
    }

    fn buttons(&mut self, ui: &mut egui::Ui, wanted: &mut Option<Wanted>) {
        let unsaved = self.unsaved();
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Back")
                .on_hover_text("To the structure or the table; changes stay here until saved")
                .clicked()
            {
                *wanted = Some(Wanted::Back);
            }
            let save = ui.add_enabled(!unsaved.is_empty(), egui::Button::new("Save"));
            let save = save
                .on_hover_text("Writes the changes into the library's files")
                .on_disabled_hover_text("Nothing to save");
            if save.clicked() {
                self.save();
            }
            let new = ui.menu_button("New\u{2026}", |ui| {
                for l in List::OWN {
                    let words = crate::edit::capital(l.words());
                    if ui.button(words).on_hover_text(help(l)).clicked() {
                        self.new_entry(l);
                    }
                }
            });
            new.response.on_hover_text("An entry without a value");
            for (what, name) in [("Undo", self.undo_name()), ("Redo", self.redo_name())] {
                let tip = match &name {
                    Some(n) => format!("{what}: {n}"),
                    None => format!("Nothing to {}", what.to_lowercase()),
                };
                let b = ui.add_enabled(name.is_some(), egui::Button::new(what));
                if b.on_hover_text(&tip).on_disabled_hover_text(&tip).clicked() {
                    if what == "Undo" {
                        self.undo();
                    } else {
                        self.redo();
                    }
                }
            }
            if ui
                .button("From a file\u{2026}")
                .on_hover_text(
                    "The entries of another library file (.ohlfparts), offered below to be taken",
                )
                .clicked()
            {
                self.import();
            }
            if ui
                .add_enabled(!self.files.is_empty(), egui::Button::new("Export\u{2026}"))
                .on_hover_text("A copy of the file of the entry shown, to pass on")
                .clicked()
            {
                self.export();
            }
            if !unsaved.is_empty() {
                let text = format!("* not saved: {}", unsaved.join(", "));
                ui.colored_label(ui.visuals().warn_fg_color, text);
            }
        });
    }

    /// Whether `e` is looked for.
    fn searched(&self, e: &Entry, from: &str) -> bool {
        let all = format!("{} {} {} {} {from}", e.id, e.name, e.in_short(), e.source);
        let all = all.to_lowercase();
        (self.search.to_lowercase().split_whitespace()).all(|w| all.contains(w))
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        let hint = "Search: id, name, value, document";
        let search = egui::TextEdit::singleline(&mut self.search).hint_text(hint);
        ui.add(search.desired_width(f32::INFINITY));
        let mut pick = None;
        let mut take = Vec::new();
        egui::ScrollArea::vertical()
            .id_salt("foundation-parts-lists")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let own: Vec<_> = self.files.iter().map(rows).enumerate().collect();
                for list in List::OWN {
                    tool_window::heading(ui, title(list), help(list));
                    let mut any = false;
                    for (f, all) in &own {
                        for (l, k, e) in all.iter().filter(|r| r.0 == list) {
                            if !self.searched(e, "") {
                                continue;
                            }
                            any = true;
                            let at = At::Own(*f, *l, *k);
                            let way = format!("{}.{k}", l.key());
                            let wrong = self.files[*f].looked.problems.iter();
                            let missing = self.files[*f].looked.missing.iter().map(|m| &m.0);
                            let bad = (wrong.map(|p| &p.at).chain(missing))
                                .any(|p| *p == way || p.starts_with(&format!("{way}.")));
                            if line(ui, e, self.at == Some(at), bad, false).clicked() {
                                pick = Some(at);
                            }
                        }
                    }
                    if !any {
                        ui.weak(if self.search.trim().is_empty() {
                            "none yet"
                        } else {
                            "none found"
                        });
                    }
                    ui.add_space(4.0);
                }
                ui.separator();
                tool_window::heading(
                    ui,
                    "Offered",
                    "Not in the library: entries of the plugins found, of files opened, the \
                     libraries shipped to start with and the program's examples. Click one to \
                     look at it and to take it",
                );
                let mut last = "";
                for (k, o) in self.offered.iter().enumerate() {
                    if !self.searched(&o.entry, &o.from) {
                        continue;
                    }
                    if o.from != last {
                        last = &o.from;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(crate::edit::capital(&o.from));
                            let new: Vec<usize> = (self.offered.iter().enumerate())
                                .filter(|(_, n)| {
                                    n.from == o.from
                                        && self.searched(&n.entry, &n.from)
                                        && self.there(&n.entry.id).is_none()
                                })
                                .map(|(k, _)| k)
                                .collect();
                            if new.len() > 1
                                && ui
                                    .small_button(format!("Take all {}", new.len()))
                                    .on_hover_text("Those listed here that the library has not")
                                    .clicked()
                            {
                                take = new;
                            }
                        });
                    }
                    let at = At::Offer(k);
                    if line(ui, &o.entry, self.at == Some(at), false, true).clicked() {
                        pick = Some(at);
                    }
                }
                if last.is_empty() {
                    ui.weak("nothing found");
                }
            });
        if let Some(at) = pick {
            self.at = Some(at);
            self.said = None;
        }
        let n = take.len();
        for k in take {
            self.take(k);
        }
        if n > 0 {
            self.said = Some((format!("{n} entries taken: Save writes them"), false));
        }
    }

    fn entry(&mut self, ui: &mut egui::Ui) {
        match self.at {
            None => {
                ui.add_space(8.0);
                ui.weak("Pick an entry on the left, or New\u{2026}");
            }
            Some(At::Offer(k)) => self.offer(ui, k),
            Some(At::Own(f, list, k)) => self.own(ui, f, list, k),
        }
    }

    /// An entry of the library: its drawing, who names it, its fields.
    fn own(&mut self, ui: &mut egui::Ui, f: usize, list: List, k: usize) {
        let there = (self.files.get(f)).and_then(|p| {
            let all = rows(p);
            all.into_iter().find(|r| (r.0, r.1) == (list, k))
        });
        // (Gone by an undo, or from its file.)
        let Some((_, _, e)) = there else {
            self.at = None;
            return;
        };
        let by = self.used_by(&e.id);
        let mut does = None;
        ui.horizontal(|ui| {
            ui.strong(format!(
                "{}: {}",
                crate::edit::capital(list.words()),
                e.title()
            ));
            if ui
                .small_button("Copy")
                .on_hover_text("Another entry with these values, to change them there")
                .clicked()
            {
                does = Some(Move::Copy);
            }
            if ui
                .small_button("Remove")
                .on_hover_text("Out of the library; written with Save")
                .clicked()
            {
                does = Some(Move::Remove);
            }
        });
        if by.is_empty() {
            ui.weak("No foundation in this folder names it");
        } else {
            ui.add(egui::Label::new(format!("Named by {}", some(&by))).wrap())
                .on_hover_text(by.join("\n"));
        }
        let p = &mut self.files[f];
        if let Some(path) = p.doc.path() {
            let shown = egui::RichText::new(format!("In {}", file_name(path))).weak();
            ui.label(shown).on_hover_text(path.display().to_string());
        }
        if e.origin == Some(EntryOrigin::Example) {
            ui.colored_label(ui.visuals().warn_fg_color, INVENTED);
        }
        // (Newer in the plugin it was taken from, or changed here.)
        let theirs = (self.offered.iter())
            .find(|o| o.entry.id == e.id && o.from.starts_with("plugin "))
            .filter(|o| !e.same_values(&o.entry));
        if let Some(o) = theirs {
            let text = format!(
                "The {} says otherwise by now: {}",
                o.from,
                differs(&e, &o.entry)
            );
            message(ui, text, Some(ui.visuals().warn_fg_color));
        }
        if let Some(why) = p.said.take() {
            self.said = Some((why, true));
        }
        parts_drawing::draw(ui, &e);
        ui.add_space(4.0);
        if form_at(ui, p, of(list), &format!("{}.{k}", list.key())) {
            self.said = None;
            ui.ctx().request_repaint();
        }
        match does {
            Some(Move::Copy) => self.copy(f, list, k),
            Some(Move::Remove) if by.is_empty() => self.remove(f, list, k),
            Some(Move::Remove) => self.ask = Some(Ask::Remove(f, list, k, some(&by))),
            _ => {}
        }
    }

    /// An entry offered: what it says, and the button that takes it.
    fn offer(&mut self, ui: &mut egui::Ui, k: usize) {
        let Some(o) = self.offered.get(k) else {
            self.at = None;
            return;
        };
        let e = &o.entry;
        let mut take = false;
        ui.strong(format!(
            "{}: {}",
            crate::edit::capital(e.list.words()),
            e.title()
        ));
        ui.weak(crate::edit::capital(&format!(
            "{}, not in the library",
            o.from
        )))
        .on_hover_text(o.file.display().to_string());
        match self.there(&e.id) {
            None => {
                let r = ui.button("Take into the library");
                let tip = "A copy, the library's own from then on: it stays as it is when the \
                           plugin or the file changes";
                take = r.on_hover_text(tip).clicked();
            }
            Some(own) if own.same_values(e) => {
                ui.label("The library has it, with the same values");
            }
            Some(own) => {
                let text = format!(
                    "The library has an entry {} with other values: {}",
                    e.id,
                    differs(&own, e)
                );
                message(ui, text, Some(ui.visuals().warn_fg_color));
            }
        }
        if e.origin == Some(EntryOrigin::Example) {
            ui.colored_label(ui.visuals().warn_fg_color, INVENTED);
        }
        parts_drawing::draw(ui, e);
        egui::Grid::new("foundation-parts-offer")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for (key, v) in &e.table() {
                    ui.weak(label_of(e.list, key));
                    let words = match (key.as_str(), e.origin) {
                        ("origin", Some(o)) => o.words().to_owned(),
                        _ => in_words(v),
                    };
                    ui.add(egui::Label::new(words).wrap_mode(egui::TextWrapMode::Extend));
                    ui.end_row();
                }
            });
        if take {
            self.take(k);
        }
    }

    fn question(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.ask.clone() else {
            return;
        };
        let gone = match &ask {
            Ask::Changed(f) => self.files.get(*f).is_some_and(|p| p.doc.disk == Disk::Gone),
            _ => false,
        };
        let (heading, lines, action) = match &ask {
            Ask::Save(all) => ("Foundations use these entries", all.clone(), "Save"),
            Ask::Remove(_, _, _, by) => (
                "Foundations use this entry",
                vec![format!(
                    "{by} name it. Without it they do not read until another one is picked there."
                )],
                "Remove",
            ),
            Ask::Changed(_) if gone => (
                "The file changed",
                vec!["The library's file is not there any more. Write it anew?".to_owned()],
                "Write it anew",
            ),
            Ask::Changed(_) => (
                "The file changed",
                vec![
                    "The library's file was written by another program since it was read here. \
                     Overwriting it loses what was written there."
                        .to_owned(),
                ],
                "Overwrite",
            ),
        };
        let mut pressed = None;
        let mut take = false;
        egui::Window::new(heading)
            .id(egui::Id::new("foundation-parts-question"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for l in &lines {
                            ui.label(l);
                        }
                    });
                let theirs = matches!(ask, Ask::Changed(_)) && !gone;
                let (p, t) =
                    tool_window::buttons_with(ui, action, true, None, Keys::Escape, |ui| {
                        theirs
                            && ui
                                .button("Take the file's")
                                .on_hover_text(
                                    "What the file says now; Undo brings your changes back",
                                )
                                .clicked()
                    });
                (pressed, take) = (p, t);
            });
        if !take && pressed.is_none() {
            return;
        }
        self.ask = None;
        match ask {
            Ask::Changed(f) if take => {
                if let Some(p) = self.files.get_mut(f) {
                    p.doc.take_disk();
                    p.editing.forget();
                    p.follow();
                }
            }
            _ if pressed != Some(Pressed::Action) => {}
            Ask::Save(_) => {
                self.write(None);
            }
            Ask::Changed(f) => {
                self.write(Some(f));
            }
            Ask::Remove(f, list, k, _) => self.remove(f, list, k),
        }
    }

    /// Yes to the question that waits.
    pub fn answer_yes(&mut self) {
        match self.ask.take() {
            Some(Ask::Save(_)) => {
                self.write(None);
            }
            Some(Ask::Changed(f)) => {
                self.write(Some(f));
            }
            Some(Ask::Remove(f, list, k, _)) => self.remove(f, list, k),
            None => {}
        }
    }
}

/// Said at an example.
const INVENTED: &str = "Invented, an example: for no real foundation";

/// The name of the field `key` of an entry of `list`.
fn label_of(list: List, key: &str) -> String {
    use crate::forms::Part;
    let found = of(list).iter().find_map(|p| match p {
        Part::One(f) if f.key == key => Some(f.label),
        Part::Either(e) => (e.options.iter().flat_map(|o| o.1))
            .find(|f| f.key == key)
            .map(|f| f.label),
        Part::Sub(s) if s.key == key => Some(s.title),
        Part::Rows(r) if r.key == key => Some(r.title),
        _ => None,
    });
    found.unwrap_or(key).to_owned()
}

/// Where the library's entry `own` says something else than `other`.
fn differs(own: &Entry, other: &Entry) -> String {
    if own.list != other.list {
        return format!("it is a {}", own.list.words());
    }
    let words = |e: &Entry, k: &str| e.values.get(k).map_or(NOT_GIVEN.to_owned(), in_words);
    let mut keys: Vec<&String> = own.values.keys().chain(other.values.keys()).collect();
    keys.sort();
    keys.dedup();
    let all: Vec<String> = (keys.into_iter())
        .filter(|k| own.values.get(*k) != other.values.get(*k))
        .map(|k| {
            let label = label_of(own.list, k);
            format!("{label} {} instead of {}", words(own, k), words(other, k))
        })
        .collect();
    all.join("; ")
}

/// A line of the list.
fn line(ui: &mut egui::Ui, e: &Entry, on: bool, bad: bool, grey: bool) -> egui::Response {
    let name = match e.title() {
        "" => "(no id yet)",
        t => t,
    };
    let mut name = egui::RichText::new(name);
    if bad {
        name = name.color(ui.visuals().error_fg_color);
    } else if grey {
        name = name.weak();
    }
    let short = e.in_short();
    let mut tip = e.id.clone();
    if !short.is_empty() {
        tip += &format!("\n{short}");
    }
    if let Some(o) = e.origin {
        tip += &format!("\n{}: {}", o.words(), e.source);
    }
    if bad {
        tip += "\nSomething is missing or cannot be so";
    }
    ui.selectable_label(on, name).on_hover_text(tip)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn examples() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations")
    }

    /// A folder with a foundation that names entries, without a library.
    fn folder(tag: &str) -> PathBuf {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-parts-{tag}-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Foundations")).unwrap();
        let from = examples().join("pad-on-named-micropiles.ohlfo");
        std::fs::copy(from, dir.join("Foundations/pad.ohlfo")).unwrap();
        dir
    }

    /// Taken, saved, named, changed, removed: what each says and leaves.
    #[test]
    fn an_entry_offered_is_taken_changed_and_removed() {
        let dir = folder("take");
        let mut p = PartsPage::default();
        p.open(&dir, vec![Shipped::Examples(examples().join(PARTS_FOLDER))]);
        assert!(p.files.is_empty() && p.offered.len() >= 6);
        p.take_offered("example-pile-180");
        assert_eq!(p.unsaved(), ["new library"]);
        assert!(p.save(), "{:?} {:?}", p.said, p.ask);
        let file = dir.join("FoundationParts/foundation-parts.ohlfparts");
        let text = std::fs::read_to_string(&file).unwrap();
        let read = parts::read_file(&text).unwrap();
        assert_eq!(read.len(), 1);
        assert!(read[0].note.contains("Taken from the examples"), "{text}");
        // The same id is not taken twice.
        p.take_offered("example-pile-180");
        assert!(p.unsaved().is_empty());
        assert_eq!(p.used_by("example-pile-180"), ["pad"]);
        // Changed: who is concerned is asked before it is written.
        let at = p.files[0].doc.edit("wall", None, |d| {
            tree::set(d, "micropile.0.casing.wall", "7 mm".into())
        });
        at.unwrap();
        p.files[0].follow();
        assert!(!p.save());
        assert!(matches!(&p.ask, Some(Ask::Save(l)) if l[0].contains("the results of pad")));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        p.answer_yes();
        assert!(std::fs::read_to_string(&file).unwrap().contains("7 mm"));
        let o = p.offered.iter().find(|o| o.entry.id == "example-pile-180");
        let words = differs(&p.there("example-pile-180").unwrap(), &o.unwrap().entry);
        assert!(
            words.contains("wall 7 mm") && words.contains("wall 8 mm"),
            "{words}"
        );
        // A name in it no foundation names: saved without a question.
        p.new_entry(List::Concrete);
        assert!(!p.save(), "an empty entry");
        assert!(p.said.as_ref().unwrap().0.starts_with("Not saved"));
        p.undo();
        assert!(p.unsaved().is_empty());
        p.remove(0, List::Micropile, 0);
        assert!(!p.save());
        assert!(matches!(&p.ask, Some(Ask::Save(l)) if l[0].contains("find nothing")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The libraries to start with are offered by name before the invented
    /// examples, and are all taken as they are.
    #[test]
    fn the_libraries_to_start_with_are_offered() {
        let dir = folder("start");
        let start = examples().join("../../libraries/start/foundation-parts");
        let mut p = PartsPage::default();
        let from = vec![
            Shipped::ToStartWith(start),
            Shipped::Examples(examples().join(PARTS_FOLDER)),
        ];
        p.open(&dir, from);
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        let mut names: Vec<&str> = p.offered.iter().map(|o| o.from.as_str()).collect();
        names.retain(|n| !n.starts_with("plugin "));
        names.dedup();
        assert_eq!(
            names,
            [
                "European concretes shipped to start with",
                "European reinforcing steels shipped to start with",
                "FHWA micropile parts shipped to start with",
                "metric anchor bolts shipped to start with",
                "examples of the program, invented"
            ]
        );
        // An id of its own each, plugins' and examples' included.
        let mut ids: Vec<&str> = p.offered.iter().map(|o| o.entry.id.as_str()).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n);
        let all: Vec<usize> = (p.offered.iter().enumerate())
            .filter(|(_, o)| o.from.contains("to start with"))
            .map(|(k, _)| k)
            .collect();
        assert_eq!(all.len(), 41);
        for k in all {
            assert_ne!(p.offered[k].entry.origin, Some(EntryOrigin::Example));
            p.take(k);
        }
        assert!(p.save(), "{:?} {:?}", p.said, p.ask);
        let file = dir.join("FoundationParts/foundation-parts.ohlfparts");
        let read = parts::read_file(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(read.len(), 41);
        let c = read.iter().find(|e| e.id == "en-c30-37").unwrap();
        assert!(
            c.note.contains("Taken from the European concretes"),
            "{}",
            c.note
        );
        assert!(c.source.contains("one source only"), "{}", c.source);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_entry_is_written_into_the_library() {
        let dir = folder("write");
        let e = |id: &str| {
            let t =
                format!("id = \"{id}\"\norigin = \"test\"\nsource = \"s\"\nstrength = \"30 MPa\"");
            Entry::of(List::Concrete, &toml::from_str(&t).unwrap())
        };
        let f = write_entries(&folder_of(&dir), &[e("a")]).unwrap();
        assert_eq!(write_entries(&folder_of(&dir), &[e("b")]).unwrap(), f);
        assert!(
            write_entries(&folder_of(&dir), &[e("a")])
                .unwrap_err()
                .contains("another id")
        );
        assert!(write_entries(&folder_of(&dir), &[e("not good")]).is_err());
        let read = parts::read_file(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let ids: Vec<&str> = read.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
