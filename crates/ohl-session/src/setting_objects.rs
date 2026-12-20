// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The settings rows as objects (roadmap O17, the one country-wide model's
//! C3, part 2; C1's question 3): the line's systems, circuits, structure
//! groups and circuit starts kept **one object per item** ([`Kind::System`],
//! [`Kind::Circuit`], [`Kind::StructureGroup`], [`Kind::CircuitStart`])
//! instead of one settings row each (`meta` `systems`, `circuits`,
//! `structure_groups`, `circuit_starts`). A change of one circuit is then
//! a change of one object: applied in place ([`crate::in_place`]), merged,
//! undone and kept in the history by itself — before, the row of every
//! circuit went the whole way (1.1 s held at 12 000 pylons, 13.5 s at
//! 50 000).
//!
//! - **Ids**: a system's and a circuit's own id; a structure group
//!   `group/NAME`, a load case's own list `case/CASE`; a circuit start
//!   `SET@STRUCTURE`. An item without one (an empty id or name) keeps its
//!   list as a row: such a list is refused by the validation anyway.
//! - **Reading**: each list is its row's items (projects written before)
//!   followed by its objects in their order ([`append`]); the line is the
//!   same as before.
//! - **Writing**: a new project, an import and an upgrade write objects
//!   ([`objects_of_line`]). A command putting a row (older clients, an
//!   undo of an older command, [`crate::line_settings_change`]) is
//!   turned into the puts and deletes of the
//!   objects that differ, the row deleted ([`Session::setting_objects`]);
//!   a command putting an object of a list still kept as a row turns the
//!   row into objects first. Nothing else changes: the line, the
//!   refusals and the results are those of the rows (tested).

use std::collections::BTreeMap;

use ohl_line::Line;
use serde_json::Value;

use crate::{Command, Kind, Object, Session};

#[cfg(test)]
thread_local! {
    /// The settings written as rows and rows put as they are (tests: the
    /// projects of before session schema 7).
    pub(crate) static AS_ROWS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the settings are written as rows (tests).
fn as_rows() -> bool {
    #[cfg(test)]
    {
        AS_ROWS.with(|c| c.get())
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// The kinds kept as objects and the settings row each replaces.
pub(crate) const SETTING_KINDS: [(Kind, &str); 4] = [
    (Kind::System, "systems"),
    (Kind::Circuit, "circuits"),
    (Kind::StructureGroup, "structure_groups"),
    (Kind::CircuitStart, "circuit_starts"),
];

/// Whether `kind` is one of the settings kept as objects.
pub(crate) fn is_setting(kind: Kind) -> bool {
    SETTING_KINDS.iter().any(|(k, _)| *k == kind)
}

/// The settings row `kind` replaces.
pub(crate) fn row_of(kind: Kind) -> Option<&'static str> {
    SETTING_KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, r)| *r)
}

/// The kind kept as objects of settings row `row`.
fn kind_of_row(row: &str) -> Option<Kind> {
    SETTING_KINDS
        .iter()
        .find(|(_, r)| *r == row)
        .map(|(k, _)| *k)
}

/// The id of item `v` of a settings kind (none: it has none).
pub(crate) fn item_id(kind: Kind, v: &Value) -> Option<String> {
    let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("");
    let id = match kind {
        Kind::System | Kind::Circuit => text("id").to_owned(),
        Kind::StructureGroup => match v.get("load_case").and_then(Value::as_str) {
            Some(case) if !case.trim().is_empty() => format!("case/{case}"),
            Some(_) => return None,
            None if text("name").trim().is_empty() => return None,
            None => format!("group/{}", text("name")),
        },
        Kind::CircuitStart => {
            let set = v.get("set").and_then(Value::as_u64)?;
            format!("{set}@{}", text("structure"))
        }
        _ => return None,
    };
    (!id.trim().is_empty()).then_some(id)
}

/// The items of a settings row's list with their ids, in order (none: an
/// item without an id, or an id given twice — the list stays a row; the
/// circuit starts' repeats left out, as the line reads them).
fn items(kind: Kind, list: &Value) -> Option<Vec<(String, Value)>> {
    let mut out: Vec<(String, Value)> = Vec::new();
    for v in list.as_array()? {
        let id = item_id(kind, v)?;
        if out.iter().any(|(x, _)| *x == id) {
            if kind == Kind::CircuitStart {
                continue;
            }
            return None;
        }
        out.push((id, v.clone()));
    }
    Some(out)
}

