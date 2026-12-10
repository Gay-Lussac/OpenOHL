// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The edits of the members' connections and the plates (decided
//! 2026-11-02, stage 3 of the joint details): a field of a member end
//! given or cleared, a member end's connection copied to others (the
//! similar joints, a member group or class), cleared, saved as a preset
//! or a preset applied; plates added, changed, removed, welded together
//! (a welded plate, 2026-11-04: [`set_welded_to`], [`make_welded_plates`]).
//! Each a function
//! on the file's text; the file is raised to version 9 when it holds
//! connections or plates.

use ohl_structures::StructureType;
use ohl_structures::connections::{
    CONNECTIONS_VERSION, ConnectionKind, CoverFace, CoverLeg, MAX_GAUGE_LINES, WELD_SIDES_VERSION,
    WeldKind,
};
use toml_edit::{ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value};

use crate::edits::{array, next_id, raise_version};

/// The fields of a connection a user gives (not its member and joint).
pub const FIELDS: [&str; 20] = [
    "kind",
    "onto",
    "other_onto",
    "leg",
    "bolts",
    "gauge_lines",
    "gauges",
    "pitch",
    "end_distance",
    "edge_distance",
    "bolt_points",
    "other_leg_points",
    "eccentric",
    "restrained",
    "eccentricity",
    "cut",
    "shift",
    "face",
    "shares_bolt",
    "stacked_on",
];

/// The fields a preset or a copy to other members carries: all but
/// `onto` (the member or plate it bolts onto is the joint's own) and
/// `bolt_points` (where the bolts of one member are).
pub const CARRIED: [&str; 11] = [
    "kind",
    "leg",
    "bolts",
    "gauge_lines",
    "gauges",
    "pitch",
    "end_distance",
    "edge_distance",
    "eccentric",
    "restrained",
    "eccentricity",
];

/// A length as written: millimetres (`"30 mm"`).
pub fn mm(v: f64) -> Value {
    let v = (v * 1e4).round() / 10.0;
    if v.fract() == 0.0 {
        Value::from(format!("{v:.0} mm"))
    } else {
        Value::from(format!("{v} mm"))
    }
}

/// A value of a connection's field.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    /// A word (`kind`, `onto`, `leg`).
    Word(String),
    /// A whole number (`gauge_lines`).
    Count(u32),
    /// A length, m (`pitch`, `end_distance`…).
    Length(f64),
    /// Lengths, m (`gauges`).
    Lengths(Vec<f64>),
    /// A length that may be negative, m (`shift`).
    SignedLength(f64),
    /// Yes or no (`eccentric`, `restrained`).
    Flag(bool),
    /// The bolts: count, a library bolt, diameter (m), hole (m), grade.
    Bolts {
        /// How many.
        count: u32,
        /// A bolt of the bolt libraries (its values not repeated here).
        bolt: Option<String>,
        /// Diameter, m (none: the library bolt's).
        diameter: Option<f64>,
        /// Hole, m.
        hole: Option<f64>,
        /// Grade.
        grade: Option<String>,
    },
}

impl FieldValue {
    fn value(&self) -> Value {
        match self {
            FieldValue::Word(w) => Value::from(w.as_str()),
            FieldValue::Count(n) => Value::from(i64::from(*n)),
            FieldValue::Length(v) | FieldValue::SignedLength(v) => mm(*v),
            FieldValue::Lengths(v) => {
                let mut a = toml_edit::Array::new();
                for x in v {
                    a.push(mm(*x));
                }
                Value::Array(a)
            }
            FieldValue::Flag(b) => Value::from(*b),
            FieldValue::Bolts {
                count,
                bolt,
                diameter,
                hole,
                grade,
            } => {
                let mut t = InlineTable::new();
                t.insert("count", Value::from(i64::from(*count)));
                if let Some(b) = bolt {
                    t.insert("bolt", Value::from(b.as_str()));
                }
                if let Some(d) = diameter {
                    t.insert("diameter", mm(*d));
                }
                if let Some(h) = hole {
                    t.insert("hole", mm(*h));
                }
                if let Some(g) = grade.as_ref().filter(|g| !g.trim().is_empty()) {
                    t.insert("grade", Value::from(g.trim()));
                }
                Value::InlineTable(t)
            }
        }
    }
}

/// The `[[connection]]` of `member` at `joint` (none: not in the file).
fn find<'a>(doc: &'a mut DocumentMut, member: &str, joint: &str) -> Option<&'a mut Table> {
    doc.get_mut("connection")?
        .as_array_of_tables_mut()?
        .iter_mut()
        .find(|t| {
            t.get("member").and_then(Item::as_str) == Some(member)
                && t.get("joint").and_then(Item::as_str) == Some(joint)
        })
}

/// The file version that brings `joint_details`.
pub const JOINT_DETAILS_VERSION: i64 = 11;

/// Sets whether the calculation takes the joint details (`joint_details
/// = true` at the top of the file, version 11; off: the key removed, the
/// file as before). Only honoured at level 4: the edit itself does not
/// check the level, the calculation says when it is not applied.
pub fn set_joint_details(doc: &mut DocumentMut, on: bool) {
    if on {
        doc["joint_details"] = toml_edit::value(true);
        raise_version(doc, JOINT_DETAILS_VERSION);
    } else {
        doc.remove("joint_details");
    }
}

/// The `[[connection]]` of `member` at `joint`, made when missing.
fn find_or_make<'a>(doc: &'a mut DocumentMut, member: &str, joint: &str) -> &'a mut Table {
    if find(doc, member, joint).is_none() {
        let mut t = Table::new();
        t.insert("member", toml_edit::value(member));
        t.insert("joint", toml_edit::value(joint));
        array(doc, "connection").push(t);
    }
    raise_version(doc, i64::from(CONNECTIONS_VERSION));
    find(doc, member, joint).expect("made above")
}

/// Drops the connections that give nothing (their member and joint
/// only), and the array when empty.
fn tidy(doc: &mut DocumentMut) {
    if let Some(a) = doc
        .get_mut("connection")
        .and_then(Item::as_array_of_tables_mut)
    {
        a.retain(gives_something);
        if a.is_empty() {
            doc.remove("connection");
        }
    }
}

/// A connection gives something beyond its member and joint.
fn gives_something(t: &Table) -> bool {
    t.iter().any(|(k, _)| k != "member" && k != "joint")
}

/// Sets where a run's self-weight comes from once every joint is defined
/// (joint details stage 4.6, 2026-11-19): the envelope (the default)
/// removes `self_weight_from`, the file as before; `factor` or `counted`
/// write it (version 19).
pub fn set_self_weight_from(
    doc: &mut DocumentMut,
    from: ohl_structures::structures::SelfWeightFrom,
) {
    use ohl_structures::structures::SelfWeightFrom;
    if from == SelfWeightFrom::Envelope {
        doc.remove("self_weight_from");
    } else {
        doc["self_weight_from"] = toml_edit::value(from.as_str());
        raise_version(
            doc,
            i64::from(ohl_structures::structures::SELF_WEIGHT_FROM_VERSION),
        );
    }
}

/// Gives (`Some`) or clears (`None`) `field` of `member`'s end at `joint`:
/// a connection made when missing, dropped when nothing is left in it.
pub fn set_connection_field(
    doc: &mut DocumentMut,
    member: &str,
    joint: &str,
    field: &str,
    value: Option<&FieldValue>,
) -> Result<(), String> {
    if !FIELDS.contains(&field) {
        return Err(format!("no connection field {field}"));
    }
    match value {
        Some(v) => {
            let t = find_or_make(doc, member, joint);
            t.insert(field, Item::Value(v.value()));
            // A cut below 0 (the end's steel past the work point, lapped
            // onto what it bolts onto) is structure file version 32.
            if field == "cut"
                && matches!(v, FieldValue::Length(c) | FieldValue::SignedLength(c) if *c < 0.0)
            {
                crate::edits::raise_version(
                    doc,
                    i64::from(ohl_structures::connections::CUT_BELOW_ZERO_VERSION),
                );
            }
            // A bolt shared with another member's end (one bolt through
            // three plies) is structure file version 33.
            if field == "shares_bolt" {
                crate::edits::raise_version(
                    doc,
                    i64::from(ohl_structures::connections::SHARED_BOLT_VERSION),
                );
            }
            // An end's leg on another end's leg (two light ends stacked on
            // one face, one bolt through three plies) is version 35.
            if field == "stacked_on" {
                crate::edits::raise_version(
                    doc,
                    i64::from(ohl_structures::connections::STACKED_ON_VERSION),
                );
            }
        }
        None => {
            if let Some(t) = find(doc, member, joint) {
                t.remove(field);
            }
            tidy(doc);
        }
    }
    Ok(())
}

