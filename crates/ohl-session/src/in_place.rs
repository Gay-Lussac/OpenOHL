// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Commands applied in place (country server, phase 3, ADR-0013): the
//! objects, the line and the spatial index of the line worked on are
//! changed where the command changes them, the line is validated locally
//! ([`ohl_line::Line::validate_local`]: the objects changed and those
//! referring to them, found by the reference index
//! [`ohl_line::index::LineIndex`]), the sections to solve again and the
//! index entries are worked out from the objects changed — nothing is
//! copied, nothing is rebuilt from every object's JSON. An edit costs what
//! it touches, not the size of the line.
//!
//! The result is the same as the whole path's (the line made again from
//! every object and validated whole, the index and the dirty sections
//! from the two lines): the same line, refusals, log entries, index rows
//! and file (tested on random command sequences, `in_place_tests`, and
//! by the synthetic country's tests). Where the local path cannot be sure
//! of that, the command goes the whole way, as before:
//!
//! - a change of the line's settings (`meta` rows: systems, circuits,
//!   groups, defaults…) — every object may read them;
//! - an object in a form of older files that the line reads into another
//!   (routes of version 2, alignments of version 3, a structure's own
//!   load case sets of before 2026-11-15, a section's circuit name no
//!   circuit has, or a line holding such names): reading them changes
//!   other objects too;
//! - the import, and commands changing a large part of the line (more
//!   than [`WHOLE_ABOVE`] objects plus an eighth of the line): there the
//!   whole path is the faster one.
//!
//! A command applied in place keeps a journal (the objects, the line's
//! objects and index entries as they were) to put everything back when it
//! is refused half-way, and for the unit of work it is part of.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ohl_line::index::{Item, LineIndex, Of};
use ohl_line::validate::Scope;
use ohl_line::{Line, SectionPoint};

use crate::{Applied, Command, Kind, Object, Session, SessionError, refused, spatial};

/// Commands changing more line objects than this (plus an eighth of the
/// line) go the whole way (faster there; the same result).
pub const WHOLE_ABOVE: usize = 2000;

/// The objects of a line, as the session keeps them.
type Objects = BTreeMap<(Kind, String), Object>;
/// The inverse of puts and deletes, and the objects they changed.
type Undone = (Vec<Command>, Vec<(Kind, String)>);
/// A line object as it was and its place (none: not there).
type Was = Option<(Item, usize)>;
/// The spatial index entries of a line.
type Spatial = BTreeMap<(Kind, String), spatial::Entry>;

#[cfg(test)]
thread_local! {
    /// Commands applied in place, sent the whole way, refused (tests).
    pub(crate) static COUNTS: std::cell::RefCell<[usize; 3]> = const { std::cell::RefCell::new([0; 3]) };
    /// The wind sides kept through a command the whole way, made again in
    /// it (tests).
    pub(crate) static SIDES_THROUGH: std::cell::RefCell<[usize; 2]> = const { std::cell::RefCell::new([0; 2]) };
}

/// The kind of line object of a session kind.
pub(crate) fn of_kind(kind: Kind) -> Option<Of> {
    Some(match kind {
        Kind::Route => Of::Route,
        Kind::Alignment => Of::Alignment,
        Kind::AlignmentPoint => Of::AlignmentPoint,
        Kind::Structure => Of::Structure,
        Kind::Section => Of::Section,
        Kind::Jumper => Of::Jumper,
        Kind::Spacer => Of::Spacer,
        Kind::Meta
        | Kind::Report
        | Kind::Library
        | Kind::PointCloud
        | Kind::Surface
        | Kind::Annotation
        | Kind::System
        | Kind::Circuit
        | Kind::StructureGroup
        | Kind::CircuitStart => {
            return None;
        }
    })
}

/// The session kind of a line object's kind.
pub(crate) fn kind_of(of: Of) -> Kind {
    match of {
        Of::Route => Kind::Route,
        Of::Alignment => Kind::Alignment,
        Of::AlignmentPoint => Kind::AlignmentPoint,
        Of::Structure => Kind::Structure,
        Of::Section => Kind::Section,
        Of::Jumper => Kind::Jumper,
        Of::Spacer => Kind::Spacer,
    }
}

/// What a command applied in place changed in memory, as it was.
#[derive(Default)]
pub(crate) struct Journal {
    /// The objects as they were (none: not there), in the order changed.
    objects: Vec<((Kind, String), Option<Object>)>,
    /// The line's objects made again, as they were (value and place;
    /// none: not there).
    items: Vec<(Of, String, Was)>,
    /// The circuit starts as they were, when they changed.
    starts: Option<Vec<SectionPoint>>,
    /// The systems, circuits and structure groups as they were, when
    /// their objects changed (session schema 7).
    systems: Option<Vec<ohl_line::electrical::System>>,
    circuits: Option<Vec<ohl_line::circuits::Circuit>>,
    groups: Option<Vec<ohl_line::StructureGroup>>,
    /// The spatial index entries as they were, in the order changed.
    spatial: Vec<((Kind, String), Option<spatial::Entry>)>,
    /// The wind sides kept were brought up to date (put back: dropped,
    /// worked out again when next needed).
    pub(crate) sides: bool,
}

impl Journal {
    /// The objects as they were (none: not there), in the order changed.
    pub(crate) fn objects(&self) -> impl Iterator<Item = &((Kind, String), Option<Object>)> {
        self.objects.iter()
    }

    /// Whether every line object of `changed` was in the line before and
    /// refers to what it did (`line` and its `index` as they are now).
    fn linked(&self, changed: &[(Kind, String)], line: &Line, index: Option<&LineIndex>) -> bool {
        let Some(index) = index else {
            return false;
        };
        let said = |k: Kind, id: &str| {
            of_kind(k).is_none_or(|of| self.items.iter().any(|(o, i, _)| *o == of && i == id))
        };
        changed.iter().all(|(k, id)| said(*k, id))
            && self.items.iter().all(|(of, id, was)| {
                was.as_ref().is_some_and(|(was, at)| {
                    index
                        .get(line, *of, id)
                        .is_some_and(|now| same_links(was, &now))
                        // (A route's first alignment is that of its stations.)
                        && (*of != Of::Alignment || index.position(*of, id) == Some(*at))
                })
            })
    }
}