/// The list of settings row `row` as stored in `objects` (none: no row, or
/// an empty list).
fn stored_row(objects: &BTreeMap<(Kind, String), Object>, row: &str) -> Option<Value> {
    let list = objects
        .get(&(Kind::Meta, row.to_owned()))?
        .value
        .get(row)?
        .clone();
    (list.as_array().is_some_and(|a| !a.is_empty())).then_some(list)
}

/// The objects of kind `kind` in `objects`, in their order (ord, then id).
pub(crate) fn objects_in_order(
    objects: &BTreeMap<(Kind, String), Object>,
    kind: Kind,
) -> Vec<(&String, &Object)> {
    let mut v: Vec<(&String, &Object)> = objects
        .range((kind, String::new())..)
        .take_while(|((k, _), _)| *k == kind)
        .map(|((_, id), o)| (id, o))
        .collect();
    v.sort_by_key(|(_, o)| o.ord);
    v
}

/// Item `v` of a settings kind read into the line's list `line` (the
/// line as [`crate::stored_line_of`] reads it: after the row's items).
pub(crate) fn append(line: &mut Line, kind: Kind, v: Value) -> Result<(), serde_json::Error> {
    match kind {
        Kind::System => line.systems.push(serde_json::from_value(v)?),
        Kind::Circuit => line.circuits.push(serde_json::from_value(v)?),
        Kind::StructureGroup => line.structure_groups.push(serde_json::from_value(v)?),
        Kind::CircuitStart => line.circuit_starts.push(serde_json::from_value(v)?),
        _ => {}
    }
    Ok(())
}

/// The settings of `line` kept as objects: (kind, id, value), in order.
/// `None`: a list with an item without an id (or one given twice) — then
/// the line keeps its rows ([`crate::objects_of`]).
pub(crate) fn objects_of_line(line: &Line) -> Option<Vec<(Kind, String, Value)>> {
    if as_rows() {
        return None;
    }
    let mut out = Vec::new();
    for (kind, _) in SETTING_KINDS {
        let list = match kind {
            Kind::System => crate::json(&line.systems),
            Kind::Circuit => crate::json(&line.circuits),
            Kind::StructureGroup => crate::json(&line.structure_groups),
            _ => crate::json(&line.circuit_starts),
        };
        out.extend(items(kind, &list)?.into_iter().map(|(id, v)| (kind, id, v)));
    }
    Some(out)
}

/// One kind's list as the command goes ([`Session::setting_objects`]).
struct Kept {
    /// The row still holds the list (not yet turned into objects).
    row: Option<Vec<(String, Value)>>,
    /// The row is there (maybe with an empty list).
    stored: bool,
    /// The objects: id → (place, value).
    objects: BTreeMap<String, (i64, Value)>,
}

