// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The files a project keeps for **one structure of the line**: the loads
//! typed for it and the load cases made for it by a design code, library
//! files of kind `loads` named `<type>.<structure>.…`
//! ([`ohl_structures::placed_files`]).
//!
//! They go where their structure goes, in the command that moves it (one
//! entry in the history, one undo):
//!
//! - **renamed**: the files are renamed with it, and say its new name;
//! - **deleted**: they are deleted with it, and the command says so;
//! - **a new one** starts without: what is left under its name from an
//!   earlier structure is not its own, is removed, and the command says so.
//!
//! Whose a file is it says itself. One of before 2026-12-24 may not, and
//! its name may stand for two structures of the line ("T1/2" and "T1.2"):
//! such a file is nobody's. It is set aside under a name of its own as soon
//! as one of the two goes (else the other one would take it unsaid).

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::placed_files as names;

use crate::{Command, Kind, Session, library_entry_of, library_id, library_value};

/// The library kind of these files.
pub(crate) const KIND: &str = "loads";

/// What follows a command's structures.
#[derive(Default)]
pub(crate) struct Following {
    /// The library files changed.
    pub keys: BTreeSet<(Kind, String)>,
    /// What was done, for the history.
    pub notes: Vec<String>,
    /// The part of it the user is told at once: loads no structure has any
    /// more.
    pub not_taken: Vec<String>,
}

/// The structures `command` renames (from, to).
pub(crate) fn structures_renamed(command: &Command, out: &mut Vec<(String, String)>) {
    match command {
        Command::Batch { commands } => {
            for c in commands {
                structures_renamed(c, out);
            }
        }
        Command::Rename {
            kind: Kind::Structure,
            id,
            new_id,
        } => out.push((id.clone(), new_id.trim().to_owned())),
        _ => {}
    }
}

/// Of the puts and deletes `prims` of an undo: the files of kind `loads`
/// that change together with a structure (it brings back what the command
/// undone did, or does it again).
pub(crate) fn files_with_their_structure(prims: &[Command]) -> BTreeSet<(Kind, String)> {
    let key = |c: &Command| match c {
        Command::Put { kind, id, .. } | Command::Delete { kind, id, .. } => {
            Some((*kind, id.clone()))
        }
        _ => None,
    };
    let keys: Vec<(Kind, String)> = prims.iter().filter_map(key).collect();
    let parts: BTreeSet<String> = keys
        .iter()
        .filter(|(k, _)| *k == Kind::Structure)
        .flat_map(|(_, id)| {
            [
                names::file_part(id),
                names::older_file_part(id),
                names::set_aside_part(id),
            ]
        })
        .collect();
    let of_one = |id: &str| {
        let (kind, name) = id.split_once('/')?;
        let (stem, part, _) = names::taken_apart(name)?;
        let aside = stem.rsplit_once('.').map(|(_, p)| format!("{p}.{part}"));
        (kind == KIND && (parts.contains(part) || aside.is_some_and(|a| parts.contains(&a))))
            .then_some(())
    };
    keys.into_iter()
        .filter(|(k, id)| *k == Kind::Library && of_one(id).is_some())
        .collect()
}

/// Whose the file `name` with `text` is, by what it says itself: `None`
/// where it does not say, or cannot be read.
pub fn owner(name: &str, text: &str) -> Option<String> {
    if name.ends_with(names::LOADS_SUFFIX) {
        names::table_of(text).ok()?
    } else {
        #[derive(serde::Deserialize)]
        struct Of {
            structure: Option<String>,
        }
        toml::from_str::<Of>(text).ok()?.structure
    }
}

/// The text of the file `name` for structure `id`; `None`: it cannot be
/// read.
fn given_to(name: &str, text: &str, id: &str) -> Option<String> {
    if name.ends_with(names::LOADS_SUFFIX) {
        names::table_given_to(text, id).ok()
    } else {
        let mut doc: toml_edit::DocumentMut = text.parse().ok()?;
        doc["structure"] = toml_edit::value(id);
        Some(doc.to_string())
    }
}

/// The file `name` with `text` for the structure `new` gives for its own:
/// its name and text; none: of no structure, or of one that keeps its name.
pub(crate) fn given_another(
    name: &str,
    text: &str,
    new: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, String)> {
    let (stem, part, ending) = names::taken_apart(name)?;
    let of = owner(name, text).filter(|of| stands_for(part, of))?;
    let to = new(&of)?;
    let text = given_to(name, text, &to)?;
    Some((format!("{stem}.{}{ending}", names::file_part(&to)), text))
}

