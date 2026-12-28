// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The values typed in a foundation made an entry of the library: the entry
//! is written, the foundation names it, and its own values go.

use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_foundation_link::library::folders_from;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::parts::{self, Entry, EntryOrigin, List, PARTS_FOLDER};
use ohl_ui::messages::error_label;
use ohl_ui::tool_window::{self, Keys, Pressed};

use crate::panel::{FoundationPanel, Host};
use crate::parts_page::{PARTS_GUIDE, folder_of, write_entries};
use crate::picked::{Kept, Picked};
use crate::tree;

/// The question what the entry is to be called and where its values are from.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TakeIn {
    /// The way to the table of the foundation.
    pub way: String,
    pub list: Option<List>,
    pub id: String,
    pub name: String,
    pub origin: Option<EntryOrigin>,
    pub source: String,
    error: Option<String>,
}

/// The folder whose library the foundation in `file` names entries of: the one
/// that has a library, else that of the structures beside `Foundations`, else
/// its own; one in no file: `near`, the structure's.
pub(crate) fn library_of(file: Option<&Path>, near: Option<&Path>) -> Option<PathBuf> {
    let Some(own) = file.and_then(Path::parent) else {
        return near.map(Path::to_path_buf);
    };
    let mut found = folders_from(own).into_iter();
    if let Some(f) = found.find(|f| f.join(PARTS_FOLDER).is_dir()) {
        return Some(f);
    }
    let beside = own.file_name().is_some_and(|n| n == "Foundations");
    let up = own.parent().filter(|_| beside);
    Some(up.unwrap_or(own).to_path_buf())
}

impl TakeIn {
    /// The table `way` of a foundation, for an entry of `list`.
    pub fn of(way: String, list: List) -> Self {
        Self {
            way,
            list: Some(list),
            ..Self::default()
        }
    }

    /// The entry it comes to with the values of `p`.
    fn entry(&self, p: &Picked<FoundationType>) -> Option<Entry> {
        let list = self.list?;
        let table = p.value(&self.way)?.as_table()?;
        let mut values = parts::values_for(list, table);
        if matches!(list, List::Reinforcement | List::AnchorBolt) {
            // (Typed for all steel of the foundation: true of this too.)
            for key in ["elasticity", "density"] {
                if let Some(v) = p.value(&format!("steel.{key}")) {
                    values.insert(key.to_owned(), v.clone());
                }
            }
        }
        Some(Entry {
            list,
            id: self.id.trim().to_owned(),
            name: self.name.trim().to_owned(),
            origin: self.origin,
            source: self.source.trim().to_owned(),
            note: String::new(),
            values,
        })
    }

    /// The entry at hand with the same values already.
    fn there(&self, p: &Picked<FoundationType>) -> Option<String> {
        let e = self.entry(p)?;
        // (What it says of all steel is beside the point here.)
        let of = |e: &Entry| {
            let mut v = e.values.clone();
            if e.list != List::Micropile && e.list != List::Concrete {
                v.remove("elasticity");
                v.remove("density");
                v.remove("diameters");
            }
            v
        };
        let mut all = p.parts.all().map(|(_, e)| e);
        (all.find(|o| o.list == e.list && of(o) == of(&e))).map(|o| o.id.clone())
    }

    /// Writes it into the library in `dir` and names it in `p`.
    fn make(&self, p: &mut Picked<FoundationType>, dir: &Path) -> Result<String, String> {
        let e = self.entry(p).ok_or("the values are not there any more")?;
        Entry::read(e.list, &e.table())?;
        // (One in a file looks beside itself, not in the folder above `dir`.)
        let folder = match p.doc.path() {
            Some(_) => dir.join(PARTS_FOLDER),
            None => folder_of(dir),
        };
        let file = write_entries(&folder, std::slice::from_ref(&e))?;
        name(p, &self.way, e.list, &e.id)?;
        Ok(format!("{} is written into {}", e.id, file.display()))
    }
}

/// Names entry `id` at `way`, the values typed there out.
fn name(p: &mut Picked<FoundationType>, way: &str, list: List, id: &str) -> Result<(), String> {
    let (key, _) = parts::name_key(way).ok_or("no entry can be named there")?;
    let done = p
        .doc
        .edit(&format!("{} {id} named", list.words()), None, |d| {
            FoundationType::change(d, |d| {
                for (_, to) in list.gives() {
                    tree::remove(d, &format!("{way}.{to}"));
                }
                if list == List::Micropile {
                    for k in ["diameter", "wall", "yield", "threaded"] {
                        tree::remove(d, &format!("{way}.casing.{k}"));
                    }
                }
                tree::set(d, &format!("{way}.{key}"), id.into())
            })
        });
    p.read_libraries_again();
    p.follow();
    done
}