impl Session {
    /// `prims` with the settings rows of [`SETTING_KINDS`] put as objects
    /// (see the module's notes): a row put becomes the puts (each in its
    /// place) and deletes of the objects that differ and the row's
    /// delete; an object of a list still kept as a row turns the row into
    /// objects first. A row whose list has an item without an id is left
    /// as it is (the validation refuses it). `user`: a user's command;
    /// otherwise (an undo, a redo, a rollback) a row put on a list without
    /// objects stays a row (the undo of the turn into objects puts the row
    /// back as it was).
    pub(crate) fn setting_objects(&self, prims: Vec<Command>, user: bool) -> Vec<Command> {
        let touches = prims.iter().any(|c| match c {
            Command::Put { kind, id, .. } | Command::Delete { kind, id, .. } => {
                is_setting(*kind) || (*kind == Kind::Meta && kind_of_row(id).is_some())
            }
            _ => false,
        });
        if !touches || as_rows() {
            return prims;
        }
        let mut lists: BTreeMap<Kind, Kept> = BTreeMap::new();
        let objects = &self.objects;
        fn kept<'a>(
            lists: &'a mut BTreeMap<Kind, Kept>,
            objects: &BTreeMap<(Kind, String), Object>,
            kind: Kind,
        ) -> &'a mut Kept {
            lists.entry(kind).or_insert_with(|| {
                let row = row_of(kind)
                    .and_then(|r| stored_row(objects, r))
                    .and_then(|list| items(kind, &list));
                Kept {
                    row,
                    stored: row_of(kind)
                        .is_some_and(|r| objects.contains_key(&(Kind::Meta, r.to_owned()))),
                    objects: objects_in_order(objects, kind)
                        .into_iter()
                        .map(|(id, o)| (id.clone(), (o.ord, o.value.value())))
                        .collect(),
                }
            })
        }
        // The row turned into objects, each in its place.
        let convert = |k: &mut Kept, kind: Kind, out: &mut Vec<Command>| {
            let Some(row) = k.row.take() else { return };
            k.stored = false;
            out.push(Command::Delete {
                kind: Kind::Meta,
                id: row_of(kind).expect("a settings kind").to_owned(),
                confirm: false,
            });
            // Before the objects already there, as the line reads them.
            let base = k
                .objects
                .values()
                .map(|(o, _)| *o - row.len() as i64)
                .min()
                .unwrap_or(0);
            for (n, (id, v)) in row.into_iter().enumerate() {
                let ord = base + n as i64;
                out.push(Command::Put {
                    kind,
                    id: id.clone(),
                    value: v.clone(),
                    ord: Some(ord),
                });
                k.objects.insert(id, (ord, v));
            }
        };
        let mut out = Vec::with_capacity(prims.len());
        for c in prims {
            match &c {
                Command::Put {
                    kind: Kind::Meta,
                    id,
                    value,
                    ..
                } if kind_of_row(id).is_some() => {
                    let kind = kind_of_row(id).expect("matched");
                    let target = value.get(id.as_str()).and_then(|l| items(kind, l));
                    let k = kept(&mut lists, objects, kind);
                    let target = match target {
                        Some(t) if user || !k.objects.is_empty() => t,
                        t => {
                            // As it is: a row.
                            k.row = t.filter(|t| !t.is_empty());
                            k.stored = true;
                            out.push(c);
                            continue;
                        }
                    };
                    k.row = None;
                    if std::mem::take(&mut k.stored) {
                        out.push(Command::Delete {
                            kind: Kind::Meta,
                            id: id.clone(),
                            confirm: false,
                        });
                    }
                    let gone: Vec<String> = k
                        .objects
                        .keys()
                        .filter(|x| !target.iter().any(|(t, _)| t == *x))
                        .cloned()
                        .collect();
                    for x in gone {
                        k.objects.remove(&x);
                        out.push(Command::Delete {
                            kind,
                            id: x,
                            confirm: false,
                        });
                    }
                    // The places: those of the objects kept when they are
                    // in the list's order and the new ones come after
                    // them; else each item's place in the list.
                    let mut by_place: Vec<(i64, &String)> =
                        k.objects.iter().map(|(x, (o, _))| (*o, x)).collect();
                    by_place.sort();
                    let kept_order = by_place.iter().map(|(_, x)| *x).eq(target
                        .iter()
                        .map(|(x, _)| x)
                        .filter(|x| k.objects.contains_key(*x)));
                    let last_kept = target.iter().rposition(|(x, _)| k.objects.contains_key(x));
                    let first_new = target.iter().position(|(x, _)| !k.objects.contains_key(x));
                    let keep_places = kept_order
                        && match (first_new, last_kept) {
                            (Some(f), Some(l)) => f > l,
                            _ => true,
                        };
                    let mut next = by_place.last().map_or(0, |(o, _)| o + 1);
                    for (n, (x, v)) in target.into_iter().enumerate() {
                        let ord = match k.objects.get(&x) {
                            Some((o, _)) if keep_places => *o,
                            None if keep_places => {
                                next += 1;
                                next - 1
                            }
                            _ => n as i64,
                        };
                        if k.objects.get(&x).is_some_and(|(o, w)| *o == ord && *w == v) {
                            continue;
                        }
                        k.objects.insert(x.clone(), (ord, v.clone()));
                        out.push(Command::Put {
                            kind,
                            id: x,
                            value: v,
                            ord: Some(ord),
                        });
                    }
                }
                Command::Delete {
                    kind: Kind::Meta,
                    id,
                    ..
                } if kind_of_row(id).is_some() => {
                    let k = kept(&mut lists, objects, kind_of_row(id).expect("matched"));
                    k.row = None;
                    k.stored = false;
                    out.push(c);
                }
                Command::Put {
                    kind, id, value, ..
                } if is_setting(*kind) => {
                    let k = kept(&mut lists, objects, *kind);
                    convert(k, *kind, &mut out);
                    let ord = k.objects.get(id).map(|(o, _)| *o).unwrap_or_else(|| {
                        k.objects.values().map(|(o, _)| *o + 1).max().unwrap_or(0)
                    });
                    k.objects.insert(id.clone(), (ord, value.clone()));
                    out.push(c);
                }
                Command::Delete { kind, id, .. } if is_setting(*kind) => {
                    let k = kept(&mut lists, objects, *kind);
                    convert(k, *kind, &mut out);
                    k.objects.remove(id);
                    out.push(c);
                }
                _ => out.push(c),
            }
        }
        if out.is_empty() {
            // Rows put as they are (each list's objects unchanged): one
            // object put again as it is, a change of nothing logged as
            // the row's put was before (never refused as empty).
            for kind in lists.keys() {
                if let Some((id, o)) = objects_in_order(objects, *kind).into_iter().next() {
                    out.push(Command::Put {
                        kind: *kind,
                        id: id.clone(),
                        value: o.value.value(),
                        ord: Some(o.ord),
                    });
                    break;
                }
            }
        }
        out
    }
}