/// A file's connections by member and joint, for many edits in a row (the
/// automatic joint layout writes thousands: [`set_connection_field`]
/// looks each one up in the whole list and tidies the list after each
/// value cleared). [`Connections::set`] as [`set_connection_field`], but a
/// connection left with nothing in it stays (in its place) until
/// [`Connections::tidy`]. Only valid while the file's connections are
/// edited through it (an edit that tidies them, as [`remove_plate`], needs
/// it made again).
#[derive(Debug, Clone, Default)]
pub struct Connections {
    at: std::collections::HashMap<(String, String), usize>,
    /// Every connection of the file is in `at`, each under its own member
    /// and joint (none given twice, none without them): what
    /// [`Connections::tidy_in_place`] needs.
    each_once: bool,
    /// The places of the connections a value was cleared in through this
    /// index since every connection of the file was last known to give
    /// something (the only ones that may give nothing now); none: not
    /// known, any may.
    cleared: Option<Vec<usize>>,
}

impl Connections {
    /// The connections of `doc`.
    pub fn of(doc: &DocumentMut) -> Self {
        let mut at = std::collections::HashMap::new();
        let mut tables = 0;
        if let Some(a) = doc.get("connection").and_then(Item::as_array_of_tables) {
            tables = a.len();
            for (k, t) in a.iter().enumerate() {
                if let (Some(m), Some(j)) = (
                    t.get("member").and_then(Item::as_str),
                    t.get("joint").and_then(Item::as_str),
                ) {
                    at.entry((m.to_owned(), j.to_owned())).or_insert(k);
                }
            }
        }
        let each_once = at.len() == tables;
        Self {
            at,
            each_once,
            cleared: None,
        }
    }

    /// The places of the connections that give nothing (their member and
    /// joint only), in the file's order: looked for among those a value
    /// was cleared in where that is known, else among all — and known from
    /// then on (these, and no others).
    fn giving_nothing(&mut self, doc: &DocumentMut) -> Vec<usize> {
        let Some(a) = doc.get("connection").and_then(Item::as_array_of_tables) else {
            return Vec::new();
        };
        let all = || -> Vec<usize> {
            a.iter()
                .enumerate()
                .filter(|(_, t)| !gives_something(t))
                .map(|(k, _)| k)
                .collect()
        };
        let found = match self.cleared.take() {
            None => all(),
            Some(mut list) => {
                list.sort_unstable();
                list.dedup();
                list.into_iter()
                    .filter(|k| a.get(*k).is_some_and(|t| !gives_something(t)))
                    .collect()
            }
        };
        debug_assert_eq!(found, all(), "a connection emptied behind the index");
        self.cleared = Some(found.clone());
        found
    }

    /// Whether a connection of `joint` gives nothing (its member and joint
    /// only) — for an index that is the file's as it stands (see
    /// [`Connections::tidy_in_place`]).
    pub fn gives_nothing_at(&mut self, doc: &DocumentMut, joint: &str) -> bool {
        let Some(a) = doc.get("connection").and_then(Item::as_array_of_tables) else {
            return false;
        };
        self.giving_nothing(doc).into_iter().any(|k| {
            a.get(k)
                .is_some_and(|t| t.get("joint").and_then(Item::as_str) == Some(joint))
        })
    }

    /// [`Connections::tidy`] for an index that is the file's as it stands
    /// (every edit of its connections since it was read made through it,
    /// or followed by [`Connections::after_tidy`]): the same file and the
    /// same index, the index moved along instead of read again, and only
    /// the connections a value was cleared in looked at (speed only,
    /// 2026-11-28: on a large tower the automatic layout tidies thousands
    /// of times).
    pub fn tidy_in_place(&mut self, doc: &mut DocumentMut) {
        debug_assert_eq!(self.at, Self::of(doc).at, "the index is not the file's");
        if !self.each_once {
            self.tidy(doc);
            return;
        }
        let gone = self.giving_nothing(doc);
        self.cleared = Some(Vec::new());
        let Some(a) = doc
            .get_mut("connection")
            .and_then(Item::as_array_of_tables_mut)
        else {
            return;
        };
        if !gone.is_empty() {
            let mut k = 0;
            a.retain(|_| {
                k += 1;
                gone.binary_search(&(k - 1)).is_err()
            });
            self.at.retain(|_, at| match gone.binary_search(at) {
                Ok(_) => false,
                // (As many dropped before it: moved up by that.)
                Err(before) => {
                    *at -= before;
                    true
                }
            });
        }
        if a.is_empty() {
            doc.remove("connection");
        }
    }

    /// [`Connections::of`] after an edit that may have tidied the file's
    /// connections behind this index, which was the file's before it and
    /// had `before` connections then: read again only where one was
    /// dropped (none dropped: nothing moved, the index still the file's).
    pub fn after_tidy(&mut self, doc: &DocumentMut, before: usize) {
        if connection_count(doc) != before {
            *self = Self::of(doc);
            // (Tidied just now: every connection gives something.)
            self.cleared = Some(Vec::new());
        } else {
            debug_assert_eq!(self.at, Self::of(doc).at, "the index is not the file's");
        }
    }

    /// Gives (`Some`) or clears (`None`) `field` of `member`'s end at
    /// `joint` (a connection made when missing).
    pub fn set(
        &mut self,
        doc: &mut DocumentMut,
        member: &str,
        joint: &str,
        field: &str,
        value: Option<&FieldValue>,
    ) -> Result<(), String> {
        if !FIELDS.contains(&field) {
            return Err(format!("no connection field {field}"));
        }
        let key = (member.to_owned(), joint.to_owned());
        match value {
            Some(v) => {
                let k = match self.at.get(&key) {
                    Some(k) => *k,
                    None => {
                        let mut t = Table::new();
                        t.insert("member", toml_edit::value(member));
                        t.insert("joint", toml_edit::value(joint));
                        let a = array(doc, "connection");
                        a.push(t);
                        let k = a.len() - 1;
                        self.at.insert(key, k);
                        k
                    }
                };
                raise_version(doc, i64::from(CONNECTIONS_VERSION));
                if let Some(t) = doc
                    .get_mut("connection")
                    .and_then(Item::as_array_of_tables_mut)
                    .and_then(|a| a.get_mut(k))
                {
                    t.insert(field, Item::Value(v.value()));
                }
            }
            None => {
                if let Some(t) = self.at.get(&key).and_then(|k| {
                    doc.get_mut("connection")
                        .and_then(Item::as_array_of_tables_mut)
                        .and_then(|a| a.get_mut(*k))
                }) {
                    t.remove(field);
                    if let (Some(list), Some(k)) = (&mut self.cleared, self.at.get(&key)) {
                        list.push(*k);
                    }
                }
            }
        }
        Ok(())
    }

    /// The connections left with nothing in them dropped (and the list
    /// when empty), as [`set_connection_field`] does after each; the index
    /// read again.
    pub fn tidy(&mut self, doc: &mut DocumentMut) {
        tidy(doc);
        *self = Self::of(doc);
        self.cleared = Some(Vec::new());
    }
}

/// Clears `member`'s end at `joint`: back to the member's design data and
/// what is worked out.
pub fn clear_connection(doc: &mut DocumentMut, member: &str, joint: &str) {
    if let Some(a) = doc
        .get_mut("connection")
        .and_then(Item::as_array_of_tables_mut)
    {
        a.retain(|t| {
            !(t.get("member").and_then(Item::as_str) == Some(member)
                && t.get("joint").and_then(Item::as_str) == Some(joint))
        });
    }
    tidy(doc);
}

/// The carried fields of `member`'s end at `joint` as the file gives
/// them (empty: none given).
pub fn carried(doc: &DocumentMut, member: &str, joint: &str) -> Table {
    let mut out = Table::new();
    let found = doc
        .get("connection")
        .and_then(Item::as_array_of_tables)
        .and_then(|a| {
            a.iter().find(|t| {
                t.get("member").and_then(Item::as_str) == Some(member)
                    && t.get("joint").and_then(Item::as_str) == Some(joint)
            })
        });
    if let Some(t) = found {
        for (k, v) in t.iter() {
            if CARRIED.contains(&k) {
                out.insert(k, v.clone());
            }
        }
    }
    out
}