/// Whether a file name's part `part` can stand for structure `id`: its own
/// name, or the one of before 2026-12-24.
fn stands_for(part: &str, id: &str) -> bool {
    part == names::file_part(id) || part.eq_ignore_ascii_case(&names::older_file_part(id))
}

/// The file `name` with `text` made to say whose it is, where it does not
/// and can only be of one of the structures `ids`: its name and text now;
/// `None`: left as it is.
pub fn said_whose<'a>(
    name: &str,
    text: &str,
    ids: impl IntoIterator<Item = &'a str>,
) -> Option<(String, String)> {
    let (stem, part, ending) = names::taken_apart(name)?;
    if owner(name, text).is_some() {
        return None;
    }
    let mut could = ids.into_iter().filter(|id| stands_for(part, id));
    let (Some(one), None) = (could.next(), could.next()) else {
        return None;
    };
    let text = given_to(name, text, one)?;
    Some((format!("{stem}.{}{ending}", names::file_part(one)), text))
}

impl Session {
    /// Adds to `prims` (the puts and deletes of a user's command, which
    /// renames the structures `renamed`) those of the files that follow its
    /// structures (see the module). Files the command itself changes are
    /// left to it.
    pub(crate) fn placed_files_follow(
        &self,
        renamed: &[(String, String)],
        prims: &mut Vec<Command>,
    ) -> Following {
        let mut out = Following::default();
        let mut adds: Vec<Command> = Vec::new();
        // The structures there afterwards, of those the command touches.
        let mut after: BTreeMap<&str, bool> = BTreeMap::new();
        let mut given: BTreeSet<&str> = BTreeSet::new();
        for p in prims.iter() {
            match p {
                Command::Put {
                    kind: Kind::Structure,
                    id,
                    ..
                } => _ = after.insert(id, true),
                Command::Delete {
                    kind: Kind::Structure,
                    id,
                    ..
                } => _ = after.insert(id, false),
                Command::Put {
                    kind: Kind::Library,
                    id,
                    ..
                }
                | Command::Delete {
                    kind: Kind::Library,
                    id,
                    ..
                } => _ = given.insert(id),
                _ => {}
            }
        }
        let was = |id: &str| (self.objects).contains_key(&(Kind::Structure, id.to_owned()));
        let gone: BTreeSet<&str> = (after.iter())
            .filter(|(id, there)| !**there && was(id))
            .map(|(id, _)| *id)
            .collect();
        let new: BTreeSet<&str> = (after.iter())
            .filter(|(id, there)| **there && !was(id))
            .map(|(id, _)| *id)
            .collect();
        if gone.is_empty() && new.is_empty() {
            return out;
        }
        let becomes: BTreeMap<&str, &str> = (renamed.iter())
            .filter(|(from, to)| gone.contains(from.as_str()) && new.contains(to.as_str()))
            .map(|(from, to)| (from.as_str(), to.as_str()))
            .collect();
        // The files afterwards, of those that change: by name.
        let mut files: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut moved: BTreeSet<(String, String)> = BTreeSet::new();
        let mut dropped: BTreeSet<String> = BTreeSet::new();
        // Those named as they are now last: where both are there, they
        // count (as for the reader).
        let mut kept: Vec<(bool, String, String)> = (self.objects)
            .range((Kind::Library, format!("{KIND}/"))..)
            .take_while(|((k, id), _)| *k == Kind::Library && id.starts_with(&format!("{KIND}/")))
            .filter(|((_, id), _)| !given.contains(id.as_str()))
            .filter_map(|(_, o)| library_entry_of(&o.value))
            .map(|(_, name, text)| {
                let now = owner(&name, &text)
                    .zip(names::taken_apart(&name))
                    .is_some_and(|(o, (_, part, _))| part == names::file_part(&o));
                (now, name, text)
            })
            .collect();
        kept.sort();
        for (_, name, text) in &kept {
            let Some((stem, part, ending)) = names::taken_apart(name) else {
                continue;
            };
            let touched = |of: &str| gone.contains(of) || new.contains(of);
            let whose = match owner(name, text) {
                Some(of) if touched(&of) && stands_for(part, &of) => of,
                // Of a structure the command leaves alone.
                Some(_) => continue,
                None => {
                    let hit = (gone.iter().chain(&new)).any(|id| stands_for(part, id));
                    if !hit || self.is_a_types_own(stem, part) {
                        continue;
                    }
                    // Of one structure there was, of several, or of none
                    // any more.
                    let mut could = (self.objects)
                        .range((Kind::Structure, String::new())..)
                        .take_while(|((k, _), _)| *k == Kind::Structure)
                        .map(|((_, id), _)| id.as_str())
                        .filter(|id| stands_for(part, id));
                    match (could.next(), could.next()) {
                        (Some(one), None) => one.to_owned(),
                        (None, _) => {
                            files.entry(name.clone()).or_insert(None);
                            dropped.insert(name.clone());
                            continue;
                        }
                        (Some(a), Some(b)) => {
                            let aside = format!("{stem}.{}{ending}", names::set_aside_part(a));
                            out.not_taken.push(format!(
                                "the loads in {name} can be of {a} or of {b} (the file, of \
                                 before 2026-12-24, does not say): taken for neither, kept as \
                                 {aside}"
                            ));
                            files.entry(name.clone()).or_insert(None);
                            files.insert(aside, Some(text.clone()));
                            continue;
                        }
                    }
                }
            };
            let to = match becomes.get(whose.as_str()) {
                Some(to) => *to,
                None if touched(&whose) => {
                    files.entry(name.clone()).or_insert(None);
                    dropped.insert(name.clone());
                    continue;
                }
                // Its own, where a new structure's could have the name.
                None => whose.as_str(),
            };
            let Some(text) = given_to(name, text, to) else {
                if to != whose {
                    out.not_taken.push(format!(
                        "the loads in {name} cannot be read and stay under the name of {whose}: \
                         {to} does not have them"
                    ));
                }
                continue;
            };
            if to != whose {
                moved.insert((whose.clone(), to.to_owned()));
            }
            files.entry(name.clone()).or_insert(None);
            files.insert(
                format!("{stem}.{}{ending}", names::file_part(to)),
                Some(text),
            );
        }
        for (name, text) in files {
            let id = library_id(KIND, &name);
            let key = (Kind::Library, id.clone());
            if given.contains(id.as_str()) {
                continue;
            }
            match text {
                Some(text) => adds.push(Command::Put {
                    kind: Kind::Library,
                    id,
                    value: library_value(KIND, &name, &text),
                    ord: None,
                }),
                None if self.objects.contains_key(&key) => adds.push(Command::Delete {
                    kind: Kind::Library,
                    id,
                    confirm: false,
                }),
                None => continue,
            }
            out.keys.insert(key);
        }
        for (from, to) in moved {
            out.notes.push(format!(
                "with the loads typed or made for {from}, now of {to}"
            ));
        }
        if !dropped.is_empty() {
            let list: Vec<String> = dropped.into_iter().collect();
            out.not_taken.push(format!(
                "deleted, as their structure is no longer there: the loads in {}",
                list.join(", ")
            ));
        }
        out.notes.extend(out.not_taken.iter().cloned());
        prims.append(&mut adds);
        out
    }