/// Whether item `v` of settings kind `kind` reads (the error the whole
/// reading gives).
pub(crate) fn parse_check(kind: Kind, v: &crate::Json) -> Result<(), serde_json::Error> {
    match kind {
        Kind::System => v.parse::<ohl_line::electrical::System>().map(drop),
        Kind::Circuit => v.parse::<ohl_line::circuits::Circuit>().map(drop),
        Kind::StructureGroup => v.parse::<ohl_line::StructureGroup>().map(drop),
        Kind::CircuitStart => v.parse::<ohl_line::SectionPoint>().map(drop),
        _ => Ok(()),
    }
}

/// `line`'s list of settings kind `kind` made again from `objects` as the
/// line is read: the row's items, then the objects in their order (the
/// circuit starts as stored: [`Line::read_older`] drops those on no
/// section's point after).
pub(crate) fn read_into(
    objects: &BTreeMap<(Kind, String), Object>,
    kind: Kind,
    line: &mut Line,
) -> Result<(), String> {
    let meta = crate::meta_of(objects)?.ok_or("the project has no line")?;
    match kind {
        Kind::System => line.systems = meta.systems,
        Kind::Circuit => line.circuits = meta.circuits,
        Kind::StructureGroup => line.structure_groups = meta.structure_groups,
        Kind::CircuitStart => line.circuit_starts = meta.circuit_starts,
        _ => return Ok(()),
    }
    for (id, o) in objects_in_order(objects, kind) {
        append(line, kind, o.value.value()).map_err(|e| format!("{} {id}: {e}", kind.as_str()))?;
    }
    Ok(())
}

/// Whether the stored line holds load case sets of before 2026-11-15 (the
/// `structure_loads` row's type sets, a structure's own list): read into
/// structure groups by every whole reading ([`Line::adopt_structure_groups`]),
/// so a change of the groups goes the whole way there.
pub(crate) fn old_case_sets_stored(objects: &BTreeMap<(Kind, String), Object>) -> bool {
    let nonempty = |v: Option<&Value>| match v {
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(m)) => !m.is_empty(),
        _ => false,
    };
    if crate::meta_of(objects)
        .ok()
        .flatten()
        .is_none_or(|m| !m.structure_loads.type_load_cases.is_empty())
    {
        return true;
    }
    objects
        .range((Kind::Structure, String::new())..)
        .take_while(|((k, _), _)| *k == Kind::Structure)
        .any(|(_, o)| {
            // (The two fields read alone, the rest skipped.)
            #[derive(serde::Deserialize)]
            struct Cases {
                #[serde(default)]
                load_cases: Option<Value>,
                #[serde(default)]
                no_load_cases: Option<Value>,
            }
            o.value.parse::<Cases>().is_ok_and(|c| {
                nonempty(c.load_cases.as_ref())
                    || c.no_load_cases.as_ref().and_then(Value::as_bool) == Some(true)
            })
        })
}

/// The circuit starts as stored in `objects`: the row's, then the
/// objects in their order.
pub(crate) fn stored_starts(
    objects: &BTreeMap<(Kind, String), Object>,
) -> Result<Vec<ohl_line::SectionPoint>, String> {
    let mut out = crate::meta_of(objects)?
        .map(|m| m.circuit_starts)
        .unwrap_or_default();
    for (id, o) in objects_in_order(objects, Kind::CircuitStart) {
        out.push(
            o.value
                .parse()
                .map_err(|e| format!("{} {id}: {e}", Kind::CircuitStart.as_str()))?,
        );
    }
    Ok(out)
}