/// The fields of a member end's own fit, copied to the ends of the
/// joints like it (not carried by presets and copies to other members:
/// they depend on the joint's geometry).
pub const END_FIT: [&str; 4] = ["cut", "shift", "rolled_edge", "face"];

/// `member`'s end at `joint`: its [`END_FIT`] fields as given.
fn end_fit(doc: &DocumentMut, member: &str, joint: &str) -> Vec<(String, Item)> {
    doc.get("connection")
        .and_then(Item::as_array_of_tables)
        .and_then(|a| {
            a.iter().find(|t| {
                t.get("member").and_then(Item::as_str) == Some(member)
                    && t.get("joint").and_then(Item::as_str) == Some(joint)
            })
        })
        .map(|t| {
            t.iter()
                .filter(|(k, _)| END_FIT.contains(k))
                .map(|(k, v)| (k.to_owned(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// Writes `fields` (carried fields) onto `member`'s end at `joint`,
/// replacing its carried fields (its `onto` and bolt points kept).
pub fn put_carried(doc: &mut DocumentMut, member: &str, joint: &str, fields: &Table) {
    let t = find_or_make(doc, member, joint);
    for k in CARRIED {
        t.remove(k);
    }
    for (k, v) in fields.iter() {
        if CARRIED.contains(&k) {
            let v = match v {
                // Inline in the connection's table.
                Item::Table(x) => Item::Value(Value::InlineTable(x.clone().into_inline_table())),
                other => other.clone(),
            };
            t.insert(k, v);
        }
    }
    tidy(doc);
}

/// One member end to another: the source's member and joint, the
/// target's, and the member the target bolts onto where the source names
/// one (a plate: copied to the target's joint).
#[derive(Debug, Clone, PartialEq)]
pub struct CopyEnd {
    /// The source member.
    pub from_member: String,
    /// The source joint.
    pub from_joint: String,
    /// The target member.
    pub to_member: String,
    /// The target joint.
    pub to_joint: String,
    /// The target's `onto` for the source's (a member's id), when the
    /// source bolts onto a member.
    pub onto: Option<String>,
}

/// Copies whole connections (`onto` mapped, bolt points kept) per
/// `ends`; a source onto a plate gets a copy of the plate at the target's
/// joint (one per source plate and joint). The targets' connections are
/// replaced; a source with none clears its target. How many ends were
/// given.
pub fn copy_ends(doc: &mut DocumentMut, t: &StructureType, ends: &[CopyEnd]) -> usize {
    let mut plates: std::collections::BTreeMap<(String, String), String> = Default::default();
    let mut given = 0;
    for e in ends {
        let Some(c) = t.connection(&e.from_member, &e.from_joint) else {
            clear_connection(doc, &e.to_member, &e.to_joint);
            continue;
        };
        given += 1;
        let fields = carried(doc, &e.from_member, &e.from_joint);
        // The end's own fit too (decided 2026-11-04: "the end parameter is
        // not really being copied"): where its steel stops, its shift
        // (+ towards what it bolts onto: the same on a mirror joint) and
        // its rolled edge — the joints alike, so the same fit.
        let fit = end_fit(doc, &e.from_member, &e.from_joint);
        clear_connection(doc, &e.to_member, &e.to_joint);
        put_carried(doc, &e.to_member, &e.to_joint, &fields);
        let target = find_or_make(doc, &e.to_member, &e.to_joint);
        for (k, v) in fit {
            target.insert(&k, v);
        }
        let onto = match &c.onto {
            Some(o) if t.plates.iter().any(|p| &p.id == o) => {
                let key = (o.clone(), e.to_joint.clone());
                let id = match plates.get(&key) {
                    Some(id) => id.clone(),
                    None => {
                        let id = copy_plate(doc, t, o, &e.to_joint);
                        plates.insert(key, id.clone());
                        id
                    }
                };
                Some(id)
            }
            Some(_) => e.onto.clone(),
            None => None,
        };
        let target = find_or_make(doc, &e.to_member, &e.to_joint);
        if let Some(o) = onto {
            target.insert("onto", toml_edit::value(o));
        }
        for (key, points) in [
            ("bolt_points", &c.bolt_points),
            ("other_leg_points", &c.other_leg_points),
        ] {
            if points.is_empty() {
                continue;
            }
            let mut a = toml_edit::Array::new();
            for p in points {
                let mut q = toml_edit::Array::new();
                q.push(mm(p[0].si()));
                q.push(mm(p[1].si()));
                a.push(Value::Array(q));
            }
            target.insert(key, Item::Value(Value::Array(a)));
        }
        tidy(doc);
    }
    // The copied plates welded as their sources were (at the same target
    // joint).
    for ((src, joint), new) in &plates {
        let Some(p) = t.plates.iter().find(|p| &p.id == src) else {
            continue;
        };
        let to: Vec<String> = p
            .welded_to
            .iter()
            .filter_map(|o| plates.get(&(o.clone(), joint.clone())).cloned())
            .collect();
        if !to.is_empty() {
            let _ = set_welded_to(doc, new, &to);
        }
        // Its welds with their size and length (2026-11-04).
        for w in &p.welds {
            let Some(o) = plates.get(&(w.to.clone(), joint.clone())) else {
                continue;
            };
            let Some(x) = doc
                .get_mut("plate")
                .and_then(Item::as_array_of_tables_mut)
                .and_then(|a| {
                    a.iter_mut()
                        .find(|t| t.get("id").and_then(Item::as_str) == Some(new.as_str()))
                })
            else {
                continue;
            };
            if x.get("weld").and_then(Item::as_array_of_tables).is_none() {
                x.insert("weld", Item::ArrayOfTables(ArrayOfTables::new()));
            }
            let mut e = Table::new();
            e.insert("to", toml_edit::value(o.clone()));
            if let Some(v) = w.size {
                e.insert("size", Item::Value(mm(v.si())));
            }
            if let Some(v) = w.length {
                e.insert("length", Item::Value(mm(v.si())));
            }
            if let Some(k) = w.kind {
                e.insert("kind", toml_edit::value(k.as_str()));
            }
            if let Some(n) = w.sides {
                e.insert("sides", toml_edit::value(i64::from(n)));
            }
            if let Some(a) = x.get_mut("weld").and_then(Item::as_array_of_tables_mut) {
                a.push(e);
            }
        }
    }
    given
}

/// Copies plate `id` to `joint` (its outline, at another joint, left out:
/// drawn around its bolts); the new plate's id.
fn copy_plate(doc: &mut DocumentMut, t: &StructureType, id: &str, joint: &str) -> String {
    let Some(p) = t.plates.iter().find(|p| p.id == id) else {
        return id.to_owned();
    };
    let taken: Vec<String> = t
        .plates
        .iter()
        .map(|p| p.id.clone())
        .chain(plate_ids(doc))
        .collect();
    let new = next_id(taken.iter().map(String::as_str), id);
    let mut x = Table::new();
    x.insert("id", toml_edit::value(new.clone()));
    x.insert("joint", toml_edit::value(joint));
    x.insert("thickness", Item::Value(mm(p.thickness.si())));
    if let Some(m) = &p.material {
        x.insert("material", toml_edit::value(m.clone()));
    }
    if let Some(k) = p.kind {
        x.insert("kind", toml_edit::value(k.as_str()));
    }
    array(doc, "plate").push(x);
    raise_version(doc, i64::from(CONNECTIONS_VERSION));
    new
}

fn plate_ids(doc: &DocumentMut) -> Vec<String> {
    doc.get("plate")
        .and_then(Item::as_array_of_tables)
        .map(|a| {
            a.iter()
                .filter_map(|t| t.get("id").and_then(Item::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Adds a plate at `joint`, `thickness` m thick (a joint may have
/// several); its id (`G1`, `G2`…).
pub fn add_plate(doc: &mut DocumentMut, t: &StructureType, joint: &str, thickness: f64) -> String {
    let taken: Vec<String> = t
        .plates
        .iter()
        .map(|p| p.id.clone())
        .chain(t.members.iter().map(|m| m.id.clone()))
        .chain(plate_ids(doc))
        .collect();
    let like = t.plates.last().map_or("G1", |p| p.id.as_str());
    let id = next_id(taken.iter().map(String::as_str), like);
    let mut x = Table::new();
    x.insert("id", toml_edit::value(id.clone()));
    x.insert("joint", toml_edit::value(joint));
    x.insert("thickness", Item::Value(mm(thickness)));
    array(doc, "plate").push(x);
    raise_version(doc, i64::from(CONNECTIONS_VERSION));
    id
}

/// The plates plate `id` is welded to (`welded_to`; empty: the key
/// removed). The 2026-11-03 `kind` is dropped: the welding is now the
/// plates' own relation ([`ohl_structures::StructureType::welded_assemblies`]).
pub fn set_welded_to(doc: &mut DocumentMut, id: &str, to: &[String]) -> Result<(), String> {
    let t = doc
        .get_mut("plate")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|t| t.get("id").and_then(Item::as_str) == Some(id))
        })
        .ok_or_else(|| format!("no plate {id}"))?;
    if to.iter().any(|x| x == id) {
        return Err(format!("plate {id}: not welded to itself"));
    }
    t.remove("kind");
    if to.is_empty() {
        t.remove("welded_to");
    } else {
        let mut a = toml_edit::Array::new();
        for x in to {
            a.push(x.as_str());
        }
        t.insert("welded_to", Item::Value(Value::Array(a)));
    }
    Ok(())
}

/// Plates `a` and `b` (of one joint) welded to each other (`on`) or not:
/// written as `a`'s `welded_to` (taken off both when not). The joint's
/// plates of the 2026-11-03 `kind = "welded"` are first written as what
/// they are read as (each welded to the one before it), their kind
/// dropped.
pub fn weld_pair(
    doc: &mut DocumentMut,
    t: &StructureType,
    a: &str,
    b: &str,
    on: bool,
) -> Result<(), String> {
    let (Some(pa), Some(pb)) = (
        t.plates.iter().find(|p| p.id == a),
        t.plates.iter().find(|p| p.id == b),
    ) else {
        return Err(format!("no plates {a} and {b}"));
    };
    if a == b || pa.joint != pb.joint {
        return Err(format!(
            "plates {a} and {b}: two plates of one joint are welded to each other"
        ));
    }
    let given = |id: &str| -> Vec<String> {
        t.plates
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.welded_to.clone())
            .unwrap_or_default()
    };
    let mut lists: std::collections::BTreeMap<String, Vec<String>> = t
        .plates
        .iter()
        .filter(|p| p.joint == pa.joint)
        .map(|p| (p.id.clone(), given(&p.id)))
        .collect();
    // The 2026-11-03 kind as it is read.
    let legacy: Vec<&str> = t
        .plates
        .iter()
        .filter(|p| {
            p.joint == pa.joint && p.kind() == ohl_structures::connections::PlateKind::Welded
        })
        .map(|p| p.id.as_str())
        .collect();
    for w in legacy.windows(2) {
        let l = lists.entry(w[1].to_owned()).or_default();
        if !l.iter().any(|x| x == w[0]) {
            l.push(w[0].to_owned());
        }
    }
    if on {
        let related = lists.get(a).is_some_and(|l| l.iter().any(|x| x == b))
            || lists.get(b).is_some_and(|l| l.iter().any(|x| x == a))
            || t.weld_between(a, b).is_some();
        if !related {
            lists.entry(a.to_owned()).or_default().push(b.to_owned());
        }
    } else {
        for (x, y) in [(a, b), (b, a)] {
            if let Some(l) = lists.get_mut(x) {
                l.retain(|o| o != y);
            }
        }
    }
    for (id, l) in &lists {
        let before = given(id);
        let was_legacy = legacy.contains(&id.as_str());
        if *l != before || was_legacy {
            set_welded_to(doc, id, l)?;
        }
    }
    if !on {
        drop_weld(doc, a, b);
        drop_weld(doc, b, a);
    }
    Ok(())
}

/// The `[[plate.weld]]` of plate `id` to `to` taken out.
fn drop_weld(doc: &mut DocumentMut, id: &str, to: &str) {
    let Some(t) = doc
        .get_mut("plate")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|t| t.get("id").and_then(Item::as_str) == Some(id))
        })
    else {
        return;
    };
    let empty = match t.get_mut("weld").and_then(Item::as_array_of_tables_mut) {
        Some(w) => {
            w.retain(|x| x.get("to").and_then(Item::as_str) != Some(to));
            w.is_empty()
        }
        None => false,
    };
    if empty {
        t.remove("weld");
    }
}

/// What a weld edit changes: each field `Some` to set it (`Some(None)`
/// clears a size or a length), `None` to keep it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WeldEdit {
    /// The fillet's throat a, m.
    pub size: Option<Option<f64>>,
    /// Its length, m (cleared: the seam's).
    pub length: Option<Option<f64>>,
    /// Its kind.
    pub kind: Option<WeldKind>,
    /// Its sides: 1 or 2 fillets (cleared: not known; 2026-11-25, roadmap
    /// O44 J7b, structure file version 28).
    pub sides: Option<Option<u32>>,
}

/// The weld between plates `a` and `b` of one joint given its size,
/// length or kind (2026-11-04, `[[plate.weld]]`, still version 9) or its
/// sides (2026-11-25, `sides`, the file raised to version 28): written
/// on the plate that already holds it (its `[[plate.weld]]`, else the one
/// whose `welded_to` names the other, else `a`); the pair welded if it was
/// not, the other's name taken out of that plate's `welded_to` (the weld
/// now says it). A size or length above 0; sides 1 or 2.
pub fn set_weld(
    doc: &mut DocumentMut,
    t: &StructureType,
    a: &str,
    b: &str,
    edit: WeldEdit,
) -> Result<(), String> {
    let (Some(pa), Some(pb)) = (
        t.plates.iter().find(|p| p.id == a),
        t.plates.iter().find(|p| p.id == b),
    ) else {
        return Err(format!("no plates {a} and {b}"));
    };
    if a == b || pa.joint != pb.joint {
        return Err(format!(
            "plates {a} and {b}: two plates of one joint are welded to each other"
        ));
    }
    for v in [edit.size, edit.length].into_iter().flatten().flatten() {
        if v.is_nan() || v <= 0.0 {
            return Err("a weld's size and length above 0".into());
        }
    }
    if edit.sides.flatten().is_some_and(|n| n != 1 && n != 2) {
        return Err("a weld's sides: 1 (one fillet) or 2 (one on each side)".into());
    }
    let (holder, other) = if pb.welds.iter().any(|w| w.to == a) {
        (b, a)
    } else if pa.welds.iter().any(|w| w.to == b) {
        (a, b)
    } else if pb.welded_to.iter().any(|x| x == a) && !pa.welded_to.iter().any(|x| x == b) {
        (b, a)
    } else {
        (a, b)
    };
    // The plates' old kind written as it is read first (as welding does).
    if t.plates
        .iter()
        .any(|p| p.joint == pa.joint && p.kind() == ohl_structures::connections::PlateKind::Welded)
    {
        weld_pair(doc, t, a, b, true)?;
    }
    let plates = doc
        .get_mut("plate")
        .and_then(Item::as_array_of_tables_mut)
        .ok_or_else(|| "no plates".to_owned())?;
    for p in plates.iter_mut() {
        let id = p.get("id").and_then(Item::as_str).unwrap_or("").to_owned();
        if id != holder && id != other {
            continue;
        }
        let name = if id == holder { other } else { holder };
        let empty = match p.get_mut("welded_to").and_then(Item::as_array_mut) {
            Some(w) => {
                w.retain(|v| v.as_str() != Some(name));
                w.is_empty()
            }
            None => false,
        };
        if empty {
            p.remove("welded_to");
        }
    }
    let p = plates
        .iter_mut()
        .find(|p| p.get("id").and_then(Item::as_str) == Some(holder))
        .ok_or_else(|| format!("no plate {holder}"))?;
    if p.get("weld").and_then(Item::as_array_of_tables).is_none() {
        p.insert("weld", Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let welds = p
        .get_mut("weld")
        .and_then(Item::as_array_of_tables_mut)
        .expect("made above");
    if !welds
        .iter()
        .any(|w| w.get("to").and_then(Item::as_str) == Some(other))
    {
        let mut w = Table::new();
        w.insert("to", toml_edit::value(other));
        welds.push(w);
    }
    let w = welds
        .iter_mut()
        .find(|w| w.get("to").and_then(Item::as_str) == Some(other))
        .expect("pushed above");
    for (key, v) in [("size", edit.size), ("length", edit.length)] {
        match v {
            Some(Some(x)) => {
                w.insert(key, Item::Value(mm(x)));
            }
            Some(None) => {
                w.remove(key);
            }
            None => {}
        }
    }
    match edit.kind {
        Some(WeldKind::Fillet) => {
            w.remove("kind");
        }
        Some(k) => {
            w.insert("kind", toml_edit::value(k.as_str()));
        }
        None => {}
    }
    match edit.sides {
        Some(Some(n)) => {
            w.insert("sides", toml_edit::value(i64::from(n)));
            raise_version(doc, i64::from(WELD_SIDES_VERSION));
        }
        Some(None) => {
            w.remove("sides");
        }
        None => {}
    }
    raise_version(doc, i64::from(CONNECTIONS_VERSION));
    Ok(())
}

/// A welded plate at `joint` (decided 2026-11-04: "multiple plates are
/// welded to be able to reach every member bolts that come on the
/// joint"): the joint's plates replaced by one plate per group of
/// `groups` (members lying in one plane, `ohl_structure_link::welded_plan`),
/// `thickness` m thick, each welded to the ones before it, each member of
/// a group bolted onto its plate (`onto`; its other fields kept). The
/// plates' outlines are left to be worked out round their bolts (the
/// code's edge distances kept). The new plates' ids.
pub fn make_welded_plates(
    doc: &mut DocumentMut,
    t: &StructureType,
    joint: &str,
    groups: &[Vec<String>],
    thickness: f64,
) -> Vec<String> {
    for p in t.plates.iter().filter(|p| p.joint == joint) {
        remove_plate(doc, &p.id);
    }
    // Ids not taken by the plates kept or the members.
    let mut taken: Vec<String> = t
        .plates
        .iter()
        .filter(|p| p.joint != joint)
        .map(|p| p.id.clone())
        .chain(t.members.iter().map(|m| m.id.clone()))
        .collect();
    let like = t.plates.first().map_or("G1", |p| p.id.as_str()).to_owned();
    let mut ids: Vec<String> = Vec::new();
    for g in groups {
        let id = next_id(taken.iter().map(String::as_str), &like);
        taken.push(id.clone());
        let mut x = Table::new();
        x.insert("id", toml_edit::value(id.clone()));
        x.insert("joint", toml_edit::value(joint));
        x.insert("thickness", Item::Value(mm(thickness)));
        if !ids.is_empty() {
            let mut a = toml_edit::Array::new();
            for w in &ids {
                a.push(w.as_str());
            }
            x.insert("welded_to", Item::Value(Value::Array(a)));
        }
        array(doc, "plate").push(x);
        for m in g {
            find_or_make(doc, m, joint).insert("onto", toml_edit::value(id.clone()));
        }
        ids.push(id);
    }
    if !ids.is_empty() {
        raise_version(doc, i64::from(CONNECTIONS_VERSION));
    }
    tidy(doc);
    ids
}

/// A plate's thickness (m) or material (empty: none).
pub fn set_plate(
    doc: &mut DocumentMut,
    id: &str,
    thickness: Option<f64>,
    material: Option<&str>,
) -> Result<(), String> {
    let t = doc
        .get_mut("plate")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|t| t.get("id").and_then(Item::as_str) == Some(id))
        })
        .ok_or_else(|| format!("no plate {id}"))?;
    if let Some(v) = thickness {
        if v <= 0.0 {
            return Err("a plate's thickness above 0".into());
        }
        t.insert("thickness", Item::Value(mm(v)));
    }
    if let Some(m) = material {
        if m.trim().is_empty() {
            t.remove("material");
        } else {
            t.insert("material", toml_edit::value(m.trim()));
        }
    }
    Ok(())
}

/// How many connections the file has.
pub fn connection_count(doc: &DocumentMut) -> usize {
    doc.get("connection")
        .and_then(Item::as_array_of_tables)
        .map_or(0, toml_edit::ArrayOfTables::len)
}

/// Removes the plates `ids`: the same file as [`remove_plate`] of each,
/// one after another, in one pass over the file (speed only, 2026-11-28:
/// the automatic layout takes out every plate it made before, and each
/// [`remove_plate`] goes through every plate and connection). None: the
/// file as it is (not tidied).
pub fn remove_plates(doc: &mut DocumentMut, ids: &[&str]) {
    match ids {
        [] => return,
        [id] => return remove_plate(doc, id),
        _ => {}
    }
    let going: std::collections::HashSet<&str> = ids.iter().copied().collect();
    if let Some(a) = doc.get_mut("plate").and_then(Item::as_array_of_tables_mut) {
        a.retain(|t| {
            !t.get("id")
                .and_then(Item::as_str)
                .is_some_and(|x| going.contains(x))
        });
        for t in a.iter_mut() {
            let empty = match t.get_mut("welded_to").and_then(Item::as_array_mut) {
                Some(w) => {
                    w.retain(|v| !v.as_str().is_some_and(|x| going.contains(x)));
                    w.is_empty()
                }
                None => false,
            };
            if empty {
                t.remove("welded_to");
            }
            let empty = match t.get_mut("weld").and_then(Item::as_array_of_tables_mut) {
                Some(w) => {
                    w.retain(|x| {
                        !x.get("to")
                            .and_then(Item::as_str)
                            .is_some_and(|x| going.contains(x))
                    });
                    w.is_empty()
                }
                None => false,
            };
            if empty {
                t.remove("weld");
            }
        }
        if a.is_empty() {
            doc.remove("plate");
        }
    }
    if let Some(a) = doc
        .get_mut("connection")
        .and_then(Item::as_array_of_tables_mut)
    {
        for t in a.iter_mut() {
            for k in ["onto", "other_onto"] {
                if t.get(k)
                    .and_then(Item::as_str)
                    .is_some_and(|x| going.contains(x))
                {
                    t.remove(k);
                }
            }
        }
    }
    tidy(doc);
}

/// Removes plate `id`; the connections onto it lose their `onto`, the
/// plates welded to it no longer name it.
pub fn remove_plate(doc: &mut DocumentMut, id: &str) {
    if let Some(a) = doc.get_mut("plate").and_then(Item::as_array_of_tables_mut) {
        a.retain(|t| t.get("id").and_then(Item::as_str) != Some(id));
        for t in a.iter_mut() {
            let empty = match t.get_mut("welded_to").and_then(Item::as_array_mut) {
                Some(w) => {
                    w.retain(|v| v.as_str() != Some(id));
                    w.is_empty()
                }
                None => false,
            };
            if empty {
                t.remove("welded_to");
            }
            let empty = match t.get_mut("weld").and_then(Item::as_array_of_tables_mut) {
                Some(w) => {
                    w.retain(|x| x.get("to").and_then(Item::as_str) != Some(id));
                    w.is_empty()
                }
                None => false,
            };
            if empty {
                t.remove("weld");
            }
        }
        if a.is_empty() {
            doc.remove("plate");
        }
    }
    if let Some(a) = doc
        .get_mut("connection")
        .and_then(Item::as_array_of_tables_mut)
    {
        for t in a.iter_mut() {
            for k in ["onto", "other_onto"] {
                if t.get(k).and_then(Item::as_str) == Some(id) {
                    t.remove(k);
                }
            }
        }
    }
    tidy(doc);
}

/// The bolt layout helper: `count` bolts of `diameter` (m) in `lines`
/// gauge lines at `gauges`, `pitch` apart, the first `end` from the
/// member's end, `edge` from the leg's edge — written in one go (each
/// given; `None` clears).
#[derive(Debug, Clone, PartialEq)]
pub struct BoltLayout {
    /// How many.
    pub count: u32,
    /// A bolt of the bolt libraries: its diameter, hole and grade not
    /// written again (those typed differently are, overriding it).
    pub bolt: Option<String>,
    /// Diameter, m.
    pub diameter: f64,
    /// Hole, m.
    pub hole: Option<f64>,
    /// Grade.
    pub grade: Option<String>,
    /// Gauges, one per line (1 to 3), m.
    pub gauges: Vec<f64>,
    /// Pitch, m.
    pub pitch: f64,
    /// End distance, m.
    pub end: f64,
    /// Edge distance, m (none: not given).
    pub edge: Option<f64>,
}

impl BoltLayout {
    /// How far along the member the bolts reach from its end, m (the
    /// farthest bolt; every second line staggered by half a pitch, as the
    /// joints lay them out).
    pub fn reach(&self) -> f64 {
        let lines = self.gauges.len().max(1) as u32;
        let far = (0..self.count.max(1))
            .map(|k| {
                let stagger = if (k % lines) % 2 == 1 { 0.5 } else { 0.0 };
                f64::from(k / lines) + stagger
            })
            .fold(0.0, f64::max);
        self.end + far * self.pitch
    }

    /// What does not fit a leg of `width` m (empty: it fits): a gauge
    /// beyond the leg less the edge distance, two lines closer than the
    /// pitch's half… In words.
    pub fn misfits(&self, width: Option<f64>) -> Vec<String> {
        let mut out = Vec::new();
        if self.count == 0 {
            out.push("no bolts".into());
        }
        if !(1..=MAX_GAUGE_LINES as usize).contains(&self.gauges.len()) {
            out.push(format!("one to {MAX_GAUGE_LINES} gauge lines"));
        }
        if self.pitch <= self.diameter && self.count > self.gauges.len() as u32 {
            out.push("a pitch no larger than the bolt".into());
        }
        if let Some(w) = width {
            for g in &self.gauges {
                let room = w - self.edge.unwrap_or(0.0);
                if *g > room + 1e-9 {
                    out.push(format!(
                        "gauge {:.0} mm beyond the leg ({:.0} mm{})",
                        g * 1000.0,
                        w * 1000.0,
                        if self.edge.is_some() {
                            " less the edge distance"
                        } else {
                            ""
                        }
                    ));
                }
            }
        }
        out
    }
}

/// Writes `layout` on `member`'s end at `joint` (one undo step for the
/// caller): the bolts, the gauge lines and gauges, the pitch, end and
/// edge distances; bolt points given before are dropped.
pub fn set_bolt_layout(doc: &mut DocumentMut, member: &str, joint: &str, l: &BoltLayout) {
    let t = find_or_make(doc, member, joint);
    let bolts = FieldValue::Bolts {
        count: l.count,
        bolt: l.bolt.clone(),
        diameter: (l.bolt.is_none()).then_some(l.diameter),
        hole: if l.bolt.is_some() { None } else { l.hole },
        grade: if l.bolt.is_some() {
            None
        } else {
            l.grade.clone()
        },
    };
    t.insert("bolts", Item::Value(bolts.value()));
    t.insert(
        "gauge_lines",
        Item::Value(Value::from(l.gauges.len() as i64)),
    );
    t.insert(
        "gauges",
        Item::Value(FieldValue::Lengths(l.gauges.clone()).value()),
    );
    t.insert("pitch", Item::Value(mm(l.pitch)));
    t.insert("end_distance", Item::Value(mm(l.end)));
    match l.edge {
        Some(e) => {
            t.insert("edge_distance", Item::Value(mm(e)));
        }
        None => {
            t.remove("edge_distance");
        }
    }
    t.remove("bolt_points");
    t.remove("other_leg_points");
}

/// A preset of a connection: a name and its carried fields
/// (`[[preset]]` of an `.ohlcp` file, format `ohl-connection-presets`).
#[derive(Debug, Clone)]
pub struct Preset {
    /// Its name.
    pub name: String,
    /// Its fields.
    pub fields: Table,
}

/// The format of the connection presets file.
pub const PRESETS_FORMAT: &str = "ohl-connection-presets";
/// Its extension.
pub const PRESETS_EXTENSION: &str = "ohlcp";

/// The presets of an `.ohlcp` file's text; refused: another format, a
/// newer version, a field a connection has not (or `onto`, `bolt_points`,
/// `member`, `joint`), a preset without a name or named twice. The
/// fields are checked by reading them as a connection.
pub fn parse_presets(text: &str) -> Result<Vec<Preset>, String> {
    let doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    if let Some(f) = doc.get("format").and_then(Item::as_str)
        && f != PRESETS_FORMAT
    {
        return Err(format!("format {f}: not {PRESETS_FORMAT}"));
    }
    if doc
        .get("version")
        .and_then(Item::as_integer)
        .is_some_and(|v| v > 1)
    {
        return Err("a newer version of connection presets".into());
    }
    let mut out: Vec<Preset> = Vec::new();
    if let Some(a) = doc.get("preset").and_then(Item::as_array_of_tables) {
        for t in a.iter() {
            let name = t
                .get("name")
                .and_then(Item::as_str)
                .filter(|n| !n.trim().is_empty())
                .ok_or("a preset without a name")?
                .trim()
                .to_owned();
            if out.iter().any(|p| p.name == name) {
                return Err(format!("preset {name}: named twice"));
            }
            let mut fields = Table::new();
            for (k, v) in t.iter() {
                if k == "name" {
                    continue;
                }
                if !CARRIED.contains(&k) {
                    return Err(format!("preset {name}: field {k} is not a preset's"));
                }
                fields.insert(k, v.clone());
            }
            // Read as a connection: the values' types and limits.
            let mut probe = DocumentMut::new();
            let mut c = fields.clone();
            c.insert("member", toml_edit::value("m"));
            c.insert("joint", toml_edit::value("j"));
            array(&mut probe, "connection").push(c);
            let text = format!(
                "id = \"p\"\nname = \"p\"\nkind = \"lattice\"\n\
                 [[node]]\nid = \"j\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n\
                 [[node]]\nid = \"k\"\npoint = [\"0 m\", \"0 m\", \"1 m\"]\n\
                 [[member]]\nid = \"m\"\nnodes = [\"j\", \"k\"]\n{probe}"
            );
            <StructureType as ohl_structures::LibraryItem>::parse(
                std::path::Path::new("preset.ohls"),
                &text,
            )
            .map_err(|e| format!("preset {name}: {}", e.message))?;
            out.push(Preset { name, fields });
        }
    }
    Ok(out)
}

/// The text of an `.ohlcp` file holding `presets`.
pub fn presets_text(presets: &[Preset]) -> String {
    let mut doc = DocumentMut::new();
    doc.insert("format", toml_edit::value(PRESETS_FORMAT));
    doc.insert("version", toml_edit::value(1));
    for p in presets {
        let mut t = Table::new();
        t.insert("name", toml_edit::value(p.name.clone()));
        for (k, v) in p.fields.iter() {
            let v = match v {
                Item::Table(x) => Item::Value(Value::InlineTable(x.clone().into_inline_table())),
                other => other.clone(),
            };
            t.insert(k, v);
        }
        array(&mut doc, "preset").push(t);
    }
    format!("# Connection presets of OpenOHL (OHL-Structure › Joint details).\n{doc}")
}

/// Writes `member`'s bolts at `joint` as their places (`bolt_points`:
/// along the member from the joint, across its leg bolted from the heel,
/// m) — a bolt added or taken away by hand; the layout's gauge lines,
/// pitch and end distance go (the places are the bolts now), the bolts'
/// count follows. `other`: both legs bolted, the other leg's bolts as
/// places too (`other_leg_points`, so the layout's bolts there stay;
/// none: those given stay as they are). `bolts`: the bolts' kind to
/// write when the end gives none yet (its diameter: the member's or
/// assumed; none: keep the end's). No places left: the end's bolts go.
pub fn set_bolt_points(
    doc: &mut DocumentMut,
    member: &str,
    joint: &str,
    points: &[[f64; 2]],
    other: Option<&[[f64; 2]]>,
    bolts: Option<&FieldValue>,
) {
    let t = find_or_make(doc, member, joint);
    for k in ["gauge_lines", "gauges", "pitch", "end_distance"] {
        t.remove(k);
    }
    let list = |points: &[[f64; 2]]| {
        let mut a = toml_edit::Array::new();
        for p in points {
            let mut q = toml_edit::Array::new();
            q.push(mm(p[0]));
            q.push(mm(p[1]));
            a.push(Value::Array(q));
        }
        Item::Value(Value::Array(a))
    };
    match other {
        Some([]) => {
            t.remove("other_leg_points");
        }
        Some(o) => {
            t.insert("other_leg_points", list(o));
        }
        None => {}
    }
    let others = t
        .get("other_leg_points")
        .and_then(Item::as_array)
        .map_or(0, toml_edit::Array::len);
    if points.is_empty() {
        t.remove("bolt_points");
    } else {
        t.insert("bolt_points", list(points));
    }
    let count = points.len() + others;
    if count == 0 {
        t.remove("bolts");
        tidy(doc);
        return;
    }
    if let Some(b) = bolts.filter(|_| t.get("bolts").is_none()) {
        t.insert("bolts", Item::Value(b.value()));
    }
    if let Some(b) = t.get_mut("bolts").and_then(Item::as_inline_table_mut) {
        b.insert("count", Value::from(count as i64));
    } else if let Some(b) = t.get_mut("bolts").and_then(Item::as_table_mut) {
        b.insert("count", toml_edit::value(count as i64));
    }
}

/// Plate `id`'s outline written (structure's axes, m): fixed where it is
/// drawn now (around its bolts), to be edited.
pub fn set_plate_outline(
    doc: &mut DocumentMut,
    id: &str,
    outline: &[[f64; 3]],
) -> Result<(), String> {
    if outline.len() < 3 {
        return Err(format!("plate {id}: an outline of three points or more"));
    }
    let t = doc
        .get_mut("plate")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|t| t.get("id").and_then(Item::as_str) == Some(id))
        })
        .ok_or_else(|| format!("no plate {id}"))?;
    let mut a = toml_edit::Array::new();
    for p in outline {
        let mut q = toml_edit::Array::new();
        for v in p {
            q.push(format!("{:.4} m", v));
        }
        a.push(Value::Array(q));
    }
    t.insert("outline", Item::Value(Value::Array(a)));
    Ok(())
}