/// Whether a line object refers to the same as before, in the same way:
/// what the routes, the users of a structure and a working set are worked
/// out from, but for places.
fn same_links(was: &Item, now: &Item) -> bool {
    match (was, now) {
        (Item::Route(_), Item::Route(_)) => true,
        (Item::Alignment(a), Item::Alignment(b)) => a.route == b.route && a.points == b.points,
        (Item::AlignmentPoint(a), Item::AlignmentPoint(b)) => a.structure == b.structure,
        (Item::Structure(a), Item::Structure(b)) => a.routes == b.routes,
        // (A jumper tapped on a span point is at that span's structures.)
        (Item::Section(a), Item::Section(b)) => {
            a.points == b.points && a.span_points == b.span_points
        }
        (Item::Jumper(a), Item::Jumper(b)) => {
            let held = |j: &ohl_line::Jumper| -> Vec<String> {
                j.supports()
                    .iter()
                    .map(|c| c.structure_id(j).to_owned())
                    .collect()
            };
            a.from == b.from && a.to == b.to && held(a) == held(b)
        }
        (Item::Spacer(a), Item::Spacer(b)) => {
            a.a.section == b.a.section && a.b.section == b.b.section
        }
        _ => false,
    }
}

/// What the line's update gives the rest of the command.
struct LineChange {
    /// The line's objects made again, as they were.
    before: Vec<(Of, String, Option<Item>)>,
    /// The sections whose wind side turned (the wind sides kept).
    sides: Option<BTreeSet<String>>,
    /// The objects whose index entry may differ.
    placed: BTreeSet<(Kind, String)>,
    /// The systems changed: every section is solved again (as the whole
    /// way's [`ohl_line::diff`] has it).
    systems: bool,
}

/// Puts back what `j` changed, in `objects`, `line` (with its `index`)
/// and `spatial`.
pub(crate) fn revert(
    objects: &mut Objects,
    line: &mut Line,
    index: &mut Option<Arc<LineIndex>>,
    spatial: &mut Spatial,
    j: Journal,
) {
    for (key, old) in j.objects.into_iter().rev() {
        match old {
            Some(o) => {
                objects.insert(key, o);
            }
            None => {
                objects.remove(&key);
            }
        }
    }
    if !j.items.is_empty() {
        let index = Arc::make_mut(index.get_or_insert_with(|| Arc::new(LineIndex::of(line))));
        // A kind whose objects all stand where they stood is replaced in
        // place: taking one out and putting it back numbers all after it.
        let moved: Vec<Of> = (j.items.iter())
            .filter(|(of, id, was)| index.position(*of, id) != was.as_ref().map(|w| w.1))
            .map(|(of, ..)| *of)
            .collect();
        let (placed, same): (Vec<_>, Vec<_>) =
            (j.items.into_iter()).partition(|(of, ..)| moved.contains(of));
        for (item, _) in same.into_iter().filter_map(|x| x.2) {
            index.replace(line, item);
        }
        for (of, id, _) in &placed {
            index.remove(line, *of, id);
        }
        let mut back: Vec<(Item, usize)> = placed.into_iter().filter_map(|x| x.2).collect();
        back.sort_by_key(|a| (a.0.of(), a.1));
        for (item, at) in back {
            index.insert(line, item, at);
        }
    }
    if let Some(s) = j.starts {
        line.circuit_starts = s;
    }
    if let Some(s) = j.systems {
        line.systems = s;
    }
    if let Some(c) = j.circuits {
        line.circuits = c;
    }
    if let Some(g) = j.groups {
        line.structure_groups = g;
    }
    for (key, e) in j.spatial.into_iter().rev() {
        match e {
            Some(e) => {
                spatial.insert(key, e);
            }
            None => {
                spatial.remove(&key);
            }
        }
    }
}

impl Session {
    /// Puts back what the command of journal `j` changed in the line worked
    /// on (O17, C3's question 17): [`revert`], then the wind sides kept
    /// brought back by the update an edit makes (the line's objects as the
    /// command left them taken as "before"), and the index by place
    /// brought back for the objects it changed — the same as the project
    /// read again, at the cost of the command (tested against a whole
    /// reading, `in_place_tests`).
    pub(crate) fn put_back_journal(&mut self, j: Journal) {
        let changed: Vec<(Kind, String)> = j.objects.iter().map(|(k, _)| k.clone()).collect();
        let mut sides = self.sides.take();
        // The line's objects as the command left them, and the sections
        // whose ends may move (as the command found them).
        let mut after: Vec<(Of, String, Was)> = Vec::new();
        let mut moved: BTreeSet<String> = BTreeSet::new();
        let moved_by =
            |moved: &mut BTreeSet<String>, index: &LineIndex, items: &[(Of, String, Was)]| {
                for (of, id, _) in items {
                    match of {
                        Of::Section => {
                            moved.insert(id.clone());
                        }
                        Of::Structure => moved
                            .extend(index.referrers_of(Of::Structure, id, Of::Section).cloned()),
                        _ => {}
                    }
                }
            };
        if sides.is_some() && !j.items.is_empty() {
            let index = Arc::make_mut(
                self.index
                    .get_or_insert_with(|| Arc::new(LineIndex::of(&self.line))),
            );
            after = j
                .items
                .iter()
                .map(|(of, id, _)| {
                    let at = index.position(*of, id);
                    (
                        *of,
                        id.clone(),
                        at.and_then(|k| index.get(&self.line, *of, id).map(|x| (x, k))),
                    )
                })
                .collect();
            moved_by(&mut moved, index, &after);
        }
        let touched_sides = j.sides || !j.items.is_empty();
        revert(
            &mut self.objects,
            &mut self.line,
            &mut self.index,
            &mut self.spatial,
            j,
        );
        if let Some(kept) = &mut sides
            && touched_sides
            && !after.is_empty()
        {
            let index = Arc::make_mut(
                self.index
                    .get_or_insert_with(|| Arc::new(LineIndex::of(&self.line))),
            );
            moved_by(&mut moved, index, &after);
            kept.update(
                &self.line,
                index,
                &moved,
                after
                    .iter()
                    .map(|(of, id, x)| (*of, id.as_str(), x.as_ref().map(|(o, k)| (o, *k)))),
            );
        }
        self.sides = sides;
        self.places_changed(&changed, false);
    }
}

