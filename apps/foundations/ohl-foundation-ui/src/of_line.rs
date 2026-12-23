// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the line says the structure stands on: its foundation and its ground
//! by the id their files say, found beside the structure and picked. An id
//! that no file or more than one says is said, and nothing is picked for it.
//! What is picked by hand instead stays and is said not to be the line's; it
//! goes into the line only when the user says so ([`crate::choose`]). A
//! structure on its own has the same words from the choice file beside it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui;
use ohl_foundation_model::library::{Named, NotTaken, the_one};

use crate::files::{BESIDE, FOUNDATIONS, GROUNDS, MOVEMENTS, beside, name, written};
use crate::pages::{Then, Which};
use crate::panel::{FoundationPanel, Host, wrapped_row};
use crate::picked::Picked;

/// What the line the structure stands in says of its foundation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OfLine {
    /// The id of the foundation (none: not said).
    pub foundation: Option<String>,
    /// The id of the ground (none: not said).
    pub ground: Option<String>,
    /// The ground was confirmed for this structure where it stands.
    pub confirmed: bool,
    /// Where the structure stands: east, north, height, m.
    pub at: [f64; 3],
    /// The line's coordinate system (none: not said).
    pub crs: Option<String>,
}

/// The line's word on one of the two files.
type Meant = Option<(String, Result<PathBuf, NotTaken>)>;

/// The line's words as last looked at.
#[derive(Default)]
pub(crate) struct Followed {
    /// The foundation's and the ground's.
    meant: [Meant; 2],
    /// Picked by the user since the structure is shown, and not followed
    /// by a pick of the line's.
    pub by_hand: [bool; 2],
    /// What the files looked at say they are, and when each was written.
    named: HashMap<PathBuf, (Option<SystemTime>, Option<Named>)>,
}

impl Followed {
    /// The one file beside the structure that says the id `id`. Its own
    /// folder, `Foundations` or `Grounds`, goes first: the line looks nowhere
    /// else. The other places only where nothing there says it.
    pub fn find(
        &mut self,
        dir: Option<&Path>,
        which: Which,
        id: &str,
    ) -> Result<PathBuf, NotTaken> {
        let files = beside(dir, extension(which));
        for f in &files {
            let at = written(f);
            if self.named.get(f).is_none_or(|(before, _)| *before != at) {
                let says = std::fs::read_to_string(f).ok();
                let says = says.and_then(|text| Named::read(&text));
                self.named.insert(f.clone(), (at, says));
            }
        }
        let home = dir.map(|d| d.join(BESIDE[which as usize]));
        let is_home = |f: &Path| f.parent() == home.as_deref();
        let among = |at_home: bool| {
            let names: Vec<(String, &Path)> = (files.iter())
                .filter(|f| is_home(f) == at_home)
                .map(|f| {
                    let name = f.file_name().unwrap_or_default().to_string_lossy();
                    (name.into_owned(), f.as_path())
                })
                .collect();
            let says = (names.iter())
                .filter_map(|(name, f)| Some((name.as_str(), self.named[*f].1.as_ref()?, *f)));
            the_one(says, id).map(Path::to_path_buf)
        };
        match among(true) {
            Err(NotTaken::Missing) => among(false),
            found => found,
        }
    }
}

fn extension(which: Which) -> &'static str {
    match which {
        Which::Foundation => FOUNDATIONS,
        Which::Ground => GROUNDS,
        Which::Feet => MOVEMENTS,
    }
}

/// `which` in the words of the panel.
pub(crate) fn word(which: Which) -> &'static str {
    match which {
        Which::Foundation => "foundation",
        Which::Ground => "ground",
        Which::Feet => "measured movements",
    }
}

/// The two a line says something of.
const BOTH: [Which; 2] = [Which::Foundation, Which::Ground];

impl FoundationPanel {
    pub(crate) fn picked_path(&self, which: Which) -> Option<&Path> {
        match which {
            Which::Foundation => self.foundation.as_ref().and_then(|p| p.doc.path()),
            Which::Ground => self.ground.as_ref().and_then(|p| p.doc.path()),
            Which::Feet => self.feet.as_ref().and_then(|p| p.doc.path()),
        }
    }