/// A plate's own bolts onto the joint's leg as [`set_plate_leg_bolts`]
/// writes them (2026-11-19).
#[derive(Debug, Clone, PartialEq)]
pub struct LegBolts<'a> {
    /// The member of the leg at the plate's joint.
    pub member: &'a str,
    /// `long` or `short` (none: worked out).
    pub leg: Option<&'a str>,
    /// On a built-up member: the angle the bolts pass through, by its
    /// place among the section's angles from 1 (2026-12-05, structure file
    /// version 36); none: the angle the plate's first member faces.
    pub angle: Option<u32>,
    /// The bolts' diameter, m.
    pub diameter: f64,
    /// Their grade (none: not given).
    pub grade: Option<&'a str>,
    /// A bolt of the libraries, by id (none: typed only).
    pub bolt: Option<&'a str>,
    /// Each bolt along the member from the work point and across its
    /// flange from the heel, m.
    pub points: &'a [[f64; 2]],
}

/// Plate `id`'s own bolts onto the joint's leg (`[plate.leg_bolts]`,
/// 2026-11-19) given (`Some`, the file raised to version 20; to 36 where
/// they name the angle of a built-up member) or removed (`None`). Refused
/// for a plate not in the file, a member not meeting at the plate's joint,
/// no bolts, or an angle counted from 0.
pub fn set_plate_leg_bolts(
    doc: &mut DocumentMut,
    t: &StructureType,
    id: &str,
    bolts: Option<&LegBolts>,
) -> Result<(), String> {
    let joint = t
        .plates
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.joint.clone())
        .ok_or_else(|| format!("no plate {id}"))?;
    if let Some(b) = bolts {
        if !t
            .members
            .iter()
            .any(|m| m.id == b.member && m.nodes.contains(&joint))
        {
            return Err(format!("{} does not meet at joint {joint}", b.member));
        }
        if b.points.is_empty() {
            return Err(format!(
                "plate {id}: its bolts onto the leg need their places"
            ));
        }
        if b.diameter.is_nan() || b.diameter <= 0.0 {
            return Err(format!("plate {id}: a bolt diameter"));
        }
        if b.angle == Some(0) {
            return Err(format!(
                "plate {id}: the angles of a built-up member are counted from 1"
            ));
        }
    }
    let table = doc
        .get_mut("plate")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|t| t.get("id").and_then(Item::as_str) == Some(id))
        })
        .ok_or_else(|| format!("no plate {id}"))?;
    let Some(b) = bolts else {
        table.remove("leg_bolts");
        return Ok(());
    };
    let mut lb = Table::new();
    lb.insert("member", toml_edit::value(b.member));
    if let Some(l) = b.leg {
        lb.insert("leg", toml_edit::value(l));
    }
    if let Some(k) = b.angle {
        lb.insert("angle", toml_edit::value(i64::from(k)));
    }
    let mut bt = InlineTable::new();
    bt.insert("count", Value::from(b.points.len() as i64));
    if let Some(x) = b.bolt {
        bt.insert("bolt", Value::from(x));
    }
    bt.insert("diameter", mm(b.diameter));
    if let Some(g) = b.grade {
        bt.insert("grade", Value::from(g));
    }
    lb.insert("bolts", Item::Value(Value::InlineTable(bt)));
    let mut a = toml_edit::Array::new();
    for p in b.points {
        let mut q = toml_edit::Array::new();
        q.push(mm(p[0]));
        q.push(mm(p[1]));
        a.push(Value::Array(q));
    }
    lb.insert("bolt_points", Item::Value(Value::Array(a)));
    table.insert("leg_bolts", Item::Table(lb));
    raise_version(
        doc,
        i64::from(if b.angle.is_some() {
            ohl_structures::connections::PLATE_LEG_BOLTS_ANGLE_VERSION
        } else {
            ohl_structures::connections::PLATE_LEG_BOLTS_VERSION
        }),
    );
    Ok(())
}

