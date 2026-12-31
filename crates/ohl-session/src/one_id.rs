// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One id, one object, within a batch. Each step of a [`Command::Batch`]
//! is planned against the line as it was before the batch, so a step does
//! not see what the ones before it did to the ids: two structures given
//! the same free id were both accepted, and the second took the place of
//! the first. The ids the steps give and take are followed here, and the
//! batch is refused whole where the same steps one after the other would
//! be:
//!
//! - an id given to an object that an earlier step gave to another one, or
//!   under which an earlier step made one;
//! - a step on an object an earlier step deleted or gave another id.
//!
//! What a deletion or a rename only takes along (the sections of a
//! structure renamed, a structure's alignment points) and an earlier step
//! deleted stays deleted; deleting it again is no fault. What a deletion
//! changes of an object an earlier step wrote (a point taken off its
//! alignment, a set off its structure), it changes on what that step wrote:
//! two points of one alignment deleted together are both off it.
//!
//! A put after a rename onto the same id changes the renamed object, and a
//! put after a deletion makes a new one: as one after the other. Two puts
//! of one new id are a new object and its change for the session; that
//! they are two objects only the one who made them knows (the tables ask).
//!
//! Expected cost: nothing for a batch that neither renames nor deletes;
//! else a look-up per put and delete of it.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{Command, Kind, Session, SessionError, json, refused, without_set};

type Key = (Kind, String);

/// The ids the steps so far gave and took.
#[derive(Default)]
struct Ids {
    /// Under an id: made by a step (`None`), or the object that had the id
    /// named before.
    came: BTreeMap<Key, Option<String>>,
    /// Of an id: its object deleted (`None`), or the id it has now.
    gone: BTreeMap<Key, Option<String>>,
    /// Where the last put of an object is among those planned.
    put: BTreeMap<Key, usize>,
}

/// What a deletion takes off the objects that stay.
enum Taken {
    /// The object of this kind and id.
    Object(Kind, String),
    /// A set of a structure.
    Set(u32),
}

impl Taken {
    fn by(command: &Command) -> Option<Self> {
        match command {
            Command::Delete { kind, id, .. } => Some(Self::Object(*kind, id.clone())),
            Command::DeleteStructure { id, .. } => Some(Self::Object(Kind::Structure, id.clone())),
            Command::DeleteAttachment { set, phase, .. } => Some(Self::Set(
                phase.map_or(*set, |p| ohl_line::assembly::set_from_v1(*set, p)),
            )),
            _ => None,
        }
    }

    /// Object `value` of `kind`, as an earlier step wrote it, without what
    /// is taken off it.
    fn off(&self, kind: Kind, mut value: Value) -> Result<Value, SessionError> {
        let mut out_of = |list: &str, id: &str| {
            if let Some(l) = value.get_mut(list).and_then(Value::as_array_mut) {
                l.retain(|x| x.as_str() != Some(id));
            }
        };
        match (self, kind) {
            (Self::Object(Kind::AlignmentPoint, id), Kind::Alignment) => out_of("points", id),
            (Self::Object(Kind::Route, id), Kind::Structure) => out_of("routes", id),
            (Self::Object(Kind::Structure, id), Kind::AlignmentPoint) => {
                if value.get("structure").and_then(Value::as_str) == Some(id)
                    && let Some(o) = value.as_object_mut()
                {
                    o.remove("structure");
                }
            }
            (Self::Set(set), Kind::Structure) => {
                let s = serde_json::from_value(value)
                    .map_err(|e| refused(format!("invalid structure: {e}")))?;
                return Ok(json(&without_set(s, *set)));
            }
            _ => {}
        }
        Ok(value)
    }
}

/// Whether `command` renames or deletes: it writes other objects only
/// because they name what it renames or deletes.
fn takes_along(command: &Command) -> bool {
    matches!(
        command,
        Command::Rename { .. }
            | Command::RenameAttachment { .. }
            | Command::RenameSystem { .. }
            | Command::Delete { .. }
            | Command::DeleteAttachment { .. }
            | Command::DeleteStructure { .. }
    )
}

/// Whether a step of `command` renames or deletes: else no id is given or
/// taken twice.
fn moves_ids(command: &Command) -> bool {
    match command {
        Command::Batch { commands } => commands.iter().any(moves_ids),
        Command::ReplaceStructure { .. } => true,
        c => takes_along(c),
    }
}

/// The object a step renames or deletes, with its new id.
fn target(command: &Command) -> Option<(Kind, &str, Option<&str>)> {
    match command {
        Command::Rename { kind, id, new_id } => Some((*kind, id, Some(new_id.trim()))),
        Command::RenameSystem { id, new_id } => Some((Kind::System, id, Some(new_id.trim()))),
        Command::Delete { kind, id, .. } => Some((*kind, id, None)),
        Command::DeleteStructure { id, .. } => Some((Kind::Structure, id, None)),
        _ => None,
    }
}

