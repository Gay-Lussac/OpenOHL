// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is picked **used for the structure**: written to the choice file
//! beside it ([`ohl_foundation_model::choice`]), and only when the user says
//! so. A structure of a line has it from there once OHL-Design has taken it;
//! until then, and where the line says something else, that is said. For a
//! structure on its own the file is where the choice is kept.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_foundation_model::choice::{Choice, StandsOn};
use ohl_foundation_model::library::{Named, NotTaken};
use ohl_structure_edit::write_whole;

use crate::carry::{After, Carry, change};
use crate::doc::Doc;
use crate::edit::Does;
use crate::files::{BESIDE, name, written};
use crate::of_line::word;
use crate::pages::Which;
use crate::panel::{FoundationPanel, Host, wrapped_row};
use crate::picked::Picked;

/// How long OHL-Design may take before it is said that it has not taken what
/// was handed over.
const TAKES: Duration = Duration::from_secs(8);

/// Where what is chosen for the structure goes.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceAt {
    /// The file.
    pub file: PathBuf,
    /// The placed structure (none: the structure on its own).
    pub placed: Option<String>,
    /// Why nothing can be chosen now (none: it can).
    pub why_not: Option<String>,
}

/// The choice file as last read, and what is about to go into it.
#[derive(Default)]
pub(crate) struct Chosen {
    seen: Option<(PathBuf, Option<SystemTime>)>,
    read: Option<Choice>,
    /// Why it does not read, or was not written.
    error: Option<String>,
    /// Said of the last one written.
    said: Option<String>,
    /// What the structure stands on by the line or the file, as last seen.
    says: StandsOn,
    /// The ground confirmed, or not, and not used yet.
    confirm: Option<(String, bool)>,
    /// When the last one was written here.
    given: Option<Instant>,
}

/// Where a file picked stands for the line.
enum Beside {
    /// Where it is, or in no file.
    Stays,
    /// The same text stands there already.
    Same(PathBuf),
    /// Copied to there.
    Copy(PathBuf),
}

impl Chosen {
    /// The file read again when it was written since.
    pub fn look(&mut self, at: Option<&ChoiceAt>) {
        let now = at.map(|c| (c.file.clone(), written(&c.file)));
        if self.seen == now {
            return;
        }
        let read = at.map_or(Ok(None), |c| Choice::load(&c.file));
        self.error = read.as_ref().err().cloned();
        self.read = read.ok().flatten();
        self.seen = now;
    }

    /// Whether `says` is what was followed last.
    pub fn is_followed(&self, says: &StandsOn) -> bool {
        self.says == *says
    }

    /// Follows what the structure stands on: another word of the line's goes
    /// before a tick that was not used.
    pub fn follow(&mut self, says: &StandsOn) {
        if self.says != *says {
            self.says.clone_from(says);
            (self.confirm, self.said) = (None, None);
        }
    }
}

impl Host<'_> {
    /// Whether the line's word counts (else the choice file's).
    pub(crate) fn in_line(&self) -> bool {
        self.of_line.is_some() || self.choice.as_ref().is_some_and(|c| c.placed.is_some())
    }
}

impl FoundationPanel {
    /// What the structure stands on: as the line says, for a structure on its
    /// own as the file beside it does.
    pub(crate) fn stands_on(&self, host: &Host) -> StandsOn {
        if let Some(l) = &host.of_line {
            return StandsOn {
                foundation: l.foundation.clone(),
                ground: l.ground.clone(),
                confirmed: l.confirmed,
            };
        }
        (self.chosen.read.as_ref())
            .filter(|_| !host.in_line())
            .map(|c| c.stands_on.clone())
            .unwrap_or_default()
    }

    /// The id the file picked says.
    fn id(&self, which: Which) -> Option<String> {
        let values = match which {
            Which::Foundation => self.foundation.as_ref()?.values.as_ref()?,
            Which::Ground => self.ground.as_ref()?.values.as_ref()?,
            Which::Feet => return None,
        };
        let id = values.get("id")?.as_str()?.trim();
        (!id.is_empty()).then(|| id.to_owned())
    }

    /// Whether the ground picked is confirmed: as ticked here, else as said.
    fn is_confirmed(&self, says: &StandsOn, ground: Option<&String>) -> bool {
        match (&self.chosen.confirm, ground) {
            (_, None) => false,
            (Some((of, on)), Some(g)) if of == g => *on,
            (_, Some(g)) => says.confirmed && says.ground.as_ref() == Some(g),
        }
    }

    /// The ground picked, where it is not confirmed for a structure for
    /// which it can be.
    pub(crate) fn not_confirmed_ground(&self, host: &Host) -> Option<String> {
        if host.choice.is_none() && host.of_line.is_none() {
            return None;
        }
        let g = self.id(Which::Ground)?;
        (!self.is_confirmed(&self.stands_on(host), Some(&g))).then_some(g)
    }