/// A crossing bolt to write ([`set_crossing`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossingBolt<'a> {
    /// The two members crossing (one piece of each run).
    pub members: [&'a str; 2],
    /// The bolts' count.
    pub count: u32,
    /// The bolts' diameter, m.
    pub diameter: f64,
    /// Their grade, as the standard names it (none: not written).
    pub grade: Option<&'a str>,
    /// The packing between the legs, m (none: the legs touch).
    pub packing: Option<f64>,
}

/// The crossing bolt of `bolt.members` at `joint` (`[[crossing]]`, O44
/// L34 question 77, decided 2026-12-10) given (`Some`: written, the one
/// of the same pair at the joint replaced, the file raised to version 39)
/// or removed (`None`: the one of `members` there). Refused for a joint
/// not in the file, a member not meeting there or not running on through
/// it as one part, the two of one run, no bolt or a packing not above 0.
pub fn set_crossing(
    doc: &mut DocumentMut,
    t: &StructureType,
    joint: &str,
    members: [&str; 2],
    bolt: Option<&CrossingBolt<'_>>,
) -> Result<(), String> {
    let same = |x: &Table| {
        x.get("joint").and_then(Item::as_str) == Some(joint) && {
            let m: Vec<&str> = x
                .get("members")
                .and_then(Item::as_array)
                .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            m.len() == 2 && m.contains(&members[0]) && m.contains(&members[1])
        }
    };
    let Some(b) = bolt else {
        if let Some(a) = doc
            .get_mut("crossing")
            .and_then(Item::as_array_of_tables_mut)
        {
            a.retain(|x| !same(x));
            if a.is_empty() {
                doc.remove("crossing");
            }
        }
        return Ok(());
    };
    if !t.nodes.iter().any(|n| n.id == joint) {
        return Err(format!("no joint {joint}"));
    }
    if b.members != members && b.members != [members[1], members[0]] {
        return Err("the crossing's members differ from the pair named".to_owned());
    }
    for m in members {
        if !t
            .members
            .iter()
            .any(|x| x.id == m && x.nodes.iter().any(|n| n == joint))
        {
            return Err(format!("{m} does not meet at joint {joint}"));
        }
        if t.continuous_with(m, joint).is_none() {
            return Err(format!(
                "{m} does not run on through joint {joint} as one part"
            ));
        }
    }
    if members[0] == members[1] || t.continuous_with(members[0], joint) == Some(members[1]) {
        return Err(format!("{} and {} are one run", members[0], members[1]));
    }
    if b.count == 0 || b.diameter.is_nan() || b.diameter <= 0.0 {
        return Err("a crossing bolt: its count and diameter above 0".to_owned());
    }
    if b.packing.is_some_and(|p| p.is_nan() || p <= 0.0) {
        return Err("a crossing bolt: its packing above 0 (none: the legs touch)".to_owned());
    }
    let mut x = Table::new();
    x.insert("joint", toml_edit::value(joint));
    let mut m = toml_edit::Array::new();
    m.push(members[0]);
    m.push(members[1]);
    x.insert("members", Item::Value(Value::Array(m)));
    let mut bt = InlineTable::new();
    bt.insert("count", Value::from(i64::from(b.count)));
    bt.insert("diameter", mm(b.diameter));
    if let Some(g) = b.grade {
        bt.insert("grade", Value::from(g));
    }
    x.insert("bolts", Item::Value(Value::InlineTable(bt)));
    if let Some(p) = b.packing {
        x.insert("packing", Item::Value(mm(p)));
    }
    // The crossings written last in the file, in their order, the same
    // pair's taken out and this one after them (a run again writes the
    // same file).
    let mut all = toml_edit::ArrayOfTables::new();
    match doc.remove("crossing") {
        Some(Item::ArrayOfTables(old)) => {
            for mut y in old.into_iter().filter(|y| !same(y)) {
                y.set_position(None);
                all.push(y);
            }
        }
        Some(other) => {
            doc.insert("crossing", other);
            return Err("crossing: not a list of tables in the file".to_owned());
        }
        None => {}
    }
    all.push(x);
    doc.insert("crossing", Item::ArrayOfTables(all));
    raise_version(
        doc,
        i64::from(ohl_structures::connections::CROSSING_VERSION),
    );
    Ok(())
}