/// Applies the puts and deletes `prims` to `objects`, as they were into `j`:
/// the inverse of each, in their order, and the objects changed.
pub(crate) fn change_objects(
    objects: &mut Objects,
    prims: &[Command],
    j: &mut Journal,
) -> Result<Undone, SessionError> {
    let mut inverse = Vec::new();
    let mut changed: Vec<(Kind, String)> = Vec::new();
    for p in prims.iter() {
        match p {
            Command::Put {
                kind,
                id,
                value,
                ord: wanted,
            } => {
                let key = (*kind, id.clone());
                let next = if objects.contains_key(&key) {
                    0
                } else {
                    next_ord(objects, *kind)
                };
                match objects.get_mut(&key) {
                    Some(o) => {
                        j.objects.push((key.clone(), Some(o.clone())));
                        let moved = wanted.filter(|w| *w != o.ord);
                        inverse.push(Command::Put {
                            kind: *kind,
                            id: id.clone(),
                            value: o.value.value(),
                            ord: moved.map(|_| o.ord),
                        });
                        o.value = crate::Json::of(value);
                        o.version += 1;
                        if let Some(w) = moved {
                            o.ord = w;
                        }
                    }
                    None => {
                        j.objects.push((key.clone(), None));
                        inverse.push(Command::Delete {
                            kind: *kind,
                            id: id.clone(),
                            confirm: false,
                        });
                        objects.insert(
                            key,
                            Object {
                                ord: wanted.unwrap_or(next),
                                version: 1,
                                value: crate::Json::of(value),
                            },
                        );
                    }
                }
                changed.push((*kind, id.clone()));
            }
            Command::Delete { kind, id, .. } => {
                let key = (*kind, id.clone());
                let old = objects
                    .remove(&key)
                    .ok_or_else(|| refused(format!("no {} {id}", kind.as_str())))?;
                inverse.push(Command::Put {
                    kind: *kind,
                    id: id.clone(),
                    value: old.value.value(),
                    ord: Some(old.ord),
                });
                j.objects.push((key, Some(old)));
                changed.push((*kind, id.clone()));
            }
            _ => unreachable!("expanded before"),
        }
    }
    Ok((inverse, changed))
}

/// The annotations of `objects` attached to what `line` does not have.
pub(crate) fn orphans(objects: &Objects, line: &Line) -> Vec<String> {
    let of: Vec<_> = (objects.range((Kind::Annotation, String::new())..))
        .take_while(|((k, _), _)| *k == Kind::Annotation)
        .map(|((_, id), o)| (id, o.value.value()))
        .collect();
    crate::annotations::orphaned(of.iter().map(|(id, v)| (*id, v)), line)
}

/// The next place among the objects of `kind` (after the last).
pub(crate) fn next_ord(objects: &Objects, kind: Kind) -> i64 {
    objects
        .range((kind, String::new())..)
        .take_while(|((k, _), _)| *k == kind)
        .map(|(_, o)| o.ord)
        .max()
        .map_or(0, |m| m + 1)
}

/// Parses `value` as a line object of kind `of`.
pub(crate) fn parse(of: Of, v: &crate::Json) -> Result<Item, serde_json::Error> {
    Ok(match of {
        Of::Route => Item::Route(v.parse()?),
        Of::Alignment => Item::Alignment(v.parse()?),
        Of::AlignmentPoint => Item::AlignmentPoint(v.parse()?),
        Of::Structure => Item::Structure(Box::new(v.parse()?)),
        Of::Section => Item::Section(Box::new(v.parse()?)),
        Of::Jumper => Item::Jumper(Box::new(v.parse()?)),
        Of::Spacer => Item::Spacer(v.parse()?),
    })
}

impl Session {
    /// The current line's reference index when it is made (it is at the
    /// opening, and kept up to date by the commands applied in place): for
    /// a program holding the line resolved, whose index it is too (the
    /// same objects in the same places; OHL-Design, 2026-12-20: one index
    /// instead of two, 89 MB on a country).
    pub fn line_index_made(&self) -> Option<&LineIndex> {
        self.index.as_deref()
    }

    /// [`Session::line_index_made`], shared: what a copy of that program's
    /// line taken to another thread holds. The session copies it before
    /// changing it while one is held: the copy's stays as it was, the
    /// index of the line it was taken with.
    pub fn line_index_shared(&self) -> Option<Arc<LineIndex>> {
        self.index.clone()
    }

    /// The current line's reference index (made when first needed).
    pub(crate) fn line_index(&mut self) -> &LineIndex {
        if self.index.is_none() {
            self.index = Some(Arc::new(LineIndex::of(&self.line)));
        }
        self.index.as_ref().expect("made above")
    }

    /// Checks what the session keeps in memory against what the whole way
    /// makes of its objects: the line (made again from every object and
    /// validated whole), the spatial index, the reference index, the wind
    /// sides and the route views kept with them (made whole again). For
    /// tests and measurements (cost: a whole reading of the line).
    #[doc(hidden)]
    pub fn check_kept(&self) -> Result<(), String> {
        if self.objects.is_empty() {
            return Ok(());
        }
        let again = crate::line_of(&self.objects).map_err(|e| e.to_string())?;
        if again != self.line {
            return Err("the line kept differs from the line made again".into());
        }
        if spatial::entries(&self.line, &self.grid) != self.spatial {
            return Err("the spatial index kept differs from the one made again".into());
        }
        self.check_places()?;
        if let Some(index) = &self.index
            && **index != LineIndex::of(&self.line)
        {
            return Err("the reference index kept differs from the one made again".into());
        }
        if let Some(sides) = &self.sides {
            if sides.against() != ohl_line::solve::sections_against_the_line(&self.line) {
                return Err("the wind sides kept differ from those worked out again".into());
            }
            sides.check_views(&self.line)?;
        }
        Ok(())
    }

    /// Whether the command's puts and deletes `prims` may go in place.
    pub(crate) fn suits_in_place(&self, prims: &[Command]) -> bool {
        // (A route that comes or goes takes its library entries in or out
        // of the line's sets.)
        let route = |p: &Command| {
            matches!(
                p,
                Command::Put {
                    kind: Kind::Route,
                    ..
                } | Command::Delete {
                    kind: Kind::Route,
                    ..
                }
            )
        };
        !self.whole_only
            && !(prims.iter().any(route) && crate::has_route_entries(&self.objects))
            && suit_in_place(
                &self.line,
                prims.iter().filter_map(|p| match p {
                    Command::Put { kind, id, .. } | Command::Delete { kind, id, .. } => {
                        Some((*kind, id.as_str()))
                    }
                    _ => None,
                }),
            )
    }

