// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The pages a foundation and a ground are edited on, and what saving and
//! leaving them asks. Nothing is written into a file but by Save, and never
//! over what someone else wrote there without a question.

use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_foundation_link::FootMovements;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_ui::messages::{error_label, message};
use ohl_ui::tool_window::{self, Keys, Pressed};

use crate::carry::{After, Carry};
use crate::doc::{Disk, NotSaved};
use crate::edit::form;
use crate::files::{FOUNDATIONS, GROUNDS, MOVEMENTS};
use crate::forms::{self, NEW, NEW_GROUND, NEW_MEASURED, new_foundation};
use crate::found;
use crate::panel::{Asked, FoundationPanel, Host, TITLE, save_as};
use crate::picked::{Kept, Picked};

/// The user guide on a foundation's page.
pub const EDIT_GUIDE: (&str, &str) = ("user-guide/foundations-app", "make-or-edit-a-foundation");
/// On a ground's.
pub const GROUND_GUIDE: (&str, &str) = ("user-guide/foundations-app", "make-or-edit-a-ground");
/// On measured foot movements.
pub const MEASURED_GUIDE: (&str, &str) = ("user-guide/foundations-app", "feet-that-have-moved");
/// On saving.
pub const SAVE_GUIDE: (&str, &str) = ("user-guide/foundations-app", "saving");

const FOUNDATION_INTRO: &str = "The measures and the concrete of the foundation. The 3D view and the Section follow while \
     you type.";
const FOUNDATION_MORE: &str = "A number alone takes the unit that stood in the field, else the one named in its (?): write \
     2400 mm or 2.4 m. What is needed and empty says so; no value is filled in for you. What the \
     calculation cannot take is said at its field. While a field does not read, the 3D view shows \
     the foundation as it was before. Comments and keys the program does not know stay in the \
     file. Nothing is written before Save.";
const GROUND_INTRO: &str =
    "The layers of the ground and the water in it, each value with where it comes from.";
const GROUND_MORE: &str = "Values from a map, typical ones and assumed ones have still to be confirmed at the site: they \
     are marked here, in the Section and in every result. A value not given is missing, not zero: \
     a method that needs it is not calculated and names it. A number alone takes the unit that \
     stood in the field, else the one named in its (?). Comments and keys the program does not \
     know stay in the file. Nothing is written before Save.";

const MEASURED_INTRO: &str = "How far this structure's feet were measured to have moved. Every load case is solved with and \
     without it, and the worse of the two counts.";
const MEASURED_MORE: &str = "For a structure in no line; one in a line has its movements there (OHL-Design, Foot \
     movements\u{2026}). They are of this structure at its place, not of a foundation type. The \
     foundation is calculated with the full strength of its ground though it has moved: NOT ON THE \
     SAFE SIDE, a slip may have taken a part of it; the results say so. Creeping ground: only the \
     measured movement is in; it can go on after the survey. Nothing is written before Save.";

/// What the panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Page {
    /// What is picked, Run and its answer.
    #[default]
    Calculation,
    Foundation,
    Ground,
    Feet,
}

/// One of the files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Which {
    Foundation,
    Ground,
    /// The measured movements of the feet, of a structure in no line.
    Feet,
}

impl Which {
    pub const ALL: [Self; 3] = [Self::Foundation, Self::Ground, Self::Feet];

    fn page(self) -> Page {
        match self {
            Self::Foundation => Page::Foundation,
            Self::Ground => Page::Ground,
            Self::Feet => Page::Feet,
        }
    }
}

/// What is done once a question is answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Then {
    Nothing,
    /// Another file picked.
    Pick(Option<PathBuf>),
    /// A new one, by its place in the menu.
    New(usize),
    /// The one of the tool Add a foundation.
    Add,
    /// The one of the tool Start from a copy.
    Copy,
}

/// A question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Left with changes not saved.
    Leave(Which, Then),
    /// Saved into a file other structures were picked for.
    Others(Which, PathBuf, Then),
    /// Its file was written or removed by someone else.
    Changed(Which, Then),
}

/// Changes not saved of a structure not shown now.
pub(crate) struct Aside {
    place: String,
    foundation: Option<Picked<FoundationType>>,
    ground: Option<Picked<GroundProfile>>,
    feet: Option<Picked<FootMovements>>,
}

/// What a page asks for.
enum Wish {
    Save,
    SaveAs,
    Undo,
    Redo,
    TakeDisk,
    KeepMine,
}

