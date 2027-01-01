// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A session over a part of a line (country server, phase 3): the seed of
//! the desktop's partial replica (plan §5.3). The server and the
//! single-file desktop keep loading everything; this is the other way.
//!
//! [`Session::write_part`] writes a **working set** of a line — the objects
//! asked for, and what they refer to (their structures, sections, jumpers
//! tapped, alignment points, routes: the **context**) — with the line's
//! settings and library files into a project file of its own; the part
//! is noted in it (`ols_meta` key `part`, the objects of the working set).
//! A session opened on that file is a session like any other, over fewer
//! objects: its commands are applied in place and validated locally on
//! what it holds. What it cannot see is kept from it:
//!
//! - objects of the context are not changed (they belong to work outside
//!   the working set);
//! - deletions and renames (and the commands made of them: replacing a
//!   structure or the line, renumbering a wire point, relabelling a
//!   point, renaming a system) are refused: what they take with them or
//!   must follow may be outside the part. An offline working set
//!   ([`crate::offline`]) deletes what it holds whole, and what was made in
//!   its file is changed, renamed and deleted there as anywhere;
//! - an object of the working set may be referred to by objects outside
//!   it (another route's section through a tower of the working set):
//!   the part's validation cannot see them. They are recorded in the
//!   part (`ols_meta` key `part_users`: by structure, each object's kind,
//!   id, routes, the sets it uses and the clamps it hangs on; phase 8)
//!   and the rules of shared towers ([`crate::shared`], rules 1–7) are
//!   checked against them; their own validation (rule 8) is not. A
//!   change made in a part counts once the session holding the whole
//!   line has applied and validated it (the server, phase 5) — the
//!   part's own check is a preview, said so where it is shown.

use std::collections::BTreeSet;
use std::path::Path;

use ohl_line::Line;
use ohl_line::index::{Item, LineIndex, Of, Target};

use crate::in_place::{kind_of, of_kind};
use crate::{Command, Kind, Session, SessionError, refused};

/// The `ols_meta` key holding a part's working set.
pub const PART_KEY: &str = "part";

/// The working set of a part: the objects it was taken with and, in an
/// offline working set, those made in its file since. The network knows none
/// of these, so nothing outside the file can use them.
#[derive(Clone, Copy)]
pub(crate) struct Held<'a> {
    wanted: &'a BTreeSet<(Kind, String)>,
    exported: Option<&'a BTreeSet<(Kind, String)>>,
}

impl Held<'_> {
    /// Whether object `key` (on the line) is in the working set.
    pub(crate) fn contains(&self, key: &(Kind, String)) -> bool {
        self.wanted.contains(key) || self.made(key)
    }

    /// Whether `key` was not in the export: made in the file.
    fn made(&self, key: &(Kind, String)) -> bool {
        (of_kind(key.0).is_some() || key.0 == Kind::Annotation)
            && self.exported.is_some_and(|e| !e.contains(key))
    }
}

/// What a part written holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartSummary {
    /// Objects of the working set.
    pub wanted: usize,
    /// Objects of the context (referred to, not to be changed there).
    pub context: usize,
}

impl Session {
    /// Writes the working set `wanted` (objects of the line worked on) and
    /// what it refers to into a new project file at `path` (refused when it
    /// exists), with the line's settings and library files, as one import
    /// by `user` (its admin). Refused: an object not in the line, a part
    /// that is not a valid line by itself.
    pub fn write_part(
        &self,
        wanted: &BTreeSet<(Kind, String)>,
        path: &Path,
        user: &str,
    ) -> Result<PartSummary, SessionError> {
        if path.exists() {
            return Err(refused(format!("{}: exists already", path.display())));
        }
        let index = match &self.index {
            Some(index) => std::borrow::Cow::Borrowed(&**index),
            None => std::borrow::Cow::Owned(LineIndex::of(&self.line)),
        };
        let mut keep: BTreeSet<(Of, String)> = BTreeSet::new();
        let mut queue: Vec<(Of, String)> = Vec::new();
        for (kind, id) in wanted {
            let of = of_kind(*kind)
                .ok_or_else(|| refused(format!("a {} is not part of a line", kind.as_str())))?;
            if index.position(of, id).is_none() {
                return Err(refused(format!("no {} {id}", kind.as_str())));
            }
            queue.push((of, id.clone()));
        }
        // What they refer to, all the way.
        while let Some((of, id)) = queue.pop() {
            if !keep.insert((of, id.clone())) {
                continue;
            }
            let Some(item) = index.get(&self.line, of, &id) else {
                continue;
            };
            for t in item.targets() {
                let (of, id) = match t {
                    Target::Object(of, id) => (of, id),
                    Target::Point(structure, _) => (Of::Structure, structure),
                };
                if index.position(of, &id).is_some() && !keep.contains(&(of, id.clone())) {
                    queue.push((of, id));
                }
            }
        }
        let line = part_of(&self.line, &index, &keep);
        let mut part = Session::open(path)?;
        part.import(&line, user)?;
        // The library files, as one command.
        let libraries: Vec<Command> = self
            .objects
            .iter()
            .filter(|((k, _), _)| *k == Kind::Library)
            .map(|((_, id), o)| Command::Put {
                kind: Kind::Library,
                id: id.clone(),
                value: o.value.value(),
                ord: Some(o.ord),
            })
            .collect();
        if !libraries.is_empty() {
            part.apply_as(
                user,
                Command::Batch {
                    commands: libraries,
                },
                "import",
                None,
                false,
                false,
            )?;
        }
        let listed: Vec<(Kind, String)> = wanted.iter().cloned().collect();
        part.conn.set_meta(
            PART_KEY,
            &serde_json::to_string(&listed).expect("serialises"),
        )?;
        part.part = Some(wanted.clone());
        // The objects of the line using its structures that it does not
        // hold (phase 8, [`crate::shared`]): the rules of shared towers
        // are checked against them in the part.
        let users: std::collections::BTreeMap<String, Vec<crate::shared::User>> = wanted
            .iter()
            .filter(|(k, _)| *k == Kind::Structure)
            .map(|(_, id)| (id.clone(), self.users_outside(&index, id, &keep)))
            .filter(|(_, u)| !u.is_empty())
            .collect();
        if !users.is_empty() {
            part.conn.set_meta(
                crate::shared::PART_USERS_KEY,
                &serde_json::to_string(&users).expect("serialises"),
            )?;
            part.part_users = users;
        }
        part.checkpoint()?;
        Ok(PartSummary {
            wanted: wanted.len(),
            context: keep.len() - wanted.len(),
        })
    }