    /// Applies the puts and deletes `prims` to the objects and, where that
    /// can be in place, to the line and its index, neither validated nor
    /// written, `j` to put it back ([`revert`]): whether the line is up to
    /// date (else it is to be made again).
    pub(crate) fn unchecked_in_place(
        &mut self,
        prims: &[Command],
        j: &mut Journal,
    ) -> Result<bool, SessionError> {
        let suits = self.suits_in_place(prims);
        let (_, changed) = change_objects(&mut self.objects, prims, j)?;
        if !suits {
            return Ok(false);
        }
        let mut parts = Parts {
            objects: &self.objects,
            line: &mut self.line,
            index: &mut self.index,
            sides: None,
            spatial: &self.spatial,
            validated: false,
        };
        let done = update_line(&mut parts, &changed, false, j)?.is_some();
        if !done && !j.items.is_empty() {
            // Found out half-way: the line back as it was.
            revert(
                &mut self.objects,
                &mut self.line,
                &mut self.index,
                &mut self.spatial,
                std::mem::take(j),
            );
            change_objects(&mut self.objects, prims, j)?;
        }
        Ok(done)
    }

    /// Applies the puts and deletes `prims` (and the point changes
    /// `point_prims`) in place, validated locally, logged as
    /// `entry_kind`. `Ok(None)`: it cannot go in place (nothing changed:
    /// the whole path is to be taken). A refusal leaves everything as it
    /// was.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_in_place(
        &mut self,
        user: &str,
        mut prims: Vec<Command>,
        point_prims: Vec<Command>,
        entry_kind: &str,
        undoes: Option<i64>,
        cascade: bool,
        note: Option<String>,
    ) -> Result<Option<Applied>, SessionError> {
        let mut j = Journal::default();
        let out = self.in_place_steps(
            user,
            &mut prims,
            point_prims,
            entry_kind,
            undoes,
            cascade,
            note,
            &mut j,
        );
        #[cfg(test)]
        COUNTS.with(|c| {
            let mut c = c.borrow_mut();
            match &out {
                Ok(Some(_)) => c[0] += 1,
                Ok(None) => c[1] += 1,
                Err(_) => c[2] += 1,
            }
        });
        match out {
            Ok(Some(applied)) => {
                let linked = j.linked(&applied.objects, &self.line, self.index.as_deref());
                self.places_changed(&applied.objects, linked);
                if let Some(kept) = &mut self.unit {
                    kept.replaced
                        .push((self.current.clone(), crate::Kept::Journal(j)));
                }
                Ok(Some(applied))
            }
            other => {
                if j.sides {
                    self.sides = None;
                }
                revert(
                    &mut self.objects,
                    &mut self.line,
                    &mut self.index,
                    &mut self.spatial,
                    j,
                );
                other
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn in_place_steps(
        &mut self,
        user: &str,
        prims: &mut Vec<Command>,
        point_prims: Vec<Command>,
        entry_kind: &str,
        undoes: Option<i64>,
        cascade: bool,
        note: Option<String>,
        j: &mut Journal,
    ) -> Result<Option<Applied>, SessionError> {
        self.line_index();
        // The objects, in place; the inverse (in reverse order).
        let (mut inverse, mut changed) = change_objects(&mut self.objects, prims, j)?;
        inverse.reverse();
        let objects_changed = !changed.is_empty();
        for p in &point_prims {
            changed.extend(p.points_changed());
        }
        for (kind, id) in &changed {
            if *kind == Kind::Report
                && let Some(o) = self.objects.get(&(*kind, id.clone()))
            {
                crate::reports::check_value(id, &o.value.value())?;
            }
            if *kind == Kind::Annotation
                && let Some(o) = self.objects.get(&(*kind, id.clone()))
            {
                crate::annotations::check_value(id, &o.value.value())?;
            }
        }
        let change = if objects_changed {
            let mut parts = Parts {
                objects: &self.objects,
                line: &mut self.line,
                index: &mut self.index,
                sides: Some(&mut self.sides),
                spatial: &self.spatial,
                validated: true,
            };
            match update_line(&mut parts, &changed, spatial::places_checked(entry_kind), j)? {
                Some(c) => Some(c),
                None => return Ok(None),
            }
        } else {
            None
        };
        // Annotations attached to what the command deleted go with it.
        if cascade && objects_changed {
            let gone = orphans(&self.objects, &self.line);
            for id in gone {
                let key = (Kind::Annotation, id.clone());
                if let Some(old) = self.objects.remove(&key) {
                    inverse.insert(
                        0,
                        Command::Put {
                            kind: Kind::Annotation,
                            id: id.clone(),
                            value: old.value.value(),
                            ord: Some(old.ord),
                        },
                    );
                    j.objects.push((key.clone(), Some(old)));
                    prims.push(Command::Delete {
                        kind: Kind::Annotation,
                        id: id.clone(),
                        confirm: false,
                    });
                    changed.push(key);
                }
            }
        }
        changed.sort();
        changed.dedup();
        let index = self.index.as_ref().expect("made above");
        let sections: Vec<String> = match &change {
            Some(c) if c.systems => {
                let all: BTreeSet<&String> = self.line.sections.iter().map(|s| &s.id).collect();
                all.into_iter().cloned().collect()
            }
            Some(c) => ohl_line::diff::sections_to_solve_again_local(
                &c.before,
                &self.line,
                index,
                c.sides.as_ref(),
            )
            .into_iter()
            .collect(),
            None => Vec::new(),
        };
        // The index entries that may differ: before and after.
        let mut placed: BTreeSet<(Kind, String)> = change
            .as_ref()
            .map(|c| c.placed.clone())
            .unwrap_or_default();
        placed.extend(
            changed
                .iter()
                .filter(|(k, _)| of_kind(*k).is_some())
                .cloned(),
        );
        let mut old_entries: Spatial = BTreeMap::new();
        let mut new_entries: Spatial = BTreeMap::new();
        for (kind, id) in &placed {
            if let Some(e) = self.spatial.get(&(*kind, id.clone())) {
                old_entries.insert((*kind, id.clone()), *e);
            }
            if let Some(e) = spatial::entry_of(&self.line, index, &self.grid, *kind, id) {
                new_entries.insert((*kind, id.clone()), e);
            }
        }
        // Edit rights.
        let objects_only: Vec<(Kind, String)> = changed
            .iter()
            .filter(|(k, _)| !matches!(k, Kind::PointCloud | Kind::Surface))
            .cloned()
            .collect();
        let points = change.as_ref().map(|c| {
            let mut before = BTreeMap::new();
            for (of, id, item) in &c.before {
                if let (Of::AlignmentPoint, Some(Item::AlignmentPoint(p))) = (of, item) {
                    before.insert(id.clone(), p.clone());
                }
            }
            let after: BTreeMap<String, ohl_line::AlignmentPoint> = before
                .keys()
                .chain(
                    changed
                        .iter()
                        .filter(|(k, _)| *k == Kind::AlignmentPoint)
                        .map(|(_, id)| id),
                )
                .filter_map(|id| Some((id.clone(), index.alignment_point(&self.line, id)?.clone())))
                .collect();
            (before, after)
        });
        self.check_edit(
            user,
            &objects_only,
            &old_entries,
            &new_entries,
            points.as_ref().map(|(a, b)| (a, b)),
        )?;
        for p in &point_prims {
            // A survey has no area of its own yet: edit rights limited to
            // kinds, objects or an area do not reach it.
            if matches!(p, Command::ChangeSurvey { .. }) {
                self.require_unrestricted(user)?;
            }
            if let Command::ChangePoints { cloud, points } = p {
                let key = (Kind::PointCloud, cloud.clone());
                let area: Spatial = self
                    .conn
                    .points_entry(&self.grid, cloud, points)
                    .map(|e| (key.clone(), e))
                    .into_iter()
                    .collect();
                self.check_edit(user, &[key], &area, &area, None)?;
            }
        }
        let (seq, points_changed) = self.persist(
            user,
            entry_kind,
            undoes,
            note,
            point_prims,
            std::mem::take(prims),
            inverse,
            &changed,
            &self.objects,
            &sections,
            &old_entries,
            &new_entries,
        )?;
        // The index entries kept in memory.
        for key in &placed {
            let new = new_entries.get(key).copied();
            let old = self.spatial.get(key).copied();
            if new != old {
                j.spatial.push((key.clone(), old));
                match new {
                    Some(e) => self.spatial.insert(key.clone(), e),
                    None => self.spatial.remove(key),
                };
            }
        }
        Ok(Some(Applied {
            seq,
            objects: changed,
            sections,
            points: points_changed,
            notice: None,
            whole: false,
        }))
    }
}

/// Whether changes of the objects `changed` (one put or deleted twice
/// counted twice) can be brought into `line` in place.
fn suit_in_place<'a>(line: &Line, changed: impl Iterator<Item = (Kind, &'a str)>) -> bool {
    let mut line_objects = 0;
    for (kind, id) in changed {
        // A route library entry (C3's question 16): the line's route
        // library sets are made again with the line, the whole way.
        if kind == Kind::Meta || (kind == Kind::Library && crate::country::is_route_entry_id(id)) {
            return false;
        }
        if of_kind(kind).is_some() {
            line_objects += 1;
        }
    }
    let size: usize = ohl_line::index::Of::ALL
        .iter()
        .map(|&of| ohl_line::index::count(line, of))
        .sum();
    line_objects <= WHOLE_ABOVE + size / 8
}