/// Why `p` cannot be calculated as it is.
pub(crate) fn not_ready<T: Kept>(p: &Picked<T>) -> Option<String> {
    if !p.editing.unread.is_empty() {
        return Some(format!("A field of the {} does not read", T::WHAT));
    }
    if p.read.is_ok() {
        return None;
    }
    Some(match p.looked.missing.len() {
        0 => "A file picked does not read".into(),
        1 => format!("One value of the {} is still needed", T::WHAT),
        n => format!("{n} values of the {} are still needed", T::WHAT),
    })
}

/// What keeps it from being calculated, in words: what is needed, before the
/// words of the file's reader.
pub(crate) fn unread<T: Kept>(p: &Picked<T>) -> Option<String> {
    if let Some(u) = p.editing.unread.values().next() {
        return Some(format!("\"{}\" does not read: {}", u.text, u.why));
    }
    let e = p.read.as_ref().err()?;
    if !p.looked.missing.is_empty() && p.doc.unread.is_none() {
        return Some(needed(p));
    }
    Some(e.clone())
}

/// The names of what is needed, those of one part together: "Id, Weight,
/// Angle of friction (Fill of the pit)".
fn needed<T: Kept>(p: &Picked<T>) -> String {
    const SOME: usize = 6;
    let all = &p.looked.missing;
    let more = all.len().saturating_sub(SOME);
    let shown = &all[..all.len() - more];
    let of = |k: usize| (shown.get(k)).and_then(|m| forms::part_of(T::FORM, &m.0, p.by_beams));
    let mut names = Vec::new();
    for (k, (way, name)) in shown.iter().enumerate() {
        let mut text = match row_of(way) {
            Some(row) => format!("{name} ({row})"),
            None => name.clone(),
        };
        if let Some(part) = of(k).filter(|part| of(k + 1) != Some(*part)) {
            text = format!("{text} ({part})");
        }
        names.push(text);
    }
    let rest = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!("Still needed: {}{rest}", names.join(", "))
}

/// The row a way leads into, counted from 1.
fn row_of(way: &str) -> Option<usize> {
    way.split('.')
        .find_map(|s| s.parse::<usize>().ok())
        .map(|k| k + 1)
}