    /// The working set when the session is over a part ([`mod@crate::part`]).
    pub fn part(&self) -> Option<&BTreeSet<(Kind, String)>> {
        self.part.as_ref()
    }

    /// The working set as the commands ask for it (none: not a part).
    pub(crate) fn part_held(&self) -> Option<Held<'_>> {
        let wanted = self.part.as_ref()?;
        let exported = self.exported.get_or_init(|| {
            let meta = self.offline_meta().ok()??;
            let tree = self.read_blob(&self.revision(&meta.export).ok()?.tree);
            let objects = crate::offline::tree_object_hashes(&tree.ok()?).ok()?;
            Some(objects.into_keys().collect())
        });
        Some(Held {
            wanted,
            exported: exported.as_ref(),
        })
    }

    /// The objects of the working set that are on the line worked on: those
    /// it was taken with that are still there, and in an offline working set
    /// those made in its file. `None`: not a part.
    ///
    /// Expected cost: a pass over the objects.
    pub fn part_now(&self) -> Option<BTreeSet<(Kind, String)>> {
        let held = self.part_held()?;
        let keys = self.objects.keys().filter(|k| held.contains(k));
        Some(keys.cloned().collect())
    }

    /// The objects outside this replica using its structures, by structure
    /// (`part_users`), as last noted.
    pub fn part_users(&self) -> &std::collections::BTreeMap<String, Vec<crate::shared::User>> {
        &self.part_users
    }

    /// Reads the part noted in the project file, if any.
    pub(crate) fn read_part(&mut self) -> Result<(), SessionError> {
        self.part = match self.conn.meta(PART_KEY)? {
            Some(text) => {
                let listed: Vec<(Kind, String)> = serde_json::from_str(&text)
                    .map_err(|e| SessionError::Store(format!("part: {e}")))?;
                Some(listed.into_iter().collect())
            }
            None => None,
        };
        Ok(())
    }

    /// In a part: refuses a user's command it cannot see the whole of (a
    /// deletion, a rename and what is made of them). An offline working set
    /// takes the deletions it can see the whole of
    /// ([`Self::check_part_deletion`]), and renames of what was made in it.
    pub(crate) fn check_part_command(&self, command: &Command) -> Result<(), SessionError> {
        let Some(held) = self.part_held() else {
            return Ok(());
        };
        let whole = |what: &str| {
            Err(refused(format!(
                "{what} is made on the whole line: in a working set what it takes with it \
                 or must follow may be outside it"
            )))
        };
        match command {
            Command::Batch { commands } => {
                for c in commands {
                    self.check_part_command(c)?;
                }
                Ok(())
            }
            Command::Delete {
                kind: kind @ (Kind::Structure | Kind::Section | Kind::Jumper | Kind::Spacer),
                id,
                ..
            } if held.exported.is_some() => {
                self.check_part_deletion(*kind, id, self.deletion_impact(*kind, id)?)
            }
            Command::Delete { kind, id, .. }
                if of_kind(*kind).is_some() && held.made(&(*kind, id.clone())) =>
            {
                self.check_part_deletion(*kind, id, self.deletion_impact(*kind, id)?)
            }
            // (Not onto the id of an exported object, deleted here: on the
            // network others may refer to that one.)
            Command::Rename { kind, id, new_id }
                if held.made(&(*kind, id.clone()))
                    && held.made(&(*kind, new_id.trim().to_owned())) =>
            {
                Ok(())
            }
            Command::DeleteStructure { id, .. } if held.exported.is_some() => {
                self.check_part_deletion(Kind::Structure, id, self.structure_deletion(id)?)
            }
            Command::DeleteAttachment {
                structure,
                set,
                phase,
                ..
            } if held.exported.is_some() => {
                let set = phase.map_or(*set, |p| ohl_line::assembly::set_from_v1(*set, p));
                let impact = self.attachment_deletion(structure, set)?;
                self.check_part_deletion(Kind::Structure, structure, impact)
            }
            Command::Delete { kind, .. } if of_kind(*kind).is_some() => whole("a deletion"),
            Command::DeleteStructure { .. } | Command::DeleteAttachment { .. } => {
                whole("a deletion")
            }
            Command::Rename { .. }
            | Command::RenameAttachment { .. }
            | Command::RenamePoint { .. }
            | Command::RenameSystem { .. } => whole("a rename"),
            Command::ReplaceStructure { .. } => whole("replacing a structure"),
            Command::ReplaceLine { .. } => whole("replacing the line"),
            _ => Ok(()),
        }
    }

    /// In an offline working set: refuses deleting `kind`/`id` where that
    /// takes along (`impact`) what is not in the working set — in the file to
    /// be read only, or noted as using the structure from outside. What uses
    /// it beyond what the file knows is found when the work comes back
    /// ([`Self::brought_back`]).
    fn check_part_deletion(
        &self,
        kind: Kind,
        id: &str,
        impact: crate::Impact,
    ) -> Result<(), SessionError> {
        let Some(held) = self.part_held() else {
            return Ok(());
        };
        if !held.contains(&(kind, id.to_owned())) {
            // (Said by [`Self::check_part_objects`].)
            return Ok(());
        }
        let read: BTreeSet<(Kind, String)> =
            (impact.objects()).filter(|k| !held.contains(k)).collect();
        let outside = match kind {
            Kind::Structure => self.part_users.get(id).map_or(0, Vec::len),
            _ => 0,
        };
        match read.len() + outside {
            0 => Ok(()),
            n => Err(refused(format!(
                "deleting {} {id} would take {n} object(s) along that are not in this offline \
                 working set, or only to be read: export again with their routes, or delete it \
                 on the network, which lists them first",
                kind.as_str()
            ))),
        }
    }

    /// In a part: refuses changing an object of the context (of the line,
    /// there and not in the working set).
    pub(crate) fn check_part_objects(&self, prims: &[Command]) -> Result<(), SessionError> {
        let Some(held) = self.part_held() else {
            return Ok(());
        };
        for p in prims {
            let (Command::Put { kind, id, .. } | Command::Delete { kind, id, .. }) = p else {
                continue;
            };
            let key = (*kind, id.clone());
            if of_kind(*kind).is_some() && self.objects.contains_key(&key) && !held.contains(&key) {
                return Err(refused(format!(
                    "{} {id} is outside the working set (it is there because the working set \
                     refers to it): it is changed on the whole line",
                    kind.as_str()
                )));
            }
        }
        Ok(())
    }

    /// Requires `user` to be at least `role` (re-exported for the part's
    /// tests).
    #[cfg(test)]
    pub(crate) fn part_role(&self, user: &str, role: crate::Role) -> Result<(), SessionError> {
        self.require(user, role)
    }
}

