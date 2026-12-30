// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Merging where one side **renumbered**: an id of the common state is
//! another object's on one side (a pylon added in the middle and the ones
//! after it numbered on by one), or both sides gave one object an id of
//! their own.
//!
//! A merge by id would put what the other side changed on T7 onto the pylon
//! called T7 now, another one at another place, without a word (review
//! 2026-12-24, D51). So the objects are told apart first ([`names`]): the
//! same object is the one whose data are the same but for the id, or, for
//! an object with a place, the one standing there. Both sides are then
//! written with the ids of the common state, merged as any merge is, and the
//! merged objects given their new ids ([`merge`]); what refers to an object
//! follows each time.
//!
//! The history does not say it: an entry of the log holds the objects
//! written and deleted, not that one became the other.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;

use crate::versions::{Choices, Conflict, KEPT_BOTH, Side, State, object_key, one_side, same};
use crate::{Json, Kind, placed_files, setting_objects};

type Key = (Kind, String);

/// Old key → new id.
type Ids = BTreeMap<Key, String>;

/// By what an object is told from others of its kind (none: cannot be).
type Told<'a> = &'a dyn Fn(&Value) -> Option<String>;

/// The kinds in the order they are told apart: what an object refers to
/// before the object.
const ORDER: [Kind; 7] = [
    Kind::Route,
    Kind::Structure,
    Kind::AlignmentPoint,
    Kind::Alignment,
    Kind::Section,
    Kind::Jumper,
    Kind::Spacer,
];

/// The ids each side gave objects of the common state.
pub(crate) struct Names {
    ours: Ids,
    theirs: Ids,
}

/// The names under which an object of `kind` holds the ids of others, and
/// of which kind these are.
fn holds(kind: Kind) -> &'static [(&'static str, Kind)] {
    match kind {
        Kind::Section | Kind::AlignmentPoint | Kind::CircuitStart => {
            &[("structure", Kind::Structure)]
        }
        Kind::Jumper => &[
            ("structure", Kind::Structure),
            ("section", Kind::Section),
            ("jumper", Kind::Jumper),
        ],
        Kind::Spacer => &[("section", Kind::Section)],
        Kind::Alignment => &[("route", Kind::Route), ("points", Kind::AlignmentPoint)],
        Kind::Structure => &[("routes", Kind::Route)],
        Kind::StructureGroup => &[
            ("structures", Kind::Structure),
            ("excluded", Kind::Structure),
        ],
        Kind::Annotation => &[
            ("structure", Kind::Structure),
            ("section", Kind::Section),
            ("jumper", Kind::Jumper),
        ],
        _ => &[],
    }
}

/// Every id `value` holds replaced as `ids` says; whether one was.
fn follow(kind: Kind, value: &mut Value, ids: &Ids) -> bool {
    fn walk(v: &mut Value, under: &str, names: &[(&str, Kind)], ids: &Ids) -> bool {
        match v {
            Value::String(s) => {
                let new = (names.iter())
                    .filter(|(n, _)| *n == under)
                    .find_map(|(_, k)| ids.get(&(*k, s.clone())));
                match new {
                    Some(new) => {
                        s.clone_from(new);
                        true
                    }
                    None => false,
                }
            }
            Value::Array(a) => (a.iter_mut()).fold(false, |c, x| walk(x, under, names, ids) | c),
            Value::Object(o) => (o.iter_mut()).fold(false, |c, (k, x)| walk(x, k, names, ids) | c),
            _ => false,
        }
    }
    let names = holds(kind);
    !names.is_empty() && walk(value, "", names, ids)
}

/// `state` with the objects of `ids` under their new ids, all at once (two
/// may change places), and what refers to them following.
fn renamed(state: &State, ids: &Ids) -> State {
    let mut out = State::default();
    for (key, (ord, json)) in &state.objects {
        let mut value = json.value();
        let mut changed = follow(key.0, &mut value, ids);
        let mut id = key.1.clone();
        if let Some(new) = ids.get(key) {
            id.clone_from(new);
            value["id"] = Value::String(new.clone());
            changed = true;
        } else if changed && setting_objects::is_setting(key.0) {
            // (A circuit start's id holds its structure's.)
            id = setting_objects::item_id(key.0, &value).unwrap_or(id);
        }
        let json = if changed {
            Json::of(&value)
        } else {
            json.clone()
        };
        out.objects.insert((key.0, id), (*ord, json));
    }
    for ((kind, name), text) in &state.libraries {
        let new = |id: &str| ids.get(&(Kind::Structure, id.to_owned())).cloned();
        let (name, text) = (kind == placed_files::KIND)
            .then(|| placed_files::given_another(name, text, &new))
            .flatten()
            .unwrap_or_else(|| (name.clone(), text.clone()));
        out.libraries.insert((kind.clone(), name), text);
    }
    out
}