/// The line, reference index and index entries of `objects`, made from
/// those of another line of the project (`like`: its objects, line, index
/// and entries): copied, then what differs brought in as a command's
/// changes are. The same as made of every object ([`crate::line_of`],
/// [`spatial::entries`]; tested), at the cost of a copy. `None`: they
/// differ in what only the whole way reads right, or by too much.
pub(crate) fn line_like(
    objects: &Objects,
    like: (&Objects, &Line, Option<&Arc<LineIndex>>, &Spatial),
    grid: &ohl_core::grid::Grid,
) -> Option<(Line, Arc<LineIndex>, Spatial)> {
    let (its_objects, its_line, its_index, its_spatial) = like;
    // What differs, and how it was there (both lists by kind and id).
    let mut j = Journal::default();
    let mut theirs = its_objects.iter().peekable();
    for (key, o) in objects {
        while let Some((k, was)) = theirs.next_if(|(k, _)| *k < key) {
            j.objects.push((k.clone(), Some(was.clone())));
        }
        let was = theirs.next_if(|(k, _)| *k == key).map(|(_, was)| was);
        if was.is_none_or(|w| w.ord != o.ord || !crate::Json::same(&w.value, &o.value)) {
            j.objects.push((key.clone(), was.cloned()));
        }
    }
    j.objects
        .extend(theirs.map(|(k, was)| (k.clone(), Some(was.clone()))));
    let changed: Vec<(Kind, String)> = j.objects.iter().map(|(k, _)| k.clone()).collect();
    // (More: looking each up in the journal would cost more than reading
    // the line again.)
    if changed.len() > WHOLE_ABOVE
        || changed.iter().any(|(k, _)| *k == Kind::Route) && crate::has_route_entries(objects)
        || !suit_in_place(its_line, changed.iter().map(|(k, id)| (*k, id.as_str())))
    {
        return None;
    }
    let mut line = its_line.clone();
    let mut index = Some(match its_index {
        Some(i) => Arc::clone(i),
        None => Arc::new(LineIndex::of(its_line)),
    });
    let mut entries = its_spatial.clone();
    let mut parts = Parts {
        objects,
        line: &mut line,
        index: &mut index,
        sides: None,
        spatial: its_spatial,
        validated: true,
    };
    // (Refused: the whole way says why.)
    let change = update_line(&mut parts, &changed, false, &mut j).ok()??;
    let index = index.expect("made above");
    let line_objects = changed.into_iter().filter(|(k, _)| of_kind(*k).is_some());
    for key in change.placed.into_iter().chain(line_objects) {
        match spatial::entry_of(&line, &index, grid, key.0, &key.1) {
            Some(e) => entries.insert(key, e),
            None => entries.remove(&key),
        };
    }
    Some((line, index, entries))
}

/// The parts of a project line [`update_line`] brings up to date with its
/// objects.
pub(crate) struct Parts<'a> {
    /// Its objects, as they are now.
    pub(crate) objects: &'a Objects,
    pub(crate) line: &'a mut Line,
    pub(crate) index: &'a mut Option<Arc<LineIndex>>,
    /// The wind sides kept (`None`: not kept, none made).
    pub(crate) sides: Option<&'a mut Option<ohl_line::solve::Sides>>,
    /// Its index entries, as they were.
    pub(crate) spatial: &'a Spatial,
    /// Whether the line is validated (locally).
    pub(crate) validated: bool,
}