/// Plate `id`'s outline taken out of the file: drawn round its bolts
/// again (the code's end and edge distances kept).
pub fn clear_plate_outline(doc: &mut DocumentMut, id: &str) -> Result<(), String> {
    let t = doc
        .get_mut("plate")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|t| t.get("id").and_then(Item::as_str) == Some(id))
        })
        .ok_or_else(|| format!("no plate {id}"))?;
    t.remove("outline");
    Ok(())
}

/// Makes `member` run on through `joint` into `onto` as one part (`on`),
/// or bolted again (`!on`: the `continuous` kind removed): both ends
/// written alike, any other `onto` and kind of theirs replaced. Refused
/// when the two cannot be one part
/// ([`StructureType::continuous_problem`]).
pub fn set_continuous(
    doc: &mut DocumentMut,
    t: &StructureType,
    member: &str,
    joint: &str,
    onto: &str,
    on: bool,
) -> Result<(), String> {
    if on {
        if let Some(why) = t.continuous_problem(member, onto, joint) {
            return Err(why);
        }
        for (a, b) in [(member, onto), (onto, member)] {
            let x = find_or_make(doc, a, joint);
            x.insert(
                "kind",
                toml_edit::value(ConnectionKind::Continuous.as_str()),
            );
            x.insert("onto", toml_edit::value(b));
        }
    } else {
        for (a, b) in [(member, onto), (onto, member)] {
            if let Some(x) = find(doc, a, joint)
                && x.get("kind").and_then(Item::as_str) == Some(ConnectionKind::Continuous.as_str())
            {
                x.remove("kind");
                if x.get("onto").and_then(Item::as_str) == Some(b) {
                    x.remove("onto");
                }
            }
        }
        tidy(doc);
    }
    Ok(())
}

