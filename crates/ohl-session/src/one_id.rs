// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A batch does what the same steps do one after the other. Each step of a
//! [`Command::Batch`] is planned against the line as it was before the
//! batch; what the steps write and which ids they give and take is followed
//! here. **Where a step meets what one before it renamed, deleted, made or
//! wrote**, the steps so far are carried out in memory first
//! ([`Session::go_ahead`]) and it is planned on what they leave: "delete T4,
//! T5 to T4, T6 to T5", two structures of one section renamed, an object
//! moved and then renamed. The line is put back when the batch is planned,
//! or refused; only its last state is checked, and it is one step for Undo.
//!
//! The batch is refused whole where the same steps one after the other
//! would be:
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
//! Expected cost: nothing for a batch of puts; else a look-up per put and
//! delete of it, and where steps meet, the ones since the last time carried
//! out in memory: each is once at most.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use ohl_line::Line;
use ohl_line::index::LineIndex;
use serde_json::Value;

use super::in_place::{self, Journal};
use super::{Command, Kind, Session, SessionError, json, refused, without_set};

type Key = (Kind, String);

#[cfg(test)]
thread_local! {
    /// How often steps were carried out in memory (tests).
    pub(crate) static AHEAD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The ids the steps so far gave and took, since the last carried out in
/// memory.
#[derive(Default)]
struct Ids {
    /// Where the puts and deletes not carried out yet begin.
    from: usize,
    /// All the batch deleted that is not there again.
    deleted: BTreeSet<Key>,
    /// The words in what the steps put for themselves: the ids they name.
    named: HashSet<String>,
    /// The line was replaced whole.
    whole: bool,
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

/// Whether a step of `command` is planned from the line: puts are as given.
fn reads_the_line(command: &Command) -> bool {
    match command {
        Command::Batch { commands } => commands.iter().any(reads_the_line),
        Command::Put { .. } | Command::ChangePoints { .. } | Command::ChangeSurvey { .. } => false,
        _ => true,
    }
}

/// The ids `command` names; none: it reads more of the line than what they
/// name.
fn names(command: &Command) -> Option<Vec<&str>> {
    Some(match command {
        Command::Rename { id, .. }
        | Command::RenameSystem { id, .. }
        | Command::RenamePoint { id, .. }
        | Command::Delete { id, .. }
        | Command::DeleteStructure { id, .. }
        | Command::ReplaceStructure { id, .. }
        | Command::MoveStructure { id, .. } => vec![id.as_str()],
        Command::DeleteAttachment { structure, .. }
        | Command::RenameAttachment { structure, .. }
        | Command::LinkPoint { structure, .. }
        | Command::UnlinkPoint { structure, .. }
        | Command::RelinkPoints { structure, .. } => vec![structure.as_str()],
        Command::SetWindFactor { section, .. } | Command::SetStringing { section, .. } => {
            vec![section.as_str()]
        }
        Command::MoveAlignmentPoint { route, .. }
        | Command::InsertAlignmentPoint { route, .. }
        | Command::RemoveAlignmentPoint { route, .. }
        | Command::DetachAlignmentPoint { route, .. } => vec![route.as_str()],
        Command::TieAlignmentPoint {
            route, structure, ..
        } => vec![route.as_str(), structure.as_str()],
        _ => return None,
    })
}

/// The words of `value`, into `out`.
fn words(value: &Value, out: &mut HashSet<String>) {
    match value {
        Value::String(s) if !out.contains(s) => _ = out.insert(s.clone()),
        Value::Array(l) => l.iter().for_each(|v| words(v, out)),
        Value::Object(o) => o.values().for_each(|v| words(v, out)),
        _ => {}
    }
}

/// What carrying steps out in memory changed, as it was.
enum Before {
    /// In place.
    InPlace(Journal),
    /// The line made again whole.
    Whole(Journal, Box<Line>, Option<Arc<LineIndex>>),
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

impl Ids {
    /// Whether `command`, planned as `step`, meets what an earlier step
    /// renamed, deleted, made or wrote. (`taken`: what a deletion takes off
    /// an object an earlier step wrote, it takes off what that wrote.)
    fn meets(&self, command: &Command, step: &[Command]) -> bool {
        let Some(named) = names(command) else {
            return true;
        };
        if self.whole || named.iter().any(|id| self.named.contains(*id)) {
            return true;
        }
        let target = target(command).map(|(k, id, new)| ((k, id.to_owned()), new));
        let new = target.as_ref().and_then(|((k, _), new)| {
            let new = new.as_ref()?;
            Some((*k, (*new).to_owned()))
        });
        if let Some((key, _)) = &target
            && (self.came.contains_key(key) || new.is_some() && self.put.contains_key(key))
        {
            return true;
        }
        if new.as_ref().is_some_and(|n| self.gone.contains_key(n)) {
            return true;
        }
        let taken = Taken::by(command).is_some();
        step.iter().any(|c| match c {
            Command::Put { kind, id, .. } => {
                let key = (*kind, id.clone());
                self.put.contains_key(&key) && !taken
                    || matches!(self.gone.get(&key), Some(Some(_)))
            }
            Command::Delete { kind, id, .. } => {
                let key = (*kind, id.clone());
                target.as_ref().is_none_or(|(own, _)| *own != key)
                    && (self.put.contains_key(&key) || matches!(self.gone.get(&key), Some(Some(_))))
            }
            _ => false,
        })
    }
}

impl Session {
    /// [`Session::primitives`] of a user's command, its steps one after the
    /// other. The line is as it was afterwards.
    pub(crate) fn primitives_one_id(
        &mut self,
        command: Command,
        out: &mut Vec<Command>,
        notes: &mut Vec<String>,
    ) -> Result<(), SessionError> {
        if !matches!(command, Command::Batch { .. }) || !reads_the_line(&command) {
            return self.primitives(command, out, notes, true);
        }
        let mut before = Vec::new();
        let done = self.steps(command, &mut Ids::default(), &mut before, out, notes);
        for b in before.into_iter().rev() {
            let j = match b {
                Before::InPlace(j) => j,
                Before::Whole(j, line, index) => {
                    self.line = *line;
                    self.index = index;
                    j
                }
            };
            in_place::revert(
                &mut self.objects,
                &mut self.line,
                &mut self.index,
                &mut self.spatial,
                j,
            );
        }
        done
    }

    /// Carries the puts and deletes of `out` not carried out yet out in
    /// memory, not checked, for the next step to be planned on; how to take
    /// it back into `before`. The annotations attached to what they delete
    /// go with it, and are added to `out`.
    fn go_ahead(
        &mut self,
        ids: &mut Ids,
        before: &mut Vec<Before>,
        out: &mut Vec<Command>,
    ) -> Result<(), SessionError> {
        #[cfg(test)]
        AHEAD.with(|n| n.set(n.get() + 1));
        let mut part: Vec<Command> = (out[ids.from..].iter())
            .filter(|c| !c.changes_points())
            .cloned()
            .collect();
        super::deleted_once(&mut part);
        let part = self.setting_objects(part, true);
        let mut j = Journal::default();
        let done = self.unchecked_in_place(&part, &mut j);
        match done {
            Ok(true) => before.push(Before::InPlace(j)),
            Ok(false) => {
                let line = super::unchecked_line_of(&self.objects);
                let (line, bad) = match line {
                    Ok(line) => (line, None),
                    Err(e) => (self.line.clone(), Some(e)),
                };
                let was = std::mem::replace(&mut self.line, line);
                before.push(Before::Whole(j, Box::new(was), self.index.take()));
                if let Some(e) = bad {
                    return Err(e);
                }
            }
            Err(e) => {
                before.push(Before::InPlace(j));
                return Err(e);
            }
        }
        if part.iter().any(|c| matches!(c, Command::Delete { .. })) {
            let gone: Vec<Command> = in_place::orphans(&self.objects, &self.line)
                .into_iter()
                .map(|id| Command::Delete {
                    kind: Kind::Annotation,
                    id,
                    confirm: false,
                })
                .collect();
            let mut j = Journal::default();
            in_place::change_objects(&mut self.objects, &gone, &mut j)?;
            before.push(Before::InPlace(j));
            out.extend(gone);
        }
        *ids = Ids {
            from: out.len(),
            deleted: std::mem::take(&mut ids.deleted),
            ..Ids::default()
        };
        Ok(())
    }

    fn steps(
        &mut self,
        command: Command,
        ids: &mut Ids,
        before: &mut Vec<Before>,
        out: &mut Vec<Command>,
        notes: &mut Vec<String>,
    ) -> Result<(), SessionError> {
        if let Command::Batch { commands } = command {
            return (commands.into_iter()).try_for_each(|c| self.steps(c, ids, before, out, notes));
        }
        // An object put whole is there afterwards, whatever was before.
        if let Command::Put {
            kind, id, value, ..
        } = &command
        {
            let key = (*kind, id.clone());
            if ids.gone.remove(&key).is_some() || !self.objects.contains_key(&key) {
                ids.came.entry(key.clone()).or_insert(None);
            }
            ids.deleted.remove(&key);
            ids.put.insert(key, out.len());
            words(value, &mut ids.named);
            return self.primitives(command, out, notes, true);
        }
        if !reads_the_line(&command) {
            return self.primitives(command, out, notes, true);
        }
        // Every object of the line put anew.
        if matches!(command, Command::ReplaceLine { .. }) {
            if out.len() > ids.from {
                self.go_ahead(ids, before, out)?;
            }
            *ids = Ids {
                from: out.len(),
                whole: true,
                ..Ids::default()
            };
            return self.primitives(command, out, notes, true);
        }
        // Deleted, or taken along, by an earlier step carried out already.
        if let Some((kind, id, None)) = target(&command) {
            let key = (kind, id.to_owned());
            if ids.deleted.contains(&key)
                && !self.objects.contains_key(&key)
                && !ids.came.contains_key(&key)
            {
                return Ok(());
            }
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
        let said = notes.len();
        let mut step = Vec::new();
        let planned = self.primitives(command.clone(), &mut step, notes, true);
        if out.len() > ids.from && (planned.is_err() || ids.meets(&command, &step)) {
            notes.truncate(said);
            step.clear();
            let gone = ids.gone.clone();
            self.go_ahead(ids, before, out)?;
            if let Err(e) = self.primitives(command.clone(), &mut step, notes, true) {
                // (One it names is gone: where to, in words.)
                let was = Ids {
                    gone,
                    ..Ids::default()
                };
                let named = names(&command).unwrap_or_default();
                for (kind, id) in was.gone.keys().filter(|k| named.contains(&k.1.as_str())) {
                    was.there(*kind, id)?;
                }
                return Err(e);
            }
        } else {
            planned?;
        }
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
                        ids.deleted.insert(key.clone());
                        ids.gone.insert(key, None);
                    }
                }
                _ => {}
            }
            match &c {
                Command::Put {
                    kind, id, value, ..
                } => {
                    let key = (*kind, id.clone());
                    if !self.objects.contains_key(&key) && target.is_none() {
                        ids.came.entry(key.clone()).or_insert(None);
                    }
                    ids.deleted.remove(&key);
                    ids.put.insert(key, out.len());
                    // (One that renames or deletes names no other than
                    // before.)
                    if !along {
                        words(value, &mut ids.named);
                    }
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
            if new.is_none() {
                ids.deleted.insert((kind, id.clone()));
            }
            if let Some(new) = new {
                ids.deleted.remove(&(kind, new.clone()));
                ids.gone.remove(&(kind, new.clone()));
                ids.came.insert((kind, new), Some(id));
            }
        }
        Ok(())
    }
}