/// The line `line` holding only the objects `keep`, in their order, with
/// its settings.
fn part_of(line: &Line, index: &LineIndex, keep: &BTreeSet<(Of, String)>) -> Line {
    // Its settings only, then the objects kept (never a copy of the whole
    // line, phase 6); the old alignment of older files as the line has it.
    let mut part = line.settings_only();
    part.alignment = line.alignment.clone();
    for of in Of::ALL {
        let mut at: Vec<usize> = keep
            .iter()
            .filter(|(k, _)| *k == of)
            .filter_map(|(_, id)| index.position(of, id))
            .collect();
        at.sort_unstable();
        for k in at {
            let id = match of {
                Of::Route => &line.routes[k].id,
                Of::Alignment => &line.alignments[k].id,
                Of::AlignmentPoint => &line.alignment_points[k].id,
                Of::Structure => &line.structures[k].id,
                Of::Section => &line.sections[k].id,
                Of::Jumper => &line.jumpers[k].id,
                Of::Spacer => &line.spacers[k].id,
            };
            match index.get(line, of, id) {
                Some(Item::Route(x)) => part.routes.push(x),
                Some(Item::Alignment(x)) => part.alignments.push(x),
                Some(Item::AlignmentPoint(x)) => part.alignment_points.push(x),
                Some(Item::Structure(x)) => part.structures.push(*x),
                Some(Item::Section(x)) => part.sections.push(*x),
                Some(Item::Jumper(x)) => part.jumpers.push(*x),
                Some(Item::Spacer(x)) => part.spacers.push(x),
                None => {}
            }
        }
    }
    // Starts on sections left out go (as a line read drops them).
    part.drop_stale_circuit_starts();
    let _ = kind_of;
    part
}