impl FoundationPanel {
    /// The question, while it waits.
    pub(crate) fn take_in_ui(&mut self, ctx: &egui::Context, host: &Host) {
        let (Some(t), Some(p)) = (&mut self.take_in, &mut self.foundation) else {
            self.take_in = None;
            return;
        };
        let there = t.there(p);
        let dir = library_of(p.doc.path(), host.dir);
        let (mut pressed, mut other) = (None, false);
        egui::Window::new("Make an entry of the library")
            .id(egui::Id::new("foundation-take-in"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                let what = "The values typed here go into the library of foundation parts, and \
                            this foundation names them.";
                let more = "The entry is written at once; the foundation only with its own Save. \
                            Other foundations can name it then, and a change of it changes them \
                            all.";
                tool_window::intro(ui, what, more, "take-in", || (host.guide)(PARTS_GUIDE));
                egui::Grid::new("foundation-take-in")
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| fields(ui, t));
                if let Some(id) = &there {
                    let text = format!("The entry {id} has the same values already.");
                    ui.colored_label(ui.visuals().warn_fg_color, text);
                }
                if let Some(e) = &t.error {
                    error_label(ui, e);
                }
                let missing = [
                    ("an id", t.id.trim().is_empty()),
                    ("where its values are from", t.origin.is_none()),
                    ("the document", t.source.trim().is_empty()),
                ];
                let missing: Vec<&str> = (missing.iter()).filter(|m| m.1).map(|m| m.0).collect();
                let why = format!("Still needed: {}", missing.join(", "));
                (pressed, other) = tool_window::buttons_with(
                    ui,
                    "Make the entry",
                    missing.is_empty() && dir.is_some(),
                    Some(&why),
                    Keys::Escape,
                    |ui| {
                        there.as_ref().is_some_and(|id| {
                            ui.button(format!("Name {id}"))
                                .on_hover_text("No new entry: the foundation names that one")
                                .clicked()
                        })
                    },
                );
            });
        let Some(list) = t.list else { return };
        let done = match (pressed, there.filter(|_| other)) {
            (_, Some(id)) => name(p, &t.way, list, &id).map(|()| format!("{id} is named")),
            (Some(Pressed::Action), None) => match &dir {
                Some(d) => t.make(p, d),
                None => Err("no folder for the library".into()),
            },
            (Some(Pressed::Cancel), None) => {
                self.take_in = None;
                return;
            }
            (None, None) => return,
        };
        match done {
            Ok(said) => {
                self.said = Some((said, false));
                self.take_in = None;
            }
            Err(e) => t.error = Some(e),
        }
    }
}

fn fields(ui: &mut egui::Ui, t: &mut TakeIn) {
    let row = |ui: &mut egui::Ui, name: &str, help: &str, text: &mut String| {
        tool_window::label(ui, name, help);
        ui.add(egui::TextEdit::singleline(text).desired_width(260.0));
        ui.end_row();
    };
    row(
        ui,
        "Id",
        "What foundations name it by: letters, digits, - _ and a point",
        &mut t.id,
    );
    row(ui, "Name", "In words, for the lists", &mut t.name);
    tool_window::label(ui, "Values from", "Where they come from");
    egui::ComboBox::from_id_salt("foundation-take-in-origin")
        .selected_text(t.origin.map_or("needed", EntryOrigin::words))
        .width(260.0)
        .truncate()
        .show_ui(ui, |ui| {
            for (_, o) in EntryOrigin::ALL {
                ui.selectable_value(&mut t.origin, Some(o), o.words());
            }
        });
    ui.end_row();
    row(
        ui,
        "Document",
        "Which data sheet, approval or standard, of which date",
        &mut t.source,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Typed values made an entry and named: the same foundation as before.
    #[test]
    fn typed_values_become_an_entry() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-take-in-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Foundations")).unwrap();
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples/foundations/pad-on-micropiles.ohlfo");
        let file = dir.join("Foundations/pad.ohlfo");
        std::fs::copy(from, &file).unwrap();
        let mut p = Picked::<FoundationType>::open(file.clone());
        let before = p.read.clone().unwrap();
        let to = library_of(Some(&file), None).unwrap();
        assert_eq!(to, dir);
        for (way, list, id) in [
            ("footing.pile.0", List::Micropile, "pile-a"),
            ("concrete", List::Concrete, "concrete-a"),
        ] {
            let mut t = TakeIn::of(way.into(), list);
            assert!(t.make(&mut p, &to).is_err(), "nothing is named yet");
            (t.id, t.source) = (id.into(), "record 7".into());
            t.origin = Some(EntryOrigin::Test);
            t.make(&mut p, &to).unwrap();
            assert_eq!(p.value(&format!("{way}.entry")).unwrap().as_str(), Some(id));
        }
        let after = p.read.clone().unwrap();
        assert_eq!(
            (&after.footing, &after.concrete),
            (&before.footing, &before.concrete)
        );
        assert_eq!(after.taken.len(), 2);
        assert!(
            dir.join("FoundationParts/foundation-parts.ohlfparts")
                .is_file()
        );
        // The same values again: the entry there is offered.
        p.doc.undo();
        p.follow();
        let t = TakeIn::of("concrete".into(), List::Concrete);
        assert_eq!(t.there(&p).as_deref(), Some("concrete-a"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