    /// Whether `<stem>.<part>` is a structure type of the project: a file of
    /// that name that does not say whose it is holds that type's own loads.
    fn is_a_types_own(&self, stem: &str, part: &str) -> bool {
        let id = library_id(
            "structures",
            &format!(
                "{stem}.{part}.{}",
                ohl_structures::structures::STRUCTURE_FILE_EXTENSION
            ),
        );
        self.objects.contains_key(&(Kind::Library, id))
    }
}

/// In words, the files of the merged state `merged` that are of a structure
/// it does not have, where `working` had not the same: one side renamed or
/// deleted the structure, the other typed loads for it. No structure takes
/// them.
pub(crate) fn without_structure(
    merged: &crate::versions::State,
    working: &crate::versions::State,
) -> Vec<String> {
    let strays = |s: &crate::versions::State| -> BTreeMap<String, String> {
        (s.libraries.iter())
            .filter(|((kind, _), _)| kind == KIND)
            .filter_map(|((_, name), text)| Some((name.clone(), owner(name, text)?)))
            .filter(|(_, of)| !(s.objects).contains_key(&(Kind::Structure, of.clone())))
            .collect()
    };
    let before = strays(working);
    strays(merged)
        .into_iter()
        .filter(|(name, _)| !before.contains_key(name))
        .map(|(name, of)| {
            format!(
                "the loads in {name} are of structure {of}, which one side renamed or deleted: \
                 after the merge no structure has them. Type or make them again where they are \
                 needed"
            )
        })
        .collect()
}