/// A file's name with its extension.
fn file_name(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

impl FoundationPanel {
    /// Runs `$do` on the file `$which`, whichever it is.
    fn on<R>(&self, which: Which, f: &dyn Fn(&dyn Anyfile) -> R) -> Option<R> {
        match which {
            Which::Foundation => self.foundation.as_ref().map(|p| f(p)),
            Which::Ground => self.ground.as_ref().map(|p| f(p)),
            Which::Feet => self.feet.as_ref().map(|p| f(p)),
        }
    }

    fn file(&mut self, which: Which) -> Option<&mut dyn Anyfile> {
        match which {
            Which::Foundation => self.foundation.as_mut().map(|p| p as &mut dyn Anyfile),
            Which::Ground => self.ground.as_mut().map(|p| p as &mut dyn Anyfile),
            Which::Feet => self.feet.as_mut().map(|p| p as &mut dyn Anyfile),
        }
    }

    /// The pages.
    pub(crate) fn tabs(&mut self, ui: &mut egui::Ui, host: &Host, asked: &mut Option<Asked>) {
        ui.horizontal(|ui| {
            for (page, name, which) in [
                (Page::Calculation, "Calculation", None),
                (Page::Foundation, "Measures", Some(Which::Foundation)),
                (Page::Ground, "Ground layers", Some(Which::Ground)),
                (Page::Feet, "Moved feet", Some(Which::Feet)),
            ] {
                // (One in a line has them there.)
                if page == Page::Feet && host.in_line() {
                    continue;
                }
                let unsaved = which.and_then(|w| self.on(w, &|f| f.unsaved()));
                let star = if unsaved == Some(true) { "* " } else { "" };
                let r = ui.selectable_label(self.page == page, format!("{star}{name}"));
                if r.clicked() {
                    self.page = page;
                }
            }
            ui.separator();
            if ui
                .button("Section")
                .on_hover_text(
                    "A cut through the foundation with the layers and the water, as a tab of the \
                     3D view",
                )
                .clicked()
            {
                *asked = Some(Asked::Section);
            }
        });
        ui.separator();
    }

    /// Leads to the page of `which`.
    pub(crate) fn edit_button(&mut self, ui: &mut egui::Ui, which: Which) {
        let there = self.on(which, &|_| ()).is_some();
        let tip = match which {
            Which::Foundation => "Its measures and concrete",
            Which::Ground => "Its layers and the water",
            Which::Feet => "How far each foot has moved",
        };
        if ui
            .add_enabled(there, egui::Button::new("Edit"))
            .on_hover_text(tip)
            .on_disabled_hover_text("Pick one first, or New\u{2026}")
            .clicked()
        {
            self.page = which.page();
        }
    }

    /// The page a file is edited on.
    pub(crate) fn file_page(&mut self, ui: &mut egui::Ui, host: &Host, which: Which) {
        let (what, more, guide) = match which {
            Which::Foundation => (FOUNDATION_INTRO, FOUNDATION_MORE, EDIT_GUIDE),
            Which::Ground => (GROUND_INTRO, GROUND_MORE, GROUND_GUIDE),
            Which::Feet => (MEASURED_INTRO, MEASURED_MORE, MEASURED_GUIDE),
        };
        tool_window::intro(ui, what, more, "foundation-file", || (host.guide)(guide));
        let others = &self.others[which as usize];
        let wish = match which {
            Which::Foundation => self.foundation.as_mut().map(|p| page(ui, p, others)),
            Which::Ground => self.ground.as_mut().map(|p| page(ui, p, others)),
            Which::Feet => self.feet.as_mut().map(|p| page(ui, p, others)),
        };
        let Some(wish) = wish else {
            ui.weak("Nothing picked: pick one on Calculation, or New\u{2026} there.");
            return;
        };
        if let Some(why) = self.refusal() {
            let why = why.clone();
            error_label(ui, why);
        }
        if let Some((text, error)) = &self.said {
            if *error {
                error_label(ui, text);
            } else {
                message(ui, egui::RichText::new(text).weak(), None);
            }
        }
        if which == Which::Foundation
            && let Some(f) = &self.found.1
        {
            found::short(f, ui);
        }
        if which == Which::Foundation {
            self.type_row(ui, host);
        }
        if which != Which::Feet {
            self.steps_row(ui, host);
        }
        ui.separator();
        let mut csv = None;
        egui::ScrollArea::both()
            .id_salt(("foundation-page", which as usize))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let changed = match which {
                    Which::Foundation => self.foundation.as_mut().map(|p| form(ui, p)),
                    Which::Ground => self.ground.as_mut().map(|p| form(ui, p)),
                    Which::Feet => self.feet.as_mut().map(|p| form(ui, p)),
                };
                if changed == Some(true) {
                    self.said = None;
                    ui.ctx().request_repaint();
                }
                if which == Which::Foundation
                    && let Some(f) = &self.found.1
                {
                    csv = found::show(f, ui);
                }
            });
        if let Some(csv) = csv {
            self.said = save_as(
                host,
                &csv,
                ["Quantities", "csv", "foundation-quantities.csv"],
            );
        }
        match wish {
            Some(Wish::Save) => self.save_file(which, None, Then::Nothing, Sure::default()),
            Some(Wish::SaveAs) => self.save_as(which, Then::Nothing),
            Some(Wish::Undo) => {
                self.undo();
            }
            Some(Wish::Redo) => {
                self.redo();
            }
            Some(Wish::TakeDisk) => {
                if let Some(f) = self.file(which) {
                    f.take_disk();
                }
            }
            Some(Wish::KeepMine) => {
                if let Some(f) = self.file(which) {
                    f.keep_mine();
                }
            }
            None => {}
        }
    }

    /// Does `then` to `which`, asked first where changes would be lost.
    pub(crate) fn leave(&mut self, which: Which, then: Then) {
        if self.on(which, &|f| f.unsaved()) == Some(true) {
            self.ask = Some(Ask::Leave(which, then));
        } else {
            self.go_on(which, then);
        }
    }

    fn go_on(&mut self, which: Which, then: Then) {
        if then != Then::Nothing && which != Which::Feet {
            self.line.by_hand[which as usize] = true;
        }
        match (which, then) {
            (_, Then::Nothing) => return,
            (Which::Foundation, Then::Pick(f)) => self.pick_foundation(f),
            (Which::Ground, Then::Pick(f)) => self.pick_ground(f),
            (Which::Feet, Then::Pick(f)) => self.pick_feet(f),
            (Which::Feet, Then::New(_)) => {
                self.feet = Some(Picked::new(NEW_MEASURED.to_owned()));
                self.page = Page::Feet;
                self.keep();
            }
            (Which::Foundation, Then::New(k)) => {
                let new = &NEW[k.min(NEW.len() - 1)];
                self.foundation = Some(Picked::new(new_foundation(new.shape, new.more)));
                self.page = Page::Foundation;
                self.keep();
            }
            (Which::Foundation, Then::Add) => {
                if let Some(p) = self.adding.take().and_then(crate::adding::Adding::made) {
                    self.foundation = Some(p);
                    self.page = Page::Foundation;
                    self.keep();
                }
            }
            (Which::Foundation, Then::Copy) => {
                self.take_copy();
                return;
            }
            (_, Then::Add | Then::Copy) => {}
            (Which::Ground, Then::New(_)) => {
                self.ground = Some(Picked::new(NEW_GROUND.to_owned()));
                self.page = Page::Ground;
                self.keep();
            }
        }
        self.said = None;
    }

    /// Asks for a file and saves into it.
    fn save_as(&mut self, which: Which, then: Then) {
        let (what, extension, folder) = match which {
            Which::Foundation => (TITLE, FOUNDATIONS, "Foundations"),
            Which::Ground => ("Ground", GROUNDS, "Grounds"),
            // (Beside its structure.)
            Which::Feet => ("Foot movements", MOVEMENTS, ""),
        };
        let Some((path, name)) = self.on(which, &|f| (f.path().map(Path::to_path_buf), f.title()))
        else {
            return;
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter(what, &[extension])
            .set_file_name(format!("{}.{extension}", tidy(&name)));
        let beside = self.dir.as_ref().map(|d| {
            let own = d.join(folder);
            if own.is_dir() { own } else { d.clone() }
        });
        if let Some(d) = path.as_deref().and_then(Path::parent).or(beside.as_deref()) {
            dialog = dialog.set_directory(d);
        }
        let Some(chosen) = dialog.save_file() else {
            return;
        };
        let to = with_end(&chosen, extension);
        // (The dialog asked about the name it was given, not about this one.)
        if to != chosen && to.exists() {
            let text = format!("Not saved: {} is there already", to.display());
            self.said = Some((text, true));
            return;
        }
        self.save_file(which, Some(to), then, Sure::default());
    }

    /// Saves `which` to its file or `to`, then does `then`: asked first where
    /// others use the file and where someone else wrote it. Without a file: a
    /// dialog.
    pub(crate) fn save_file(&mut self, which: Which, to: Option<PathBuf>, then: Then, sure: Sure) {
        let Some((path, unread)) =
            self.on(which, &|f| (f.path().map(Path::to_path_buf), f.unread()))
        else {
            return;
        };
        if let Some(why) = unread {
            self.said = Some((format!("Not saved: {why}"), true));
            return;
        }
        let Some(path) = to.clone().or(path) else {
            self.save_as(which, then);
            return;
        };
        if !sure.of_others && !self.settings.others(&path, &self.place).is_empty() {
            self.ask = Some(Ask::Others(which, path, then));
            return;
        }
        if let (Which::Foundation, false, Some(p)) = (which, sure.of_entries, &self.foundation)
            && p.doc.path() != Some(&path)
        {
            let after = After::Save(then.clone(), sure);
            self.carry = Carry::of(p, path.clone(), false, after);
            if self.carry.is_some() {
                return;
            }
        }
        let done = self.file(which).map(|f| f.save(Some(&path), sure.over));
        match done {
            Some(Ok(())) => {
                self.keep();
                self.go_on(which, then);
                self.said = Some((format!("Saved: {}", path.display()), false));
            }
            Some(Err(NotSaved::Changed)) => self.ask = Some(Ask::Changed(which, then)),
            Some(Err(NotSaved::Failed(e))) => {
                self.said = Some((format!("Not saved: {e}"), true));
            }
            Some(Err(NotSaved::NoFile)) | None => {}
        }
    }

    /// The question that waits, and its answer.
    pub(crate) fn question(&mut self, ctx: &egui::Context, host: &Host) {
        let Some(ask) = self.ask.clone() else {
            return;
        };
        let (Ask::Leave(which, _) | Ask::Others(which, ..) | Ask::Changed(which, _)) = &ask;
        let which = *which;
        let name = self.on(which, &|f| f.title()).unwrap_or_default();
        let (title, text, action, second) = match &ask {
            Ask::Leave(..) => (
                "Changes not saved",
                format!("{name} has changes that are not saved. Save them first?"),
                "Save",
                "Don't save",
            ),
            Ask::Others(_, path, _) => (
                "Others use this file",
                format!(
                    "On this computer {} is picked for {} too. Saved, it changes for all of them. \
                     Picks made on other computers are not known here.",
                    file_name(path),
                    list(&self.settings.others(path, &self.place)),
                ),
                "Save for all",
                "Save as\u{2026}",
            ),
            Ask::Changed(..) => {
                let gone = self.on(which, &|f| f.gone()) == Some(true);
                (
                    "The file changed",
                    if gone {
                        format!("{name} is not there any more, or cannot be read. Write it anew?")
                    } else {
                        format!(
                            "{name} was written by another program since it was read here. \
                             Overwriting it loses what was written there."
                        )
                    },
                    if gone { "Write it anew" } else { "Overwrite" },
                    "Save as\u{2026}",
                )
            }
        };
        let mut answer = None;
        let mut take = false;
        egui::Window::new(title)
            .id(egui::Id::new("foundation-question"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                tool_window::intro(ui, &text, "", "foundation-question", || {
                    (host.guide)(SAVE_GUIDE)
                });
                let (pressed, other) =
                    tool_window::buttons_with(ui, action, true, None, Keys::Escape, |ui| {
                        if matches!(ask, Ask::Changed(..))
                            && self.on(which, &|f| f.gone()) == Some(false)
                            && ui
                                .button("Take the file's")
                                .on_hover_text(
                                    "What the file says now; Undo brings your changes back",
                                )
                                .clicked()
                        {
                            take = true;
                        }
                        ui.button(second).clicked()
                    });
                answer = match pressed {
                    Some(Pressed::Action) => Some(0),
                    Some(Pressed::Cancel) => Some(2),
                    None if other => Some(1),
                    None => None,
                };
            });
        if take {
            self.ask = None;
            if let Some(f) = self.file(which) {
                f.take_disk();
            }
            return;
        }
        let Some(answer) = answer else {
            return;
        };
        self.ask = None;
        match (ask, answer) {
            (_, 2) => {}
            (Ask::Leave(_, then), 0) => self.save_file(which, None, then, Sure::default()),
            (Ask::Leave(_, then), _) => self.go_on(which, then),
            (Ask::Others(_, path, then), 0) => {
                let sure = Sure {
                    of_others: true,
                    ..Sure::default()
                };
                self.save_file(which, Some(path), then, sure);
            }
            (Ask::Changed(_, then), 0) => {
                let sure = Sure {
                    of_others: true,
                    over: true,
                    ..Sure::default()
                };
                self.save_file(which, None, then, sure);
            }
            (Ask::Others(_, _, then) | Ask::Changed(_, then), _) => self.save_as(which, then),
        }
    }

    /// Whether a question waits for its answer.
    pub fn asking(&self) -> bool {
        self.ask.is_some() || self.take_in.is_some() || self.carry.is_some()
    }

    /// Escape on the question: nothing is done.
    pub fn cancel_question(&mut self) {
        if self.ask.take().is_none() && self.carry.take().is_none() {
            self.take_in = None;
        }
    }

    /// The names of the files with changes not saved, of structures not shown
    /// now too.
    pub fn unsaved(&self) -> Vec<String> {
        let of = |f: Option<&dyn Anyfile>| f.filter(|f| f.unsaved()).map(|f| f.title());
        let mut out: Vec<String> = Which::ALL
            .into_iter()
            .filter_map(|w| self.on(w, &|f| f.unsaved().then(|| f.title())).flatten())
            .collect();
        for a in &self.aside {
            let all = [
                of(a.foundation.as_ref().map(|f| f as &dyn Anyfile)),
                of(a.ground.as_ref().map(|f| f as &dyn Anyfile)),
                of(a.feet.as_ref().map(|f| f as &dyn Anyfile)),
            ];
            out.extend(all.into_iter().flatten());
        }
        out
    }

    /// Drops every change that is not saved, and what is picked with it: for
    /// the structure shown next.
    pub fn drop_changes(&mut self) {
        (self.foundation, self.ground, self.feet, self.ask) = (None, None, None, None);
        self.carry = None;
        self.aside.clear();
    }

    /// Saves all of them: false where one was not, with the question that
    /// waits or why.
    pub fn save_all(&mut self) -> bool {
        for which in Which::ALL {
            if self.on(which, &|f| f.unsaved()) != Some(true) {
                continue;
            }
            self.page = which.page();
            self.save_file(which, None, Then::Nothing, Sure::default());
            if self.on(which, &|f| f.unsaved()) == Some(true) {
                return false;
            }
        }
        for a in &self.aside {
            if a.foundation.as_ref().is_some_and(Picked::unsaved)
                || a.ground.as_ref().is_some_and(Picked::unsaved)
                || a.feet.as_ref().is_some_and(Picked::unsaved)
            {
                let place = a.place.rsplit(['/', '\\']).next().unwrap_or(&a.place);
                self.said = Some((
                    format!("Not saved: changes made at {place}. Go back there to save them"),
                    true,
                ));
                return false;
            }
        }
        true
    }

    /// Changes not saved are kept while another structure is shown.
    pub(crate) fn put_aside(&mut self) {
        let (foundation, ground) = (self.foundation.take(), self.ground.take());
        let feet = self.feet.take();
        if foundation.as_ref().is_some_and(Picked::unsaved)
            || ground.as_ref().is_some_and(Picked::unsaved)
            || feet.as_ref().is_some_and(Picked::unsaved)
        {
            self.aside.push(Aside {
                place: self.place.clone(),
                foundation,
                ground,
                feet,
            });
        }
    }

    /// Those of the structure shown now come back.
    pub(crate) fn take_back(&mut self) {
        if let Some(k) = self.aside.iter().position(|a| a.place == self.place) {
            let a = self.aside.remove(k);
            (self.foundation, self.ground, self.feet) = (a.foundation, a.ground, a.feet);
        }
    }

    /// The file whose page is shown.
    fn edited(&self) -> Option<Which> {
        let which = match self.page {
            Page::Calculation => return None,
            Page::Foundation => Which::Foundation,
            Page::Ground => Which::Ground,
            Page::Feet => Which::Feet,
        };
        self.on(which, &|_| which)
    }

    /// Whether a file's page is shown: the keys for undo, redo and save are
    /// its then.
    pub fn editing(&self) -> bool {
        self.edited().is_some()
    }

    /// What undo would take back on the page shown.
    pub fn undo_name(&self) -> Option<String> {
        self.on(self.edited()?, &|f| f.undo_name())?
    }

    /// What redo would make again.
    pub fn redo_name(&self) -> Option<String> {
        self.on(self.edited()?, &|f| f.redo_name())?
    }

    /// Undo on the page shown: what it was.
    pub fn undo(&mut self) -> Option<String> {
        let which = self.edited()?;
        self.said = None;
        self.file(which)?.undo()
    }

    /// Redo on the page shown: what it was.
    pub fn redo(&mut self) -> Option<String> {
        let which = self.edited()?;
        self.said = None;
        self.file(which)?.redo()
    }

    /// Whether the file on the page shown has changes not saved.
    pub fn page_unsaved(&self) -> bool {
        (self.edited()).is_some_and(|w| self.on(w, &|f| f.unsaved()) == Some(true))
    }

    /// Save on the page shown.
    pub fn save_page(&mut self) {
        if let Some(which) = self.edited() {
            self.save_file(which, None, Then::Nothing, Sure::default());
        }
    }

    /// Save as… on the page shown: a file chosen.
    pub fn save_page_elsewhere(&mut self) {
        if let Some(which) = self.edited() {
            self.save_as(which, Then::Nothing);
        }
    }

    /// The page shown saved into `to`, which is picked from then on: what the
    /// file chosen after Save as… does.
    pub fn save_page_as(&mut self, to: PathBuf) {
        if let Some(which) = self.edited() {
            self.save_file(which, Some(to), Then::Nothing, Sure::default());
        }
    }

    /// What a run now is of that no file says, a line each.
    pub(crate) fn not_saved(&self) -> Vec<String> {
        Which::ALL
            .into_iter()
            .filter_map(|w| {
                self.on(w, &|f| {
                    let what = crate::of_line::word(w);
                    match f.path() {
                        None => Some(format!(
                            "The {what} {} is in no file yet: this is of what stands in the panel",
                            f.title()
                        )),
                        Some(p) if f.unsaved() => Some(format!(
                            "Of changes of the {what} that are not saved: {} says something else",
                            file_name(p)
                        )),
                        Some(_) => None,
                    }
                })
                .flatten()
            })
            .collect()
    }
}