    /// Why what is picked cannot be used as it is now.
    fn why_not_used(&self, at: &ChoiceAt) -> Option<String> {
        if let Some(why) = &at.why_not {
            return Some(why.clone());
        }
        fn one<T: crate::picked::Kept>(
            p: Option<&Picked<T>>,
            id: Option<String>,
        ) -> Option<String> {
            let p = p?;
            if p.unsaved() || p.doc.path().is_none() {
                return Some(format!("Save the {} first", T::WHAT));
            }
            (id.is_none()).then(|| format!("The {} has no id: give it one", T::WHAT))
        }
        one(self.foundation.as_ref(), self.id(Which::Foundation))
            .or_else(|| one(self.ground.as_ref(), self.id(Which::Ground)))
    }

    /// The rows under the ground: confirmed or not, and what is picked used
    /// for the structure.
    pub(crate) fn choice_rows(&mut self, ui: &mut egui::Ui, host: &Host) {
        let Some(at) = &host.choice else {
            return;
        };
        let says = self.stands_on(host);
        let ground = self.id(Which::Ground);
        let mut confirmed = self.is_confirmed(&says, ground.as_ref());
        if let Some(g) = &ground {
            wrapped_row(ui, |ui| {
                let tick = ui
                    .add_enabled(
                        at.why_not.is_none(),
                        egui::Checkbox::new(&mut confirmed, "Confirmed for this structure"),
                    )
                    .on_hover_text(
                        "You looked at it: this ground is the one under this structure, where it \
                         stands now",
                    );
                if tick.changed() {
                    self.chosen.confirm = Some((g.clone(), confirmed));
                }
                if let Some(d) = self.away(host).filter(|_| says.ground != ground) {
                    ui.weak(d);
                }
            });
        }
        let want = StandsOn {
            foundation: self.id(Which::Foundation),
            ground,
            confirmed,
        };
        let warn = ui.visuals().warn_fg_color;
        let picked = self.foundation.is_some() || self.ground.is_some();
        let differs = want != says;
        if differs && (picked || says != StandsOn::default()) {
            let why = self.why_not_used(at);
            let (text, tip) = match &at.placed {
                Some(p) => (
                    format!("Use for {p}"),
                    format!(
                        "The line takes the foundation and the ground picked, and whether the \
                         ground is confirmed, for {p}: one edit in OHL-Design, to be undone there"
                    ),
                ),
                None => (
                    "Use for this structure".to_owned(),
                    "Kept in a file beside the structure: it stands on them wherever it is opened"
                        .to_owned(),
                ),
            };
            let mut used = false;
            wrapped_row(ui, |ui| {
                used = ui
                    .add_enabled(why.is_none(), egui::Button::new(text))
                    .on_hover_text(tip)
                    .on_disabled_hover_text(why.as_deref().unwrap_or_default())
                    .clicked();
                if let Some(w) = &why {
                    ui.weak(w);
                }
            });
            if used {
                self.use_them(host, at, want.clone(), says.clone(), None);
            }
        }
        if let Some(s) = self.chosen.said.clone() {
            wrapped_row(ui, |ui| {
                ui.weak(s);
            });
        }
        if let Some(e) = self.chosen.error.clone() {
            wrapped_row(ui, |ui| {
                ui.colored_label(ui.visuals().error_fg_color, e);
            });
        }
        // What was chosen and the line does not say: said, whoever is right.
        let Some(c) = self.chosen.read.clone().filter(|_| at.placed.is_some()) else {
            return;
        };
        if c.stands_on == says {
            self.chosen.given = None;
            return;
        }
        let mut forget = false;
        wrapped_row(ui, |ui| match self.chosen.given {
            Some(t) if t.elapsed() < TAKES => {
                ui.weak("Handed to the line\u{2026}");
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
            Some(_) => {
                ui.colored_label(
                    warn,
                    "The line has not taken it: look what OHL-Design says, or open the structure \
                     from there (Open in OHL-Foundations\u{2026}) and use it again",
                );
            }
            None => {
                let text = format!(
                    "Chosen here before, and not what the line says: {}",
                    c.stands_on.words()
                );
                ui.colored_label(warn, text);
                forget = ui
                    .small_button("Forget it")
                    .on_hover_text("The line's stays. The file with that choice is deleted")
                    .clicked();
            }
        });
        if forget {
            self.chosen.error = std::fs::remove_file(&at.file).err().map(|e| e.to_string());
            self.chosen.seen = None;
            self.look_again();
        }
    }

    /// How far from the structure the ground picked was taken, in words.
    fn away(&self, host: &Host) -> Option<String> {
        let line = host.of_line.as_ref()?;
        let g = self.ground.as_ref()?.read.as_ref().ok()?;
        Some(match g.distance_to(line.at, line.crs.as_deref()) {
            Ok(d) => format!("Taken {d:.1} m from the structure"),
            Err(e) => format!("Its distance {e}"),
        })
    }

    /// What is picked used for the structure. Asked first where the library
    /// there lacks entries the foundation names or has others (`carried`: that
    /// is answered; the entries written there, and what changes in the
    /// foundation's copy).
    pub(crate) fn use_them(
        &mut self,
        host: &Host,
        at: &ChoiceAt,
        want: StandsOn,
        says: StandsOn,
        carried: Option<(Vec<String>, Vec<Does>)>,
    ) {
        self.chosen.said = None;
        let there = [Which::Foundation, Which::Ground].map(|w| self.beside(host, w));
        let [Ok(foundation), Ok(ground)] = there else {
            self.chosen.error = there.into_iter().find_map(Result::err);
            return;
        };
        let to = match &foundation {
            Beside::Stays => None,
            Beside::Copy(f) => Some((f, false)),
            Beside::Same(f) => Some((f, true)),
        };
        if let (None, Some((f, stays)), Some(p)) = (&carried, to, &self.foundation) {
            let after = After::Use(want.clone(), says.clone());
            self.carry = Carry::of(p, f.clone(), stays, after);
            if self.carry.is_some() {
                self.chosen.error = None;
                return;
            }
        }
        let (entries, changes) = carried.unwrap_or_default();
        let mut copied = Vec::new();
        let both = [
            (Which::Foundation, foundation, &changes[..]),
            (Which::Ground, ground, &[]),
        ];
        for (which, there, changes) in both {
            match self.bring_beside(which, there, changes) {
                Ok(c) => copied.extend(c),
                Err(e) => {
                    self.chosen.error = Some(e);
                    return;
                }
            }
        }
        let mut c = Choice::new(at.placed.as_deref().unwrap_or_default(), want, says);
        if c.stands_on.confirmed {
            c.at = host.of_line.as_ref().map(|l| l.at);
        }
        let done = c.to_toml().and_then(|text| {
            write_whole(&at.file, text.as_bytes())
                .map_err(|e| format!("{}: {e}", at.file.display()))
        });
        self.chosen.error = done.err();
        if self.chosen.error.is_none() {
            let said = [
                ("Copied beside the structure", copied),
                ("Into the library there", entries),
            ];
            let said: Vec<String> = (said.into_iter())
                .filter(|(_, names)| !names.is_empty())
                .map(|(what, names)| format!("{what}: {}", names.join(", ")))
                .collect();
            self.chosen.said = (!said.is_empty()).then(|| said.join(". "));
            self.chosen.given = Some(Instant::now());
        }
        self.look_again();
    }

    /// Where the file picked is to stand for the line and OHL-Structure to find
    /// it by its id: in `Foundations` or `Grounds` beside the structure. One
    /// from elsewhere is copied there (its name), never over another one.
    fn beside(&mut self, host: &Host, which: Which) -> Result<Beside, String> {
        let Some((path, id)) = (self.picked_path(which).map(Path::to_path_buf)).zip(self.id(which))
        else {
            return Ok(Beside::Stays);
        };
        let dir = host.dir.ok_or("The structure is in no folder")?;
        let folder = BESIDE[which as usize];
        let home = dir.join(folder);
        let same = |a: &Path, b: &Path| {
            a == b
                || a.canonicalize()
                    .is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
        };
        let found = self.line.find(host.dir, which, &id);
        let is_there = |f: &Path| f.parent().is_some_and(|p| same(p, &home));
        match found {
            // (A structure on its own finds them one folder up, too.)
            Ok(f) if same(&f, &path) && (is_there(&f) || !host.in_line()) => {
                return Ok(Beside::Stays);
            }
            Ok(f) if same(&f, &path) => {}
            Ok(f) => {
                let text = |p: &Path| std::fs::read(p).ok();
                if is_there(&f) && text(&f).is_some() && text(&f) == text(&path) {
                    return Ok(Beside::Same(f));
                }
                return Err(format!(
                    "{} beside the structure says it is {} {id} too: give one of them another id",
                    name(&f),
                    word(which)
                ));
            }
            Err(NotTaken::Missing) => {}
            Err(e) => return Err(e.words(word(which), &id)),
        }
        let to = home.join(path.file_name().unwrap_or_default());
        if to.exists() {
            return Err(format!(
                "{folder} beside the structure has another file {}: save this one there under \
                 another name first",
                name(&to)
            ));
        }
        Ok(Beside::Copy(to))
    }

    /// Does what [`Self::beside`] says, the copy with `changes`: its name.
    fn bring_beside(
        &mut self,
        which: Which,
        there: Beside,
        changes: &[Does],
    ) -> Result<Option<String>, String> {
        let to = match there {
            Beside::Stays => return Ok(None),
            Beside::Same(f) => {
                self.put(which, Some(f));
                self.keep();
                return Ok(None);
            }
            Beside::Copy(to) => to,
        };
        let Some((path, id)) = (self.picked_path(which).map(Path::to_path_buf)).zip(self.id(which))
        else {
            return Ok(None);
        };
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if Named::read(&text).is_none_or(|n| n.id != id) {
            return Err(format!("{} was changed meanwhile: look again", name(&path)));
        }
        let mut doc = Doc::new(text);
        change(&mut doc, changes)?;
        if let Some(home) = to.parent() {
            std::fs::create_dir_all(home).map_err(|e| format!("{}: {e}", home.display()))?;
        }
        write_whole(&to, doc.text().as_bytes()).map_err(|e| format!("{}: {e}", to.display()))?;
        self.put(which, Some(to.clone()));
        self.keep();
        Ok(Some(name(&to)))
    }
}
