// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The libraries to start with** (2026-12-25): the shipped files of common
//! profiles, steels and bolts (`libraries/start`), offered by name beside the
//! invented examples (`libraries/sections`, `libraries/bolts`), which say
//! they are invented. Offered in the Libraries panel, in File › Import, in
//! New structure and where a member window has nothing to choose from.
//! Nothing is brought by itself: a file counts once it is in the folder the
//! window reads, so what a structure has to choose from never changes with
//! the program.
//!
//! The profiles name the steels of a file of their own, which comes with
//! them; steels of the same ids there already are kept
//! ([`steels_needed`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_sections::SectionLibrary;
use ohl_ui::name_taken::Outcome;

use crate::app::StructureApp;
use crate::libraries::{Folders, LibKind, Listing, import};

/// The section of the manual on them.
pub const GUIDE: (&str, &str) = ("user-guide/section-library", "the-libraries-to-start-with");

/// What is asked of whoever uses them, wherever they are offered.
pub const COMPARE: &str = "Common sizes from free data, not a maker's table: compare every size \
     and strength you use with your supplier's before a real design";

/// The file of the steels the profiles name.
const STEELS: &str = "european-steels.ohlsec";

/// A shipped library that can be brought beside a structure.
#[derive(Debug, PartialEq, Eq)]
pub struct Starter {
    /// Its kind.
    pub kind: LibKind,
    /// Its file's name.
    pub file: &'static str,
    /// Its name.
    pub title: &'static str,
    /// What is in it.
    pub what: &'static str,
    /// An example: its values are invented.
    pub invented: bool,
}

/// European equal angles.
pub const ANGLES: Starter = Starter {
    kind: LibKind::Sections,
    file: "european-equal-angles.ohlsec",
    title: "European equal angles",
    what: "55 sizes, 20 × 3 to 200 × 26 mm, steel S355",
    invented: false,
};

/// European unequal angles.
pub const UNEQUAL: Starter = Starter {
    kind: LibKind::Sections,
    file: "european-unequal-angles.ohlsec",
    title: "European unequal angles",
    what: "37 sizes, 50 × 30 × 4 to 200 × 100 × 16 mm, steel S355",
    invented: false,
};

/// Metric bolts.
pub const BOLTS: Starter = Starter {
    kind: LibKind::Bolts,
    file: "metric-bolts.ohlb",
    title: "Metric bolts",
    what: "21 bolts, M12 to M30, classes 5.6, 8.8 and 10.9",
    invented: false,
};

/// The invented series of equal angles.
pub const EXAMPLE_ANGLES: Starter = Starter {
    kind: LibKind::Sections,
    file: "example-angles.ohlsec",
    title: "Example angles (invented)",
    what: "15 equal angles of an invented steel: to try with, not to build with",
    invented: true,
};

/// The invented bolts.
pub const EXAMPLE_BOLTS: Starter = Starter {
    kind: LibKind::Bolts,
    file: "example-bolts.ohlb",
    title: "Example bolts (invented)",
    what: "3 bolts of invented sizes and strengths: to try with, not to build with",
    invented: true,
};

/// Every one, in the order offered: those to start with, then the invented.
pub const ALL: [Starter; 9] = [
    Starter {
        kind: LibKind::Sections,
        file: STEELS,
        title: "European steels",
        what: "S235, S275, S355 and S460N, up to 16 and up to 40 mm thick; comes with the profiles",
        invented: false,
    },
    ANGLES,
    UNEQUAL,
    Starter {
        kind: LibKind::Sections,
        file: "european-channels.ohlsec",
        title: "European channels",
        what: "23 sizes, UPE 80 to 400 and UAP 80 to 300, steel S355",
        invented: false,
    },
    Starter {
        kind: LibKind::Sections,
        file: "european-round-tubes.ohlsec",
        title: "European round tubes",
        what: "198 sizes, 60.3 to 1219 mm, for members and poles, steel S355",
        invented: false,
    },
    BOLTS,
    EXAMPLE_ANGLES,
    Starter {
        kind: LibKind::Sections,
        file: "example-sections.ohlsec",
        title: "Example cross-sections (invented)",
        what: "one profile of each shape: to see the format, not to build with",
        invented: true,
    },
    EXAMPLE_BOLTS,
];