/// The ids of the splices in the file.
fn splice_ids(doc: &DocumentMut) -> Vec<String> {
    doc.get("splice")
        .and_then(Item::as_array_of_tables)
        .map(|a| {
            a.iter()
                .filter_map(|t| t.get("id").and_then(Item::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The splice `id`'s table.
fn splice_table<'a>(doc: &'a mut DocumentMut, id: &str) -> Result<&'a mut Table, String> {
    doc.get_mut("splice")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|t| t.get("id").and_then(Item::as_str) == Some(id))
        })
        .ok_or_else(|| format!("no splice {id}"))
}

/// Adds a splice at `joint` joining `members`, with a cover `thickness`
/// m thick on each face (outer and inner: two shear planes) of every leg
/// (`legs`: an angle's long and short; empty: one flat part); each member
/// end there bolts onto it (its `onto`). Its id (`S1`, `S2`…).
pub fn add_splice(
    doc: &mut DocumentMut,
    t: &StructureType,
    joint: &str,
    members: &[String],
    legs: &[CoverLeg],
    thickness: f64,
) -> String {
    let taken: Vec<String> = t
        .splices
        .iter()
        .map(|s| s.id.clone())
        .chain(t.plates.iter().map(|p| p.id.clone()))
        .chain(t.members.iter().map(|m| m.id.clone()))
        .chain(splice_ids(doc))
        .chain(plate_ids(doc))
        .collect();
    let id = match t.splices.last() {
        Some(s) => next_id(taken.iter().map(String::as_str), &s.id),
        None => crate::edits::fresh(taken.iter().map(String::as_str), "S1"),
    };
    let mut x = Table::new();
    x.insert("id", toml_edit::value(id.clone()));
    x.insert("joint", toml_edit::value(joint));
    let mut list = toml_edit::Array::new();
    for m in members {
        list.push(m.as_str());
    }
    x.insert("members", toml_edit::value(list));
    let mut covers = ArrayOfTables::new();
    let legs: Vec<Option<CoverLeg>> = if legs.is_empty() {
        vec![None]
    } else {
        legs.iter().copied().map(Some).collect()
    };
    for leg in legs {
        for face in CoverFace::ALL {
            let mut c = Table::new();
            c.insert("face", toml_edit::value(face.as_str()));
            if let Some(l) = leg {
                c.insert("leg", toml_edit::value(l.as_str()));
            }
            c.insert("thickness", Item::Value(mm(thickness)));
            covers.push(c);
        }
    }
    x.insert("cover", Item::ArrayOfTables(covers));
    array(doc, "splice").push(x);
    for m in members {
        find_or_make(doc, m, joint).insert("onto", toml_edit::value(id.as_str()));
    }
    raise_version(doc, i64::from(CONNECTIONS_VERSION));
    id
}