/// Where an object stands in plan, to the bit; none for one without a
/// place.
pub(crate) fn place(value: &Value) -> Option<[u64; 2]> {
    let p = value.get("position")?.as_array()?;
    Some([
        p.first()?.as_f64()?.to_bits(),
        p.get(1)?.as_f64()?.to_bits(),
    ])
}

/// The objects of `base` that `side` has under another id.
pub(crate) fn found(base: &State, side: &State) -> Ids {
    let mut ids = Ids::new();
    // The way back, for what refers to an object found.
    let mut back = Ids::new();
    for kind in ORDER {
        let of = |s: &State| -> Vec<(String, Json)> {
            (s.objects.range((kind, String::new())..))
                .take_while(|((k, _), _)| *k == kind)
                .map(|((_, id), (_, v))| (id.clone(), v.clone()))
                .collect()
        };
        let read = |v: &Json| {
            let mut v = v.value();
            follow(kind, &mut v, &back);
            v
        };
        // Those that are not the object of their id any more, as far as can
        // be told: other data, and not the same place.
        let itself = |id: &str| {
            let key = (kind, id.to_owned());
            let (Some((_, b)), Some((_, s))) = (base.objects.get(&key), side.objects.get(&key))
            else {
                return false;
            };
            same(Some(b), Some(s)) || {
                let (b, s) = (b.value(), read(s));
                b == s || (place(&b).is_some() && place(&b) == place(&s))
            }
        };
        let gone: Vec<(String, Value)> = (of(base).into_iter())
            .filter(|(id, _)| !itself(id))
            .map(|(id, v)| (id, v.value()))
            .collect();
        if gone.is_empty() {
            continue;
        }
        let come: Vec<(String, Value)> = (of(side).into_iter())
            .filter(|(id, _)| !itself(id))
            .map(|(id, v)| (id, read(&v)))
            .collect();
        let data = |v: &Value| {
            let mut v = v.clone();
            v.as_object_mut()?.remove("id");
            Some(v.to_string())
        };
        let at = |v: &Value| place(v).map(|p| format!("{p:?}"));
        for told in [&data as Told<'_>, &at] {
            let once = |list: &[(String, Value)], done: &dyn Fn(&str) -> bool| {
                let mut by: HashMap<String, Option<String>> = HashMap::new();
                for (id, v) in list.iter().filter(|(id, _)| !done(id)) {
                    if let Some(t) = told(v) {
                        // Two alike: neither can be told.
                        by.entry(t)
                            .and_modify(|x| *x = None)
                            .or_insert_with(|| Some(id.clone()));
                    }
                }
                by
            };
            let before = once(&gone, &|id| ids.contains_key(&(kind, id.to_owned())));
            let after = once(&come, &|id| back.contains_key(&(kind, id.to_owned())));
            for (t, old) in before {
                if let (Some(old), Some(Some(new))) = (old, after.get(&t))
                    && old != *new
                {
                    ids.insert((kind, old.clone()), new.clone());
                    back.insert((kind, new.clone()), old);
                }
            }
        }
    }
    ids
}

/// The ids each side gave, where a merge by id would go wrong: an id of the
/// common state given to another object, or one object given two. `None`:
/// neither.
///
/// Expected cost: every object of the three states compared once (those
/// shared between them at no cost), those changed read.
pub(crate) fn names(base: &State, ours: &State, theirs: &State) -> Option<Names> {
    let (ours, theirs) = (found(base, ours), found(base, theirs));
    let again = |ids: &Ids| (ids.iter()).any(|(k, n)| base.objects.contains_key(&(k.0, n.clone())));
    let two = (ours.iter()).any(|(k, n)| theirs.get(k).is_some_and(|m| m != n));
    (again(&ours) || again(&theirs) || two).then_some(Names { ours, theirs })
}