impl Ids {
    /// Refuses a step on `(kind, id)` when an earlier one took the id.
    fn there(&self, kind: Kind, id: &str) -> Result<(), SessionError> {
        let k = kind.as_str().replace('_', " ");
        match self.gone.get(&(kind, id.to_owned())) {
            None => Ok(()),
            Some(None) => Err(refused(format!(
                "no {k} {id}: it is deleted earlier in the same change"
            ))),
            Some(Some(now)) => Err(refused(format!(
                "no {k} {id}: it is given the id {now} earlier in the same change"
            ))),
        }
    }

    /// Refuses `new` for the object `(kind, id)` when an earlier step gave
    /// it to another one or made one under it.
    fn free(&self, kind: Kind, id: &str, new: &str) -> Result<(), SessionError> {
        let k = kind.as_str().replace('_', " ");
        match self.came.get(&(kind, new.to_owned())) {
            None => Ok(()),
            Some(None) => Err(refused(format!(
                "{k} {id} cannot have the id {new}: a new {k} {new} is made in the same change"
            ))),
            Some(Some(other)) => Err(refused(format!(
                "{k}s {other} and {id} are both given the id {new}: each needs an id of its own"
            ))),
        }
    }
}

impl Session {
    /// [`Session::primitives`] of a user's command, its steps' ids
    /// followed.
    pub(crate) fn primitives_one_id(
        &self,
        command: Command,
        out: &mut Vec<Command>,
        notes: &mut Vec<String>,
    ) -> Result<(), SessionError> {
        if !matches!(command, Command::Batch { .. }) || !moves_ids(&command) {
            return self.primitives(command, out, notes, true);
        }
        self.steps(command, &mut Ids::default(), out, notes)
    }

    fn steps(
        &self,
        command: Command,
        ids: &mut Ids,
        out: &mut Vec<Command>,
        notes: &mut Vec<String>,
    ) -> Result<(), SessionError> {
        if let Command::Batch { commands } = command {
            return (commands.into_iter()).try_for_each(|c| self.steps(c, ids, out, notes));
        }
        // An object put whole is there afterwards, whatever was before.
        if let Command::Put { kind, id, .. } = &command {
            let key = (*kind, id.clone());
            if ids.gone.remove(&key).is_some() || !self.objects.contains_key(&key) {
                ids.came.entry(key.clone()).or_insert(None);
            }
            ids.put.insert(key, out.len());
            return self.primitives(command, out, notes, true);
        }
        // Every object of the line put anew.
        if matches!(command, Command::ReplaceLine { .. }) {
            *ids = Ids::default();
            return self.primitives(command, out, notes, true);
        }
        let along = takes_along(&command);
        let taken = Taken::by(&command);
        let target = target(&command).map(|(k, id, to)| (k, id.to_owned(), to.map(str::to_owned)));
        if let Some((kind, id, new)) = &target {
            if new.is_some() || ids.gone.get(&(*kind, id.clone())) != Some(&None) {
                ids.there(*kind, id)?;
            }
            if let Some(new) = new {
                ids.free(*kind, id, new)?;
            }
        }
        let mut step = Vec::new();
        self.primitives(command, &mut step, notes, true)?;
        let own = |k: Kind, i: &str| {
            (target.as_ref())
                .is_some_and(|(kind, id, new)| k == *kind && (i == id || new.as_deref() == Some(i)))
        };
        for mut c in step {
            if let (
                Some(taken),
                Command::Put {
                    kind, id, value, ..
                },
            ) = (&taken, &mut c)
                && let Some(&at) = ids.put.get(&(*kind, id.clone()))
                && let Command::Put { value: written, .. } = &out[at]
            {
                *value = taken.off(*kind, written.clone())?;
            }
            match &c {
                Command::Put { kind, id, .. } | Command::Delete { kind, id, .. }
                    if !own(*kind, id) =>
                {
                    let key = (*kind, id.clone());
                    let deletes = matches!(c, Command::Delete { .. });
                    if (along || deletes) && ids.gone.get(&key) == Some(&None) {
                        continue;
                    }
                    ids.there(*kind, id)?;
                    if deletes {
                        ids.came.remove(&key);
                        ids.gone.insert(key, None);
                    }
                }
                _ => {}
            }
            match &c {
                Command::Put { kind, id, .. } => {
                    ids.put.insert((*kind, id.clone()), out.len());
                }
                Command::Delete { kind, id, .. } => {
                    ids.put.remove(&(*kind, id.clone()));
                }
                _ => {}
            }
            out.push(c);
        }
        if let Some((kind, id, new)) = target {
            ids.came.remove(&(kind, id.clone()));
            ids.gone.insert((kind, id.clone()), new.clone());
            if let Some(new) = new {
                ids.gone.remove(&(kind, new.clone()));
                ids.came.insert((kind, new), Some(id));
            }
        }
        Ok(())
    }
}