/// What a new structure takes with *Copy European angles…*.
const FOR_A_NEW_ONE: [&Starter; 3] = [&ANGLES, &UNEQUAL, &BOLTS];

impl Starter {
    /// The shipped file.
    pub fn path(&self) -> PathBuf {
        let folder = match (self.kind, self.invented) {
            (LibKind::Bolts, false) => "start/bolts",
            (LibKind::Bolts, true) => "bolts",
            (_, false) => "start/sections",
            (_, true) => "sections",
        };
        ohl_core::files::shipped_library(folder).join(self.file)
    }

    /// Whether a file of its name is among those the window reads.
    pub fn is_there(&self, listing: &Listing) -> bool {
        (listing.of(self.kind)).any(|e| e.path.file_name().is_some_and(|n| n == self.file))
    }

    fn tip(&self) -> String {
        if self.invented {
            return format!("{}.", self.what);
        }
        format!("{}. {COMPARE}.", self.what)
    }
}

/// The steels a profile library needs beside it.
#[derive(Debug, PartialEq, Eq)]
pub enum Steels {
    /// None, or those it names are there: in which files.
    There(BTreeSet<String>),
    /// The shipped file is to come too.
    Bring,
}

/// The steels the profile library `text` needs in the cross-section folder
/// `into`. Refused where the shipped steels cannot come because some of
/// their ids are there and one needed is not: two files with one id do not
/// read together.
pub fn steels_needed(text: &str, into: &Path) -> Result<Steels, String> {
    let of = |l: &SectionLibrary| -> BTreeSet<String> {
        l.materials.iter().map(|m| m.id.clone()).collect()
    };
    let lib = SectionLibrary::parse(text).map_err(|e| e.to_string())?;
    let own = of(&lib);
    let needed: BTreeSet<&String> = (lib.sections.iter())
        .filter_map(|s| s.material.as_ref())
        .filter(|m| !own.contains(*m))
        .collect();
    if needed.is_empty() {
        return Ok(Steels::There(BTreeSet::new()));
    }
    let mut there: BTreeMap<String, String> = BTreeMap::new();
    for f in ohl_core::files::files_with_extension(into, LibKind::Sections.extension()) {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        let read = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        // (One that does not read is said in the panel.)
        if let Ok(l) = SectionLibrary::parse(&read) {
            there.extend(of(&l).into_iter().map(|m| (m, name.clone().into_owned())));
        }
    }
    if needed.iter().all(|m| there.contains_key(*m)) {
        let files = needed.iter().map(|m| there[*m].clone()).collect();
        return Ok(Steels::There(files));
    }
    let shipped = ohl_core::files::shipped_library("start/sections").join(STEELS);
    let steels = SectionLibrary::load(&shipped).map_err(|e| e.to_string())?;
    match of(&steels).iter().find_map(|m| there.get_key_value(m)) {
        None => Ok(Steels::Bring),
        Some((m, file)) => Err(format!(
            "its steels ({STEELS}) cannot come beside {file}, which has a steel \"{m}\" too, and \
             lacks others the profiles name: {}. Give the steel in {file} another id, or add \
             those there",
            (needed.iter().filter(|n| !there.contains_key(**n)))
                .map(|n| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Brings `s`, and the steels it needs, into `folders`: what became of its
/// file, and what is to be said of its steels.
pub fn bring(s: &Starter, folders: &Folders) -> Result<(Outcome, Option<String>), String> {
    let from = s.path();
    if s.kind != LibKind::Sections {
        return Ok((import(s.kind, &from, folders)?, None));
    }
    let text = std::fs::read_to_string(&from).map_err(|e| format!("{}: {e}", from.display()))?;
    let into = folders.import_into(s.kind)?;
    let steels = steels_needed(&text, &into)?;
    let outcome = import(s.kind, &from, folders)?;
    let said = match steels {
        Steels::Bring => {
            import(s.kind, &from.with_file_name(STEELS), folders)?;
            Some(format!("with its steels ({STEELS})"))
        }
        Steels::There(files) if files.iter().any(|f| f != STEELS) => Some(format!(
            "its steels are those of {}",
            files.into_iter().collect::<Vec<_>>().join(", ")
        )),
        Steels::There(_) => None,
    };
    Ok((outcome, said))
}

/// The angles, their steels and the metric bolts beside the new structure
/// `file`; a file of the same name there is kept.
pub fn bring_for_a_new_one(file: &Path) -> Result<(), String> {
    let folders = Folders::new(file, None, None);
    for s in FOR_A_NEW_ONE {
        let (outcome, _) = bring(s, &folders).map_err(|e| format!("{}: {e}", s.title))?;
        // (Asked: a file of its name with another content is there.)
        drop(outcome);
    }
    Ok(())
}

/// Those of `kind` as entries of a menu, those there greyed; the one asked
/// for.
fn menu(ui: &mut egui::Ui, kind: LibKind, listing: Option<&Listing>) -> Option<&'static Starter> {
    let mut asked = None;
    for s in ALL.iter().filter(|s| s.kind == kind) {
        let there = listing.is_some_and(|l| s.is_there(l));
        if ui
            .add_enabled(!there, egui::Button::new(s.title))
            .on_hover_text(s.tip())
            .on_disabled_hover_text("There already")
            .clicked()
        {
            asked = Some(s);
        }
    }
    asked
}

/// The list of them, each with its button; the one asked for.
fn list(ui: &mut egui::Ui, listing: &Listing) -> Option<&'static Starter> {
    let mut asked = None;
    for invented in [false, true] {
        ui.add_space(2.0);
        ui.label(if invented {
            "Examples, with invented values:"
        } else {
            "To start with:"
        })
        .on_hover_text(if invented {
            "To try the program with, not to build with"
        } else {
            COMPARE
        });
        for s in ALL.iter().filter(|s| s.invented == invented) {
            ui.horizontal_wrapped(|ui| {
                if s.is_there(listing) {
                    ui.weak("there").on_hover_text(s.file);
                } else if ui
                    .small_button("Bring")
                    .on_hover_text(format!("Copies {} beside the structure", s.file))
                    .clicked()
                {
                    asked = Some(s);
                }
                ui.label(s.title).on_hover_text(s.tip());
                ui.weak(s.what);
            });
        }
    }
    asked
}

impl StructureApp {
    /// Brings the shipped library `s` beside the structure; whether it did
    /// (why not: the message, or a name taken is asked about first).
    pub(crate) fn bring_starter(&mut self, s: &Starter) -> bool {
        let Some(folders) = self.folders() else {
            return false;
        };
        let (outcome, said) = match bring(s, &folders) {
            Ok((o, said)) => (Ok(o), said),
            Err(e) => (Err(e), None),
        };
        let done = self.imported(s.kind, outcome).is_ok_and(|n| n > 0);
        if done && let (Some((text, _)), Some(said)) = (&mut self.message, said) {
            *text = format!("{text}, {said}");
        }
        done
    }

    /// File › Import: those of `kind`.
    pub(crate) fn starters_menu(&mut self, ui: &mut egui::Ui, kind: LibKind) {
        if !ALL.iter().any(|s| s.kind == kind) {
            return;
        }
        ui.weak("Shipped with OpenOHL:");
        let listing = self.listing().cloned();
        if let Some(s) = menu(ui, kind, listing.as_ref()) {
            ui.close();
            self.bring_starter(s);
        }
        ui.separator();
    }

    /// The Libraries panel: all of them.
    pub(crate) fn starters_list(&mut self, ui: &mut egui::Ui, listing: &Listing) {
        let empty = [LibKind::Sections, LibKind::Bolts]
            .iter()
            .any(|k| listing.of(*k).next().is_none());
        let mut asked = None;
        let mut guide = Ok(());
        egui::CollapsingHeader::new("Shipped with OpenOHL")
            .id_salt(("shipped", empty))
            .default_open(empty)
            .show(ui, |ui| {
                asked = list(ui, listing);
                if ui.small_button("User guide").clicked() {
                    guide = crate::help::open_section(GUIDE.0, GUIDE.1);
                }
            });
        if let Err(e) = guide {
            self.message = Some((e, true));
        }
        if let Some(s) = asked {
            self.bring_starter(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> (PathBuf, Folders) {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-starters-{tag}-{}", std::process::id())),
        );
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("Sections")).unwrap();
        let folders = Folders::new(&dir.join("t.ohls"), None, None);
        (dir, folders)
    }

    /// Every shipped file is offered, none that is not, and each says how
    /// many it holds.
    #[test]
    fn every_shipped_library_is_offered() {
        for (kind, folder, invented) in [
            (LibKind::Sections, "start/sections", false),
            (LibKind::Sections, "sections", true),
            (LibKind::Bolts, "start/bolts", false),
            (LibKind::Bolts, "bolts", true),
        ] {
            let at = ohl_core::files::shipped_library(folder);
            let mut shipped = ohl_core::files::files_with_extension(&at, kind.extension());
            let mut offered: Vec<PathBuf> = (ALL.iter())
                .filter(|s| s.kind == kind && s.invented == invented)
                .map(Starter::path)
                .collect();
            shipped.sort();
            offered.sort();
            assert_eq!(shipped, offered, "{folder}");
        }
        for s in &ALL {
            assert_eq!(s.invented, s.title.contains("(invented)"), "{}", s.title);
            let text = std::fs::read_to_string(s.path()).unwrap();
            let ids = crate::libraries::check_file(s.kind, &s.path(), &text, &Default::default());
            let first = s.what.split(' ').next().unwrap();
            if let Ok(n) = first.parse::<usize>() {
                assert_eq!(ids.unwrap().len(), n, "{}", s.title);
            }
        }
    }

    /// All of them beside one structure read together, whatever comes
    /// first, and the steels come once.
    #[test]
    fn all_of_them_read_together() {
        let (dir, folders) = folder("all");
        for s in ALL.iter().rev() {
            bring(s, &folders).unwrap_or_else(|e| panic!("{}: {e}", s.title));
        }
        let lib = SectionLibrary::load(&dir.join("Sections")).unwrap();
        assert!(lib.missing_materials().is_empty());
        assert_eq!(
            lib.materials.iter().filter(|m| m.id == "s355-t16").count(),
            1
        );
        let bolts = ohl_structures::bolts::BoltLibrary::beside(&dir).0;
        assert_eq!(bolts.bolts.len(), 24);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Steels of the same ids there are kept; where they do not do, nothing
    /// is brought.
    #[test]
    fn steels_there_are_kept() {
        let steel = |ids: &[&str]| {
            let one = |i: &&str| format!("[[material]]\nid = \"{i}\"\nelasticity = \"210 GPa\"\n");
            ids.iter().map(one).collect::<String>()
        };
        let (dir, folders) = folder("steels");
        let own = dir.join("Sections/mine.ohlsec");
        std::fs::write(&own, steel(&["s355-t16"])).unwrap();
        let e = bring(&ANGLES, &folders).unwrap_err();
        assert!(e.contains("mine.ohlsec") && e.contains("s355-t40"), "{e}");
        assert_eq!(std::fs::read_dir(dir.join("Sections")).unwrap().count(), 1);
        std::fs::write(&own, steel(&["s355-t16", "s355-t40"])).unwrap();
        let (_, said) = bring(&ANGLES, &folders).unwrap();
        assert!(said.unwrap().contains("those of mine.ohlsec"));
        assert!(!dir.join("Sections").join(STEELS).exists());
        assert!(SectionLibrary::load(&dir.join("Sections")).is_ok());
        std::fs::remove_dir_all(dir).ok();
    }

    /// A family to size members from is one steel's: the invented angles
    /// and the European ones are two, so bringing one leaves the choice in
    /// the other as it was.
    #[test]
    fn the_families_stay_apart() {
        use ohl_structure_link::outline_members::{default_family, families};
        let (dir, folders) = folder("families");
        bring(&EXAMPLE_ANGLES, &folders).unwrap();
        let load = || SectionLibrary::load(&dir.join("Sections")).unwrap();
        let before = families(&load());
        bring(&ANGLES, &folders).unwrap();
        let lib = load();
        let after = families(&lib);
        assert!(before.iter().all(|f| after.contains(f)));
        assert_eq!(after.len(), before.len() + 1);
        let taken = default_family(&lib).unwrap();
        assert_eq!(taken.material.as_deref(), Some("s355"));
        std::fs::remove_dir_all(dir).ok();
    }
}