/// What was asked already on the way to a save.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Sure {
    /// Others use the file.
    pub of_others: bool,
    /// Someone else wrote it.
    pub over: bool,
    /// The library there lacks entries it names, or has others.
    pub of_entries: bool,
}

/// Names, the first few.
fn list(names: &[String]) -> String {
    const SOME: usize = 5;
    let shown = names[..names.len().min(SOME)].join(", ");
    match names.len().saturating_sub(SOME) {
        0 => shown,
        n => format!("{shown} and {n} more"),
    }
}

/// `path` with the end `extension`, put behind what stands there (a name can
/// have a point in it: pad-2.8).
fn with_end(path: &Path, extension: &str) -> PathBuf {
    if path.extension().is_some_and(|e| e == extension) {
        return path.to_path_buf();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{extension}"));
    name.into()
}

/// A name that can be a file's.
fn tidy(name: &str) -> String {
    let t: String = (name.chars())
        .map(|c| {
            if c.is_alphanumeric() || "-_. ".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    t.trim().to_owned()
}

/// The head of a file's page: its name, Save, Undo, what is open.
fn page<T: Kept>(ui: &mut egui::Ui, p: &mut Picked<T>, others: &[String]) -> Option<Wish> {
    let mut wish = None;
    let warn = ui.visuals().warn_fg_color;
    ui.horizontal_wrapped(|ui| {
        let name = ui.strong(p.name());
        match p.doc.path() {
            Some(f) => name.on_hover_text(f.display().to_string()),
            None => name.on_hover_text("In no file yet: Save asks for one"),
        };
        if p.doc.path().is_none() {
            ui.colored_label(warn, "* in no file yet");
        } else if p.unsaved() {
            ui.colored_label(warn, "* not saved");
        }
        let mut button = |ui: &mut egui::Ui, text: &str, on: bool, tip: String, w: Wish| {
            if ui
                .add_enabled(on, egui::Button::new(text))
                .on_hover_text(&tip)
                .on_disabled_hover_text(&tip)
                .clicked()
            {
                wish = Some(w);
            }
        };
        let reads = p.editing.unread.is_empty();
        let save = if reads {
            "Writes the changes into the file".to_owned()
        } else {
            "A field does not read".to_owned()
        };
        let there = p.doc.path().is_none() || p.unsaved();
        button(ui, "Save", there && reads, save.clone(), Wish::Save);
        let tip = if reads {
            "Into another file, which is picked from then on".into()
        } else {
            save
        };
        button(ui, "Save as\u{2026}", reads, tip, Wish::SaveAs);
        let (undo, redo) = (Anyfile::undo_name(p), Anyfile::redo_name(p));
        let tip = |what: &str, n: &Option<String>| match n {
            Some(n) => format!("{what}: {n}"),
            None => format!("Nothing to {}", what.to_lowercase()),
        };
        button(ui, "Undo", undo.is_some(), tip("Undo", &undo), Wish::Undo);
        button(ui, "Redo", redo.is_some(), tip("Redo", &redo), Wish::Redo);
    });
    match p.doc.disk {
        Disk::Same => {}
        Disk::Gone => {
            ui.colored_label(warn, "Its file is not there any more, or cannot be read.");
        }
        Disk::Changed(_) => {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(warn, "Its file was written by another program meanwhile.");
                if ui
                    .small_button("Take the file's")
                    .on_hover_text("What the file says now; Undo brings your changes back")
                    .clicked()
                {
                    wish = Some(Wish::TakeDisk);
                }
                if ui
                    .small_button("Keep mine")
                    .on_hover_text("Save then writes over what the file says now")
                    .clicked()
                {
                    wish = Some(Wish::KeepMine);
                }
            });
        }
    }
    if !others.is_empty() {
        let n = others.len();
        let text = if n == 1 {
            "Also picked for another structure".to_owned()
        } else {
            format!("Also picked for {n} other structures")
        };
        ui.colored_label(warn, format!("{text} on this computer: {}", list(others)))
            .on_hover_text("Saved, it changes for them too. Save as\u{2026} makes one of its own");
    }
    if let Some(e) = p.said.take() {
        error_label(ui, e);
    }
    if p.values.is_none() || p.doc.unread.is_some() {
        if let Err(e) = &p.read {
            error_label(ui, e);
        }
        if p.doc.unread.is_some() {
            return wish;
        }
        ui.weak("Its text cannot be edited here: mend it in a text editor; it is read again then.");
        return wish;
    }
    if !p.looked.unknown.is_empty() {
        let keys = p.looked.unknown.join(", ");
        ui.colored_label(
            warn,
            format!(
                "Keys the program does not know: {keys}. They stay in the file; the calculation \
                 does not take a file with them."
            ),
        );
    }
    if !p.looked.missing.is_empty() {
        ui.colored_label(warn, needed(p));
    }
    let wrong = p.looked.problems.len() + p.editing.unread.len();
    if wrong > 0 {
        let first = (p.editing.unread.values().next().map(|u| u.why.clone()))
            .or_else(|| p.looked.problems.first().map(ToString::to_string))
            .unwrap_or_default();
        let more = if wrong > 1 {
            format!(" (and {} more)", wrong - 1)
        } else {
            String::new()
        };
        error_label(ui, format!("Cannot be: {first}{more}"));
    } else if let Err(e) = &p.read
        && p.looked.missing.is_empty()
        && p.looked.unknown.is_empty()
    {
        error_label(ui, e);
    }
    if p.read.is_err() && !p.drawn_early() && p.shown().is_some() {
        ui.weak("The 3D view shows it as it was when it last read.");
    }
    wish
}

/// What was typed and does not read, as a step.
const TYPED: &str = "what was typed";

/// A foundation or a ground, whichever it is.
pub(crate) trait Anyfile {
    fn unsaved(&self) -> bool;
    fn path(&self) -> Option<&Path>;
    /// Its file's name, or its own.
    fn title(&self) -> String;
    /// What was typed and does not read.
    fn unread(&self) -> Option<String>;
    fn gone(&self) -> bool;
    fn save(&mut self, to: Option<&Path>, over: bool) -> Result<(), NotSaved>;
    fn undo_name(&self) -> Option<String>;
    fn redo_name(&self) -> Option<String>;
    fn undo(&mut self) -> Option<String>;
    fn redo(&mut self) -> Option<String>;
    fn take_disk(&mut self);
    fn keep_mine(&mut self);
}

impl<T: Kept> Anyfile for Picked<T> {
    fn unsaved(&self) -> bool {
        Picked::unsaved(self)
    }

    fn path(&self) -> Option<&Path> {
        self.doc.path()
    }

    fn title(&self) -> String {
        self.doc.path().map_or_else(|| self.name(), file_name)
    }

    fn unread(&self) -> Option<String> {
        let u = self.editing.unread.values().next()?;
        Some(format!("\"{}\" does not read: {}", u.text, u.why))
    }

    fn gone(&self) -> bool {
        self.doc.disk == Disk::Gone
    }

    fn save(&mut self, to: Option<&Path>, over: bool) -> Result<(), NotSaved> {
        self.doc.save(to, over)?;
        self.follow();
        Ok(())
    }

    fn undo_name(&self) -> Option<String> {
        if !self.editing.unread.is_empty() {
            return Some(TYPED.to_owned());
        }
        self.doc.undo_name().map(str::to_owned)
    }

    fn redo_name(&self) -> Option<String> {
        self.doc.redo_name().map(str::to_owned)
    }

    fn undo(&mut self) -> Option<String> {
        // (What was typed and never came into the text is no step of it.)
        let only_typed = (self.editing.unread.values()).any(|u| u.base == self.stamp);
        self.editing.forget();
        if only_typed {
            return Some(TYPED.to_owned());
        }
        let what = self.doc.undo();
        self.follow();
        what
    }

    fn redo(&mut self) -> Option<String> {
        self.editing.forget();
        let what = self.doc.redo();
        self.follow();
        what
    }

    fn take_disk(&mut self) {
        self.editing.forget();
        self.doc.take_disk();
        self.follow();
    }

    fn keep_mine(&mut self) {
        self.doc.keep_mine();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_a_point_keeps_it() {
        let end = |p: &str| with_end(Path::new(p), FOUNDATIONS);
        assert_eq!(end("a/pad-2.8"), Path::new("a/pad-2.8.ohlfo"));
        assert_eq!(end("a/pad-2.8.ohlfo"), Path::new("a/pad-2.8.ohlfo"));
        assert_eq!(tidy(" S12/pad: 2.8 "), "S12-pad- 2.8");
    }

    /// What a part of the form lacks is said with the part's title, a layer's
    /// with its number.
    #[test]
    fn what_is_needed_says_where() {
        let says = |t: &str| needed(&Picked::<FoundationType>::new(t.to_owned()));
        let new = new_foundation("footing", &["[footing.fill]"]);
        assert!(says(&new).starts_with("Still needed: Id, Pad along the line, "));
        let sizes = "length = 2\nwidth = 2\npad_height = 0.5\nchimney_width = 0.6\ndepth = 2\n";
        let new = new.replace("[footing]\n", &format!("[footing]\n{sizes}"));
        assert_eq!(
            says(&new),
            "Still needed: Id, Values from, Weight, Angle of friction (Fill of the pit)"
        );
        let g = "id = \"g\"\norigin = \"test\"\n[[layer]]\nname = \"a\"\n[[layer]]\nname = \"b\"\n";
        let g = Picked::<GroundProfile>::new(g.to_owned());
        assert_eq!(needed(&g), "Still needed: Down to (1)");
    }

    #[test]
    fn many_names_are_cut() {
        let names: Vec<String> = (1..8).map(|k| format!("T{k}")).collect();
        assert_eq!(list(&names[..2]), "T1, T2");
        assert_eq!(list(&names), "T1, T2, T3, T4, T5 and 2 more");
    }
}