/// `side` with the ids of the common state, and the ids its own new objects
/// have in it where theirs is an object's of the common state.
fn as_before(states: [&State; 3], side: &State, ids: &Ids, who: &str) -> (State, Ids) {
    let mut back: Ids = (ids.iter())
        .map(|(k, n)| ((k.0, n.clone()), k.1.clone()))
        .collect();
    let mut own = Ids::new();
    for key in side.objects.keys() {
        if ids.contains_key(key) && !back.contains_key(key) {
            let mut id = format!("{} (new, {who})", key.1);
            while (states.iter()).any(|s| s.objects.contains_key(&(key.0, id.clone()))) {
                id.push('\'');
            }
            own.insert((key.0, id.clone()), key.1.clone());
            back.insert(key.clone(), id);
        }
    }
    (renamed(side, &back), own)
}

/// The merge of `ours` and `theirs` from `base` where `names` says that ids
/// changed hands; `by_id`: the merge by id, of the three states with the ids
/// of `base`.
///
/// One object under two new ids is a conflict of its own (`structure:T6/id`).
/// An id both sides gave, each to another object, stays ours; the other
/// side's object comes in under a free one, said as an object kept beside
/// another is.
pub(crate) fn merge(
    base: &State,
    ours: &State,
    theirs: &State,
    names: &Names,
    choices: &Choices,
    by_id: impl FnOnce(&State, &State, &State) -> (State, Vec<Conflict>),
) -> (State, Vec<Conflict>) {
    let states = [base, ours, theirs];
    let (o, new_ours) = as_before(states, ours, &names.ours, "ours");
    let (t, new_theirs) = as_before(states, theirs, &names.theirs, "theirs");
    let (merged, mut conflicts) = by_id(base, &o, &t);
    for c in &mut conflicts {
        for (ids, whose) in [(&names.ours, "ours"), (&names.theirs, "theirs")] {
            let of = |(k, _): &(&Key, &String)| {
                let key = object_key(k.0, &k.1);
                c.key == key || c.key.starts_with(&format!("{key}/"))
            };
            if let Some((_, n)) = ids.iter().find(of) {
                c.what = format!("{} (now {n}, {whose})", c.what);
            }
        }
    }
    // Each object's id: the one a side gave it.
    let mut wished: Vec<(bool, Key, String)> = Vec::new();
    for key in merged.objects.keys().filter(|k| KEPT_BOTH.contains(&k.0)) {
        let id = match (names.ours.get(key), names.theirs.get(key)) {
            (Some(a), Some(b)) if a != b => {
                let okey = object_key(key.0, &key.1);
                let field = format!("{okey}/id");
                let chosen = one_side(choices.get(&field).or_else(|| choices.get(&okey)));
                conflicts.push(Conflict {
                    key: field,
                    what: format!(
                        "{} {}: given another id on each side ({a}, {b})",
                        key.0.as_str(),
                        key.1
                    ),
                    base: Some(Value::String(key.1.clone())),
                    ours: Some(Value::String(a.clone())),
                    theirs: Some(Value::String(b.clone())),
                    chosen,
                    keep_both: None,
                });
                if chosen == Some(Side::Theirs) { b } else { a }
            }
            (Some(a), _) => a,
            (None, Some(b)) => b,
            (None, None) => (new_ours.get(key))
                .or_else(|| new_theirs.get(key))
                .unwrap_or(&key.1),
        };
        // (Ours first: they keep their ids.)
        wished.push((!o.objects.contains_key(key), key.clone(), id.clone()));
    }
    wished.sort();
    let all: BTreeSet<Key> = (wished.iter())
        .map(|(_, k, id)| (k.0, id.clone()))
        .collect();
    let mut given: BTreeSet<Key> = BTreeSet::new();
    let mut ids = Ids::new();
    for (_, key, wish) in wished {
        let mut id = wish.clone();
        if given.contains(&(key.0, id.clone())) {
            let taken = |id: &str| {
                let k = (key.0, id.to_owned());
                all.contains(&k)
                    || given.contains(&k)
                    || states.iter().any(|s| s.objects.contains_key(&k))
            };
            id = (2..)
                .map(|n| format!("{wish} ({n})"))
                .find(|x| !taken(x))
                .expect("an id is free");
            conflicts.push(Conflict {
                key: object_key(key.0, &wish),
                what: format!("{} {wish}", key.0.as_str()),
                base: None,
                ours: (ours.objects.get(&(key.0, wish.clone()))).map(|x| x.1.value()),
                theirs: Some(merged.objects[&key].1.value()),
                chosen: Some(Side::Both),
                keep_both: Some(id.clone()),
            });
        }
        given.insert((key.0, id.clone()));
        if id != key.1 {
            ids.insert(key, id);
        }
    }
    (renamed(&merged, &ids), conflicts)
}