/// Makes the line's objects changed (`changed`) again from their rows,
/// in place, and validates the line locally. `Ok(None)`: not possible
/// in place (see the module's notes). Everything changed is in `j`.
/// `check_places`: what lands where nothing can be is refused
/// ([`spatial::check_places`]).
fn update_line(
    p: &mut Parts<'_>,
    changed: &[(Kind, String)],
    check_places: bool,
    j: &mut Journal,
) -> Result<Option<LineChange>, SessionError> {
    if p.index.is_none() {
        *p.index = Some(Arc::new(LineIndex::of(p.line)));
    }
    // The line's objects changed, read in the order the line is read
    // (kind, place): the first that does not read is the one said.
    let mut keys: Vec<(Kind, i64, String)> = Vec::new();
    let mut gone: Vec<(Of, String)> = Vec::new();
    for (kind, id) in changed {
        let Some(of) = of_kind(*kind) else { continue };
        match p.objects.get(&(*kind, id.clone())) {
            Some(o) => keys.push((*kind, o.ord, id.clone())),
            None => gone.push((of, id.clone())),
        }
    }
    keys.sort();
    keys.dedup();
    gone.sort();
    gone.dedup();
    let mut new: BTreeMap<(Of, String), Item> = BTreeMap::new();
    for (kind, _, id) in &keys {
        let of = of_kind(*kind).expect("a line object");
        let o = &p.objects[&(*kind, id.clone())];
        let item =
            parse(of, &o.value).map_err(|e| refused(format!("{} {id}: {e}", kind.as_str())))?;
        new.insert((of, id.clone()), item);
    }
    // The settings kept as objects (session schema 7) read, in the
    // order the whole way reads them (after the line's objects: by
    // kind and place).
    let mut settings: Vec<(Kind, i64, String)> = changed
        .iter()
        .filter(|(k, _)| crate::setting_objects::is_setting(*k))
        .filter_map(|(k, id)| Some((*k, p.objects.get(&(*k, id.clone()))?.ord, id.clone())))
        .collect();
    settings.sort();
    settings.dedup();
    for (kind, _, id) in &settings {
        crate::setting_objects::parse_check(*kind, &p.objects[&(*kind, id.clone())].value)
            .map_err(|e| refused(format!("{} {id}: {e}", kind.as_str())))?;
    }
    let mut setting_kinds: Vec<Kind> = changed
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| crate::setting_objects::is_setting(*k))
        .collect();
    setting_kinds.sort();
    setting_kinds.dedup();
    // Ids inside the JSON must match the object ids (in the order the
    // whole way checks them: by kind and id).
    let mut by_key: Vec<&(Kind, String)> = changed.iter().collect();
    by_key.sort();
    by_key.dedup();
    for (kind, id) in by_key {
        if let Some(o) = p.objects.get(&(*kind, id.clone()))
            && !crate::id_matches_json(*kind, id, &o.value)
        {
            return Err(refused(format!(
                "{} {id}: its \"id\" field differs",
                kind.as_str()
            )));
        }
    }
    // What only the whole path reads right: forms of older files,
    // circuit names given circuits when the line is read.
    for item in new.values() {
        let whole = match item {
            Item::Route(r) => r.is_legacy(),
            Item::Alignment(a) => a.legacy.is_some(),
            Item::Structure(s) => !s.load_cases.is_empty() || s.no_load_cases,
            Item::Section(s) => {
                !s.circuit_name.is_empty()
                    && !p.line.circuits.iter().any(|c| c.name == s.circuit_name)
            }
            _ => false,
        };
        if whole {
            return Ok(None);
        }
    }
    // A line with circuits given when it was read (one per name on its
    // sections, in the order the names first come: files of before
    // circuits were objects) keeps them only while the names are on
    // its sections: a section added, deleted, put in another place or
    // given another circuit name has them worked out again below, and
    // where they come out otherwise it goes the whole way. One whose name
    // and place stay (a wind factor, a tension, its ends) leaves them
    // as they were.
    let index = p.index.as_ref().expect("made above");
    let renamed = |id: &str, now: Option<&Item>| -> bool {
        let was = index.get(p.line, Of::Section, id);
        let name = |x: Option<&Item>| match x {
            Some(Item::Section(s)) => Some(s.circuit_name.clone()),
            _ => None,
        };
        let (a, b) = (name(was.as_ref()), name(now));
        // (Not in the journal: its object unchanged, made again for a
        // spacer's clamp.)
        let placed_again = match j
            .objects
            .iter()
            .find(|(k, _)| k.0 == Kind::Section && k.1 == id)
        {
            None => false,
            Some((_, None)) => true,
            Some((_, Some(o))) => p
                .objects
                .get(&(Kind::Section, id.to_owned()))
                .is_none_or(|n| n.ord != o.ord),
        };
        a.is_none() || b.is_none() || a != b || placed_again
    };
    let sections_named_again = new
        .iter()
        .filter(|((of, _), _)| *of == Of::Section)
        .any(|((_, id), item)| renamed(id, Some(item)))
        || gone.iter().any(|(of, _)| *of == Of::Section);
    // (Stored: in the row of files of before, or as objects.)
    let given_when_read = sections_named_again && {
        let row = crate::meta_of(p.objects)
            .map_err(refused)?
            .map_or(0, |m| m.circuits.len());
        let objects = (p.objects.range((Kind::Circuit, String::new())..))
            .take_while(|((k, _), _)| *k == Kind::Circuit)
            .count();
        row + objects != p.line.circuits.len()
    };
    // Structure groups read by the whole way from load case sets of
    // before 2026-11-15 still stored: a change of the groups goes there.
    if setting_kinds.contains(&Kind::StructureGroup)
        && crate::setting_objects::old_case_sets_stored(p.objects)
    {
        return Ok(None);
    }
    // The structures' strings placed (in the line's order).
    for (kind, _, id) in &keys {
        if *kind != Kind::Structure {
            continue;
        }
        if let Some(Item::Structure(s)) = new.get_mut(&(Of::Structure, id.clone())) {
            s.take_string_geometry();
            s.place_wires()
                .map_err(|m| refused(ohl_line::LineError::Invalid(m).to_string()))?;
        }
    }
    // The sections a spacer changed ends on are made again (their bare
    // end points get a clamp: `Line::clamp_spacer_ends`).
    let index = p.index.as_ref().expect("made above");
    let mut again: BTreeSet<String> = BTreeSet::new();
    for (of, id) in new.keys().chain(gone.iter()) {
        if *of != Of::Spacer {
            continue;
        }
        let old = index.get(p.line, Of::Spacer, id);
        for item in [old.as_ref(), new.get(&(Of::Spacer, id.clone()))]
            .into_iter()
            .flatten()
        {
            if let Item::Spacer(s) = item {
                again.insert(s.a.section.clone());
                again.insert(s.b.section.clone());
            }
        }
    }
    for id in &again {
        let key = (Of::Section, id.clone());
        if new.contains_key(&key) || gone.contains(&key) {
            continue;
        }
        if let Some(o) = p.objects.get(&(Kind::Section, id.clone())) {
            // Read before: it reads.
            let Ok(item) = parse(Of::Section, &o.value) else {
                return Ok(None);
            };
            new.insert(key, item);
        }
    }
    // Every line object made again: changed, added, deleted.
    let mut made: Vec<(Of, String)> = new.keys().cloned().collect();
    made.extend(gone.iter().cloned());
    made.extend(
        again
            .iter()
            .filter(|id| index.position(Of::Section, id).is_some())
            .map(|id| (Of::Section, id.clone())),
    );
    made.sort();
    made.dedup();
    // As they were.
    let before: Vec<(Of, String, Was)> = made
        .iter()
        .map(|(of, id)| {
            let at = index.position(*of, id);
            (
                *of,
                id.clone(),
                at.and_then(|k| index.get(p.line, *of, id).map(|x| (x, k))),
            )
        })
        .collect();
    let routes = made
        .iter()
        .any(|(of, _)| matches!(of, Of::Route | Of::Alignment | Of::AlignmentPoint));
    // The sections whose ends may move (their wind side worked out
    // again): changed, or through a structure changed.
    let mut moved: BTreeSet<String> = BTreeSet::new();
    let moved_by = |moved: &mut BTreeSet<String>, index: &LineIndex| {
        for (of, id) in &made {
            match of {
                Of::Section => {
                    moved.insert(id.clone());
                }
                Of::Structure => {
                    moved.extend(index.referrers_of(Of::Structure, id, Of::Section).cloned())
                }
                _ => {}
            }
        }
    };
    moved_by(&mut moved, index);
    // (A section's side is that of the alignment its spans are
    // measured on, roadmap O35: a structure or section changed may
    // turn sections far from it.)
    if (routes || !moved.is_empty())
        && let Some(kept) = &mut p.sides
        && kept.is_none()
    {
        **kept = Some(ohl_line::solve::Sides::of(p.line));
    }
    let mut scope = Scope::of_change(p.line, index, &made);
    let mut placed = placed_by(p.line, index, &made);
    j.items.extend(before.iter().cloned());
    // Into the line: first everything but the sections, then the
    // sections (their spacers' clamps read from the line).
    let mut shared = p.index.take().expect("made above");
    let index = Arc::make_mut(&mut shared);
    let line = &mut *p.line;
    let objects = p.objects;
    let ord_of = |of: Of, id: &str| objects[&(kind_of(of), id.to_owned())].ord;
    for pass in [false, true] {
        let ours = |of: Of| (of == Of::Section) == pass;
        // Those whose place changes (or that come or go) are taken out
        // first: the others stay in their order.
        let mut placing: Vec<(Of, String, Item)> = Vec::new();
        for (of, id, was) in &before {
            if !ours(*of) {
                continue;
            }
            let key = (*of, id.clone());
            let Some(mut item) = new.remove(&key) else {
                index.remove(line, *of, id);
                continue;
            };
            if let Item::Section(s) = &mut item {
                clamp_spacer_ends(index, line, s);
            }
            let same_place = was.is_some()
                && j.objects
                    .iter()
                    .find(|(k, _)| k.0 == kind_of(*of) && k.1 == *id)
                    .and_then(|(_, o)| o.as_ref())
                    .is_none_or(|o| o.ord == ord_of(*of, id));
            if same_place {
                index.replace(line, item);
            } else {
                index.remove(line, *of, id);
                placing.push((*of, id.clone(), item));
            }
        }
        for (of, id, item) in placing {
            let ord = ord_of(of, &id);
            let n = ohl_line::index::count(line, of);
            let at = partition(n, |k| {
                let other = item_id(line, of, k);
                (ord_of(of, other), other) < (ord, id.as_str())
            });
            index.insert(line, item, at);
        }
    }
    // The systems, circuits and structure groups kept as objects made
    // again from their objects (session schema 7), as the whole way
    // reads them: the circuits named on sections and on no circuit
    // given one ([`Line::adopt_circuits`]).
    let kept_lists = |kind: Kind, line: &mut Line, j: &mut Journal| -> Result<(), SessionError> {
        match kind {
            Kind::System => {
                j.systems.get_or_insert_with(|| line.systems.clone());
            }
            Kind::Circuit => {
                j.circuits.get_or_insert_with(|| line.circuits.clone());
            }
            Kind::StructureGroup => {
                j.groups
                    .get_or_insert_with(|| line.structure_groups.clone());
            }
            _ => return Ok(()),
        }
        crate::setting_objects::read_into(objects, kind, line).map_err(refused)?;
        if kind == Kind::Circuit {
            line.adopt_circuits();
        }
        Ok(())
    };
    for kind in &setting_kinds {
        kept_lists(*kind, line, j)?;
    }
    let circuits_otherwise = given_when_read && !setting_kinds.contains(&Kind::Circuit) && {
        let was = line.circuits.clone();
        kept_lists(Kind::Circuit, line, j)?;
        line.circuits != was
    };
    // As the whole way: every section when the systems differ (an
    // object put again in another form changes none).
    let systems_changed = j.systems.as_ref().is_some_and(|was| *was != line.systems);
    // The circuit starts: those a section's point (once each).
    if made.iter().any(|(of, _)| *of == Of::Section) || setting_kinds.contains(&Kind::CircuitStart)
    {
        let stored = crate::setting_objects::stored_starts(objects).map_err(refused)?;
        let mut seen: Vec<&SectionPoint> = Vec::new();
        let mut starts = Vec::new();
        for p in &stored {
            let keep = !seen.contains(&p)
                && index
                    .at_point(&p.structure, p.set, Of::Section)
                    .next()
                    .is_some();
            seen.push(p);
            if keep {
                starts.push(p.clone());
            }
        }
        if starts != line.circuit_starts {
            j.starts = Some(std::mem::replace(&mut line.circuit_starts, starts));
        }
    }
    scope.merge(Scope::of_change(line, index, &made));
    placed.extend(placed_by(line, index, &made));
    let checked = match p.validated {
        true => line.validate_local(index, &scope),
        false => Ok(()),
    };
    // The checks of the whole validation reading the settings changed
    // (session schema 7), in its order: the groups, the systems with
    // every conductor path's phase, the circuits. The line was valid
    // before, so the first of these failing is the whole way's first
    // problem — unless a check of the objects failed too: then only the
    // whole way knows which comes first, and it is taken.
    let has = |k: Kind| p.validated && setting_kinds.contains(&k);
    let mut problems: Vec<ohl_line::LineError> = Vec::new();
    if has(Kind::StructureGroup)
        && let Some(p) = line.groups_problem()
    {
        problems.push(ohl_line::LineError::Invalid(p));
    }
    if has(Kind::System)
        && let Err(e) = line.section_phases()
    {
        problems.push(e);
    }
    if (has(Kind::Circuit) || has(Kind::System))
        && let Err(e) = line.validate_circuits()
    {
        problems.push(ohl_line::LineError::Invalid(e));
    }
    moved_by(&mut moved, index);
    *p.index = Some(shared);
    if circuits_otherwise || checked.is_err() && !problems.is_empty() {
        return Ok(None);
    }
    checked.map_err(|e| refused(e.to_string()))?;
    if let Some(e) = problems.into_iter().next() {
        return Err(refused(e.to_string()));
    }
    // (Before the sides are worked out: they take the spans' lengths.)
    if check_places {
        let index = p.index.as_ref().expect("put back above");
        for key in &placed {
            if let Some(b) = spatial::bounds_of(p.line, index, key.0, &key.1) {
                spatial::check_places([(key, &b)], |k| p.spatial.get(k).map(|e| e.bounds))?;
            }
        }
    }
    // The wind sides kept (when kept): those that may turn worked out.
    let mut sides = None;
    if let Some(Some(kept)) = p.sides.as_deref_mut() {
        j.sides = true;
        let index = p.index.as_ref().expect("put back above");
        // (The route views made again only where the edit can change
        // the structures they hold: roadmap O35; O17, C1's question 1.)
        let turned = kept.update(
            p.line,
            index,
            &moved,
            before
                .iter()
                .map(|(of, id, x)| (*of, id.as_str(), x.as_ref().map(|(o, k)| (o, *k)))),
        );
        sides = Some(turned);
    }
    Ok(Some(LineChange {
        before: before
            .into_iter()
            .map(|(of, id, x)| (of, id, x.map(|x| x.0)))
            .collect(),
        sides,
        placed,
        systems: systems_changed,
    }))
}