/// Gives the cover of splice `id` on `face` of `leg` a thickness, m
/// (made when missing), or removes it (`None`).
pub fn set_cover(
    doc: &mut DocumentMut,
    id: &str,
    face: CoverFace,
    leg: Option<CoverLeg>,
    thickness: Option<f64>,
) -> Result<(), String> {
    if thickness.is_some_and(|v| v <= 0.0 || !v.is_finite()) {
        return Err("a cover's thickness above 0".into());
    }
    let s = splice_table(doc, id)?;
    let is = |c: &Table| {
        c.get("face").and_then(Item::as_str) == Some(face.as_str())
            && c.get("leg").and_then(Item::as_str) == leg.map(CoverLeg::as_str)
    };
    if !s.contains_key("cover") {
        s.insert("cover", Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let covers = s
        .get_mut("cover")
        .and_then(Item::as_array_of_tables_mut)
        .ok_or_else(|| format!("splice {id}: its covers unreadable"))?;
    let at = covers.iter().position(&is);
    match (thickness, at) {
        (Some(v), Some(k)) => {
            if let Some(c) = covers.get_mut(k) {
                c.insert("thickness", Item::Value(mm(v)));
            }
        }
        (Some(v), None) => {
            let mut c = Table::new();
            c.insert("face", toml_edit::value(face.as_str()));
            if let Some(l) = leg {
                c.insert("leg", toml_edit::value(l.as_str()));
            }
            c.insert("thickness", Item::Value(mm(v)));
            covers.push(c);
        }
        (None, _) => covers.retain(|c| !is(c)),
    }
    if covers.is_empty() {
        s.remove("cover");
    }
    Ok(())
}

/// Removes splice `id`; the connections onto it lose their `onto`.
pub fn remove_splice(doc: &mut DocumentMut, id: &str) {
    if let Some(a) = doc.get_mut("splice").and_then(Item::as_array_of_tables_mut) {
        a.retain(|t| t.get("id").and_then(Item::as_str) != Some(id));
        if a.is_empty() {
            doc.remove("splice");
        }
    }
    if let Some(a) = doc
        .get_mut("connection")
        .and_then(Item::as_array_of_tables_mut)
    {
        for t in a.iter_mut() {
            for k in ["onto", "other_onto"] {
                if t.get(k).and_then(Item::as_str) == Some(id) {
                    t.remove(k);
                }
            }
        }
    }
    tidy(doc);
}