    /// Whether the line may pick `which`: no change of the user's is lost,
    /// and the user picked nothing but the line's own file, `before`.
    fn is_free(&self, which: Which, before: Option<&Path>) -> bool {
        let unsaved = match which {
            Which::Foundation => self.foundation.as_ref().is_some_and(Picked::unsaved),
            Which::Ground => self.ground.as_ref().is_some_and(Picked::unsaved),
            Which::Feet => self.feet.as_ref().is_some_and(Picked::unsaved),
        };
        let picked = self.picked_path(which);
        !unsaved && (!self.line.by_hand[which as usize] || (picked.is_some() && picked == before))
    }

    pub(crate) fn put(&mut self, which: Which, file: Option<PathBuf>) {
        match which {
            Which::Foundation => self.foundation = file.map(Picked::open),
            Which::Ground => self.ground = file.map(Picked::open),
            Which::Feet => self.feet = file.map(Picked::open),
        }
    }

    /// Takes what the line says, whenever that changed. It goes before what
    /// was picked for the structure on this computer another day (`opened`:
    /// the structure is shown only now); a pick the user makes now stays.
    pub(crate) fn follow_line(&mut self, host: &Host, opened: bool) {
        if opened {
            self.line.by_hand = [false; 2];
            self.line.meant = [None, None];
        }
        self.chosen.look(host.choice.as_ref());
        let says = self.stands_on(host);
        self.chosen.follow(&says);
        for (which, id) in BOTH.into_iter().zip([says.foundation, says.ground]) {
            let k = which as usize;
            let now: Meant = id.map(|id| {
                let file = self.line.find(host.dir, which, &id);
                (id, file)
            });
            let before = std::mem::replace(&mut self.line.meant[k], now.clone());
            let Some((_, file)) = now.filter(|now| before.as_ref() != Some(now)) else {
                continue;
            };
            let was = before.and_then(|(_, f)| f.ok());
            if self.is_free(which, was.as_deref()) {
                self.put(which, file.ok());
                self.line.by_hand[k] = false;
            }
        }
    }

    /// Said under the box of `which`: what the line says of it.
    pub(crate) fn line_row(&mut self, ui: &mut egui::Ui, host: &Host, which: Which) {
        let Some((id, meant)) = self.line.meant[which as usize].clone() else {
            return;
        };
        let warn = ui.visuals().warn_fg_color;
        let what = word(which);
        let [whose, not_it, take_it, as_said] = match host.in_line() {
            true => [
                "The line",
                "Not the line's: there it is",
                "Take the line's",
                "As the line says",
            ],
            false => [
                "Chosen for this structure",
                "Not what was chosen for this structure:",
                "Take that",
                "As chosen for this structure",
            ],
        };
        let file = match meant {
            Err(e) => {
                wrapped_row(ui, |ui| {
                    ui.colored_label(warn, format!("{whose}: {}", e.words(what, &id)));
                });
                return;
            }
            Ok(file) => file,
        };
        if self.picked_path(which) != Some(&file) {
            let mut take = false;
            wrapped_row(ui, |ui| {
                ui.colored_label(warn, format!("{not_it} {what} {id}"));
                take = ui
                    .small_button(take_it)
                    .on_hover_text(format!("Picks {} instead", name(&file)))
                    .clicked();
            });
            if take {
                self.leave(which, Then::Pick(Some(file)));
            }
            return;
        }
        let Some(line) = host.of_line.as_ref().filter(|_| which == Which::Ground) else {
            wrapped_row(ui, |ui| {
                ui.weak(as_said);
            });
            return;
        };
        let ground = self.ground.as_ref().and_then(|g| g.read.as_ref().ok());
        let away = ground.map(|g| match g.distance_to(line.at, line.crs.as_deref()) {
            Ok(d) => format!(", taken {d:.1} m from the structure"),
            Err(e) => format!(", its distance {e}"),
        });
        wrapped_row(ui, |ui| {
            ui.weak(format!("{as_said}{}", away.unwrap_or_default()));
            // (Else a tick says it, and changes it.)
            if host.choice.is_some() {
                return;
            }
            if line.confirmed {
                ui.weak("Confirmed for this structure");
            } else {
                ui.colored_label(warn, "Not confirmed for this structure")
                    .on_hover_text(
                        "Nobody said yet that this ground is the one under this structure: \
                         confirm it in OHL-Design, in the structure's window",
                    );
            }
        });
    }
}