/// Gives the bare span points of `s` that spacers of `line` end on a clamp
/// of no weight (as [`Line::clamp_spacer_ends`] does for the whole line).
fn clamp_spacer_ends(index: &LineIndex, line: &Line, s: &mut ohl_line::Section) {
    let mut spacers: Vec<usize> = index
        .referrers_of(Of::Section, &s.id, Of::Spacer)
        .filter_map(|id| index.position(Of::Spacer, id))
        .collect();
    spacers.sort_unstable();
    for k in spacers {
        let x = &line.spacers[k];
        for end in [&x.a, &x.b] {
            if end.section != s.id {
                continue;
            }
            if let Some(p) = s.span_points.iter_mut().find(|p| p.label == end.point)
                && p.object.is_none()
            {
                p.object = Some(ohl_line::LineObject::clamp(0.0));
            }
        }
    }
}

/// The id of the object of kind `of` at place `k`.
fn item_id(line: &Line, of: Of, k: usize) -> &str {
    match of {
        Of::Route => &line.routes[k].id,
        Of::Alignment => &line.alignments[k].id,
        Of::AlignmentPoint => &line.alignment_points[k].id,
        Of::Structure => &line.structures[k].id,
        Of::Section => &line.sections[k].id,
        Of::Jumper => &line.jumpers[k].id,
        Of::Spacer => &line.spacers[k].id,
    }
}

/// The first of `0..n` for which `before` is false (it is true, then
/// false).
fn partition(n: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if before(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The objects of `line` whose plan bounds (index entries) may change when
/// the objects `made` change: those, the sections through a structure
/// among them, the jumpers ending or clamped at one, the jumpers and
/// spacers on those sections (all those on a section with a span point by
/// station, when the routes or a structure change), the jumpers tapping
/// those jumpers, the alignments through a point among them and the
/// routes of those alignments. Called on the line before and after.
fn placed_by(line: &Line, index: &LineIndex, made: &[(Of, String)]) -> BTreeSet<(Kind, String)> {
    use ohl_line::index::Target;
    let mut out: BTreeSet<(Kind, String)> = BTreeSet::new();
    let mut sections: BTreeSet<String> = BTreeSet::new();
    let mut jumpers: Vec<String> = Vec::new();
    let mut alignments: BTreeSet<String> = BTreeSet::new();
    let mut geometry = false;
    for (of, id) in made {
        out.insert((kind_of(*of), id.clone()));
        match of {
            Of::Structure => {
                geometry = true;
                for (k, r) in index.referrers(&Target::Object(Of::Structure, id.clone())) {
                    match k {
                        Of::Section => {
                            sections.insert(r.clone());
                        }
                        Of::Jumper => jumpers.push(r.clone()),
                        _ => {}
                    }
                }
            }
            Of::Section => {
                sections.insert(id.clone());
            }
            Of::Jumper => jumpers.push(id.clone()),
            Of::AlignmentPoint => {
                geometry = true;
                alignments.extend(
                    index
                        .referrers_of(Of::AlignmentPoint, id, Of::Alignment)
                        .cloned(),
                );
            }
            Of::Alignment => {
                geometry = true;
                alignments.insert(id.clone());
            }
            Of::Route => geometry = true,
            Of::Spacer => {}
        }
    }
    if geometry {
        sections.extend(index.station_sections().iter().cloned());
    }
    for s in &sections {
        out.insert((Kind::Section, s.clone()));
        jumpers.extend(index.referrers_of(Of::Section, s, Of::Jumper).cloned());
        for x in index.referrers_of(Of::Section, s, Of::Spacer) {
            out.insert((Kind::Spacer, x.clone()));
        }
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    while let Some(x) = jumpers.pop() {
        if !seen.insert(x.clone()) {
            continue;
        }
        out.insert((Kind::Jumper, x.clone()));
        jumpers.extend(index.referrers_of(Of::Jumper, &x, Of::Jumper).cloned());
    }
    for a in alignments {
        out.insert((Kind::Alignment, a.clone()));
        if let Some(k) = index.position(Of::Alignment, &a) {
            out.insert((Kind::Route, line.alignments[k].route.clone()));
        }
    }
    out
}
