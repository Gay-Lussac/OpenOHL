// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The status of each structure and part from two project lines and their
//! difference (roadmap O31 part 2, 2026-12-13): the line as planned (the
//! one the bill is of) compared with another — the line as built, e.g. the
//! main line beside a branch, or a tag or revision. Derived each time from
//! the two bills of parts ([`crate::parts::parts_bill`]) and the two
//! lines' structures, **never stored** (nothing to go stale); no solve.
//!
//! **Structures matched** by their id; a structure of one line whose id
//! the other does not have is matched by place: the one structure of the
//! other line, also unmatched, standing within [`Tolerance::place_m`]
//! (horizontally) — and only when each is the other's only one there.
//! Two or more within the tolerance (on either side) is ambiguous: not
//! matched, read as new and removed (the most material: every part
//! ordered and dismantled), and said. A match by place is said too.
//!
//! **Status** ([`Status`]): *new* (only in the planned line), *removed*
//! (only in the compared line), *type changed* (another type or
//! extension; also when it moved — said), *moved* (the same type and
//! extension, more than the tolerance away or turned by more than
//! [`Tolerance::angle_deg`]), else *existing*.
//!
//! On routes with library sets of their own a structure's type is the version
//! it is counted as ([`crate::versions`]): another version is another type.
//! Not where the parts libraries say what both versions are built from and it
//! is the same: then nothing is said. Where one of them does not have a version
//! of its own entry (counted with the model's parts) the two are not known to
//! be the same, and the type is changed.
//!
//! **What is done with each part** ([`Action`]), per structure and per
//! row of its bill (its source without the count, the assemblies it came
//! through, the part): a new structure's parts are ordered, a removed
//! one's dismantled; a structure whose type changed has its old parts
//! dismantled and its new ones ordered (none re-used: a changed type is a
//! new structure); on an existing structure the parts both lines give are
//! kept, more in the planned line ordered, fewer dismantled; on a moved
//! one the parts both give are re-used (taken down and put up again at
//! the new place), the rest ordered or dismantled.
//!
//! The planned line's parts are the kept, re-used and ordered rows; the
//! compared line's the kept, re-used and dismantled ones — each row from
//! its own line's bill (its source, description and mass), every note of
//! both bills kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use ohl_core::text::csv_field;
use ohl_line::Line;
use serde::Serialize;

use crate::parts::{Note, PartRow, PartsBill, quantity_text};

/// A quantity below this is none (what is left of two equal sums).
const NOTHING: f64 = 1e-9;

/// How close two structures stand to be at the same place.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Tolerance {
    /// Horizontal distance, m: two structures of the same id further apart
    /// moved; a structure whose id the other line does not have matched
    /// with the one structure of the other line within it.
    pub place_m: f64,
    /// Turned by more than this, degrees: moved.
    pub angle_deg: f64,
}

impl Default for Tolerance {
    /// 0.5 m and 1°: set-out and survey differences of an existing
    /// structure are well below; a structure moved is moved by metres.
    fn default() -> Self {
        Self {
            place_m: 0.5,
            angle_deg: 1.0,
        }
    }
}

impl Tolerance {
    /// Refuses a tolerance below 0 or not a number.
    pub fn check(&self) -> Result<(), String> {
        if !(self.place_m.is_finite() && self.place_m >= 0.0) {
            return Err(format!(
                "place tolerance {}: give 0 m or more",
                self.place_m
            ));
        }
        if !(self.angle_deg.is_finite() && self.angle_deg >= 0.0) {
            return Err(format!(
                "angle tolerance {}: give 0° or more",
                self.angle_deg
            ));
        }
        Ok(())
    }
}

/// A structure's status: what happens to it between the compared line
/// (as built) and the planned one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Only in the planned line: built new.
    New,
    /// In both, the same type and extension at the same place.
    Existing,
    /// In both, the same type and extension, at another place or turned.
    Moved,
    /// In both, another type, version of it or extension (perhaps also moved).
    TypeChanged,
    /// Only in the compared line: taken down.
    Removed,
}

impl Status {
    /// Every status, in the order the bill lists them.
    pub const ALL: [Status; 5] = [
        Status::New,
        Status::Existing,
        Status::Moved,
        Status::TypeChanged,
        Status::Removed,
    ];

    /// In words (`type changed`).
    pub fn words(self) -> &'static str {
        match self {
            Status::New => "new",
            Status::Existing => "existing",
            Status::Moved => "moved",
            Status::TypeChanged => "type changed",
            Status::Removed => "removed",
        }
    }

    /// As written in the exports and given to `ohl parts --status`
    /// (`type_changed`).
    pub fn key(self) -> &'static str {
        match self {
            Status::TypeChanged => "type_changed",
            other => other.words(),
        }
    }

    /// From its key or its words.
    pub fn parse(text: &str) -> Option<Status> {
        let t = text.trim().replace(['-', ' '], "_");
        Status::ALL.into_iter().find(|s| s.key() == t)
    }
}

/// What is done with a part on a structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// To order and put up: in the planned line only.
    Order,
    /// To take down: in the compared line only.
    Dismantle,
    /// Taken down and put up again at the structure's new place.
    Reuse,
    /// Stays as it is.
    Keep,
}

impl Action {
    /// Every action, in the order the bill lists them.
    pub const ALL: [Action; 4] = [
        Action::Order,
        Action::Dismantle,
        Action::Reuse,
        Action::Keep,
    ];

    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Action::Order => "order",
            Action::Dismantle => "dismantle",
            Action::Reuse => "re-use",
            Action::Keep => "keep",
        }
    }

    /// As written in the exports (`reuse`).
    pub fn key(self) -> &'static str {
        match self {
            Action::Reuse => "reuse",
            other => other.words(),
        }
    }
}

/// How a structure was matched with one of the compared line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchedBy {
    /// The same id.
    Id,
    /// Another id, the one structure within the place tolerance.
    Place,
}

/// A structure of either line and its status.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StructureStatus {
    /// Its id in the planned line (a removed one: in the compared line).
    pub structure: String,
    /// Its id in the compared line, when matched by place (another id).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compared: Option<String>,
    /// Its status.
    pub status: Status,
    /// How it was matched (none: new or removed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_by: Option<MatchedBy>,
    /// How far it moved, horizontally, m (matched).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_m: Option<f64>,
    /// How far it turned, degrees (matched; −180 to 180).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turned_deg: Option<f64>,
    /// Its type and extension in the compared line (`type-02 +3`; the version
    /// of the type it is counted as; as [`Self::after`] where the two versions
    /// are built from the same parts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Its type and extension in the planned line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Its routes (a removed one's in the compared line).
    pub routes: Vec<String>,
}

impl StructureStatus {
    /// Its status in words, with what changed beyond `tol`: `type changed
    /// (was T4-old): type-03 → type-02, moved 12.00 m, turned 5.0°`.
    pub fn words(&self, tol: Tolerance) -> String {
        let mut what = self.status.words().to_owned();
        if let Some(c) = &self.compared {
            let _ = write!(what, " (was {c})");
        }
        if let (Some(b), Some(a)) = (&self.before, &self.after)
            && b != a
        {
            let _ = write!(what, ": {b} ➡ {a}");
        }
        if let Some(m) = self.moved_m.filter(|m| *m > tol.place_m) {
            let _ = write!(what, ", moved {m:.2} m");
        }
        if let Some(t) = self.turned_deg.filter(|t| t.abs() > tol.angle_deg) {
            let _ = write!(what, ", turned {t:.1}°");
        }
        what
    }
}

/// One row of the difference: a part on a structure, from one source,
/// and what is done with it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatusRow {
    /// The structure ([`StructureStatus::structure`]).
    pub structure: String,
    /// Its id in the compared line when another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compared: Option<String>,
    /// Its status.
    pub status: Status,
    /// What is done with the part.
    pub action: Action,
    /// Its routes.
    pub routes: Vec<String>,
    /// Where the part comes from (as the bill of its line says it: the
    /// planned line's, else the compared line's).
    pub source: String,
    /// The assemblies it came through, outermost first.
    pub via: Vec<String>,
    /// The part's id.
    pub part: String,
    /// Its description.
    pub description: String,
    /// Its unit.
    pub unit: String,
    /// How many, in its unit.
    pub quantity: f64,
    /// Their mass, kg (none: none given).
    pub mass_kg: Option<f64>,
    /// The part is not in the library.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub missing: bool,
}

/// One part added up over the structures for one action.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActionTotal {
    /// What is done with it.
    pub action: Action,
    /// The part's id.
    pub part: String,
    /// Its description.
    pub description: String,
    /// Its unit.
    pub unit: String,
    /// How many, in its unit.
    pub quantity: f64,
    /// Their mass, kg (none: a row has none).
    pub mass_kg: Option<f64>,
    /// The structures, in the bill's order.
    pub structures: Vec<String>,
    /// The part's free keys.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, String>,
    /// The part is not in the library.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub missing: bool,
}

/// The difference of two lines' bills of parts: each structure's status,
/// each part's action, totals per action and part.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DifferenceBill {
    /// The planned line's name.
    pub line: String,
    /// What it is compared with (a project line, a tag, a revision, a
    /// file), in words.
    pub compared_with: String,
    /// `line`, `route <id>` or `structures`.
    pub scope: String,
    /// The tolerances the structures were matched by.
    pub tolerance: Tolerance,
    /// The planned line's parts library (its files).
    pub library: Vec<String>,
    /// The compared line's parts library.
    pub compared_library: Vec<String>,
    /// Every structure of both lines: the planned line's in its order, then
    /// the removed ones in the compared line's.
    pub structures: Vec<StructureStatus>,
    /// Every row, structure by structure in that order.
    pub rows: Vec<StatusRow>,
    /// Per action and part.
    pub totals: Vec<ActionTotal>,
    /// The notes of both bills (the compared one's marked) and of the
    /// matching.
    pub notes: Vec<Note>,
    /// The key names (the exports' key columns).
    #[serde(skip)]
    pub key_names: Vec<String>,
    /// Every part's keys.
    #[serde(skip)]
    keys: BTreeMap<String, BTreeMap<String, String>>,
}

/// The type of `s` as it is counted in `bill` (its version's id) and its
/// extension, in words; none: no type.
fn kind(bill: &PartsBill, s: &ohl_line::Structure) -> Option<String> {
    let t = (bill.types.get(&s.id).map(|t| &t.id)).or(s.structure_type.as_ref())?;
    Some(match &s.extension {
        Some(e) => format!("{t} {e}"),
        None => t.clone(),
    })
}

/// How the types of a structure in the two lines compare.
#[derive(Clone, Copy, PartialEq)]
enum Types {
    /// The same type or version, and the same extension.
    Same,
    /// Two versions of one type, known to be built from the same parts.
    SameParts,
    /// Another type, extension or version.
    Other,
}

/// How the type of `s` in the bill `a` (its rows `rows_a`) compares with that of
/// `o` in `b`.
fn types(
    (s, a, rows_a): (&ohl_line::Structure, &PartsBill, &[&PartRow]),
    (o, b, rows_b): (&ohl_line::Structure, &PartsBill, &[&PartRow]),
) -> Types {
    if (&s.structure_type, &s.extension) != (&o.structure_type, &o.extension) {
        return Types::Other;
    }
    let (Some(x), Some(y)) = (a.types.get(&s.id), b.types.get(&o.id)) else {
        return Types::Same;
    };
    if x.id == y.id {
        return Types::Same;
    }
    // (The type's own parts, not its strings': those are compared row by row.)
    let own = |rows: &[&PartRow]| -> BTreeMap<(String, Vec<String>, String), f64> {
        let of_type: Vec<&PartRow> = (rows.iter().copied())
            .filter(|r| r.source_key.starts_with("structure type "))
            .collect();
        (keyed(&of_type).into_iter())
            .map(|((source, via, part), q, _)| ((source.into(), via.into(), part.into()), q))
            .collect()
    };
    let (p, q) = (own(rows_a), own(rows_b));
    let same = p.len() == q.len()
        && (p.iter()).all(|(k, n)| q.get(k).is_some_and(|m| (n - m).abs() <= NOTHING));
    match x.parts_known && y.parts_known && same {
        true => Types::SameParts,
        false => Types::Other,
    }
}

/// The angle `a − b` in degrees, −180 to 180.
fn turned(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// The horizontal distance of two structures, m.
fn apart(a: &ohl_line::Structure, b: &ohl_line::Structure) -> f64 {
    (a.position[0] - b.position[0]).hypot(a.position[1] - b.position[1])
}

/// The structures of `line` matched with those of `other`: by id, else by
/// place (one each way within `tol`); `(planned index, compared index,
/// how)`, and the notes of ambiguous places.
fn matches(
    planned: &Line,
    compared: &Line,
    tol: Tolerance,
    other: &str,
) -> (Vec<(usize, usize, MatchedBy)>, Vec<Note>) {
    let by_id: BTreeMap<&str, usize> = compared
        .structures
        .iter()
        .enumerate()
        .map(|(k, s)| (s.id.as_str(), k))
        .collect();
    let mut out = Vec::new();
    let mut taken = vec![false; compared.structures.len()];
    let mut alone = Vec::new();
    for (k, s) in planned.structures.iter().enumerate() {
        match by_id.get(s.id.as_str()) {
            Some(&c) => {
                out.push((k, c, MatchedBy::Id));
                taken[c] = true;
            }
            None => alone.push(k),
        }
    }
    let left: Vec<usize> = (0..compared.structures.len())
        .filter(|c| !taken[*c])
        .collect();
    // Within the tolerance of each other: those left on both sides only
    // (a few, as a rule: a pair each, no index needed).
    let near = |k: usize| -> Vec<usize> {
        left.iter()
            .copied()
            .filter(|&c| apart(&planned.structures[k], &compared.structures[c]) <= tol.place_m)
            .collect()
    };
    let mut near_compared: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut near_planned: Vec<(usize, Vec<usize>)> = Vec::new();
    for &k in &alone {
        let n = near(k);
        for &c in &n {
            near_compared.entry(c).or_default().push(k);
        }
        near_planned.push((k, n));
    }
    let mut notes = Vec::new();
    let words = |ids: Vec<&str>| ids.join(" and ");
    for (k, n) in near_planned {
        let p = &planned.structures[k];
        match n.as_slice() {
            [] => {}
            [c] if near_compared[c].len() == 1 => out.push((k, *c, MatchedBy::Place)),
            _ => {
                let mut theirs: Vec<&str> = n
                    .iter()
                    .map(|c| compared.structures[*c].id.as_str())
                    .collect();
                if n.len() == 1 {
                    // One near it, but that one has others near too.
                    let ours: Vec<&str> = near_compared[&n[0]]
                        .iter()
                        .map(|q| planned.structures[*q].id.as_str())
                        .collect();
                    theirs = vec![compared.structures[n[0]].id.as_str()];
                    notes.push(Note {
                        structure: Some(p.id.clone()),
                        text: format!(
                            "{}: {} of {other} stands within {} m of {}: not matched by place \
                             (ambiguous), read as new and removed — every part ordered and \
                             dismantled",
                            p.id,
                            words(theirs),
                            tol.place_m,
                            words(ours),
                        ),
                    });
                } else {
                    theirs.sort_unstable();
                    notes.push(Note {
                        structure: Some(p.id.clone()),
                        text: format!(
                            "{}: {} of {other} stand within {} m of it: not matched by place \
                             (ambiguous), read as new and removed — every part ordered and \
                             dismantled",
                            p.id,
                            words(theirs),
                            tol.place_m,
                        ),
                    });
                }
            }
        }
    }
    (out, notes)
}

/// The rows of each structure of a bill, by structure id.
fn by_structure(bill: &PartsBill) -> BTreeMap<&str, Vec<&PartRow>> {
    let mut out: BTreeMap<&str, Vec<&PartRow>> = BTreeMap::new();
    for r in &bill.rows {
        out.entry(r.structure.as_str()).or_default().push(r);
    }
    out
}

/// A structure's rows added up by (source without the count, via, part),
/// in their order: quantity and mass per unit (none: none given) and the
/// first row.
type Keyed<'a> = Vec<((&'a str, &'a [String], &'a str), f64, &'a PartRow)>;

fn keyed<'a>(rows: &[&'a PartRow]) -> Keyed<'a> {
    let mut out: Keyed<'a> = Vec::new();
    for r in rows {
        let key = (r.source_key.as_str(), r.via.as_slice(), r.part.as_str());
        match out.iter_mut().find(|(k, _, _)| *k == key) {
            Some((_, q, _)) => *q += r.quantity,
            None => out.push((key, r.quantity, r)),
        }
    }
    out
}

/// The mass of `quantity` of the part of `row` (none: the row gives none).
fn mass_of(row: &PartRow, quantity: f64) -> Option<f64> {
    row.mass_kg.map(|m| {
        if row.quantity > 0.0 {
            m / row.quantity * quantity
        } else {
            0.0
        }
    })
}

/// The difference of the planned line `planned` (its bill `planned_bill`)
/// and the line it is compared with, `compared` (its bill
/// `compared_bill`, named `compared_with` in the notes): every
/// structure's status, every part's action, totals per action and part
/// (see the module). Both lines as resolved for their bills.
///
/// Expected cost: linear in the structures and rows of both bills, and
/// the structures whose id the other line lacks once against each other
/// (a few, as a rule); no solve.
pub fn difference(
    planned: &Line,
    planned_bill: &PartsBill,
    compared: &Line,
    compared_bill: &PartsBill,
    compared_with: &str,
    tol: Tolerance,
) -> DifferenceBill {
    let (pairs, mut match_notes) = matches(planned, compared, tol, compared_with);
    let ours = by_structure(planned_bill);
    let theirs = by_structure(compared_bill);
    let routes = planned.structure_routes();
    let their_routes = compared.structure_routes();
    let mut of_planned: BTreeMap<usize, (usize, MatchedBy)> = BTreeMap::new();
    let mut matched_compared = vec![false; compared.structures.len()];
    for (k, c, how) in pairs {
        of_planned.insert(k, (c, how));
        matched_compared[c] = true;
    }
    let mut structures = Vec::new();
    let mut rows = Vec::new();
    let empty: Vec<&PartRow> = Vec::new();
    let push = |rows: &mut Vec<StatusRow>,
                st: &StructureStatus,
                action: Action,
                r: &PartRow,
                quantity: f64| {
        rows.push(StatusRow {
            structure: st.structure.clone(),
            compared: st.compared.clone(),
            status: st.status,
            action,
            routes: st.routes.clone(),
            source: r.source.clone(),
            via: r.via.clone(),
            part: r.part.clone(),
            description: r.description.clone(),
            unit: r.unit.clone(),
            quantity,
            mass_kg: mass_of(r, quantity),
            missing: r.missing,
        });
    };
    for (k, s) in planned.structures.iter().enumerate() {
        let our_rows = ours.get(s.id.as_str()).unwrap_or(&empty);
        let routes = routes.get(&s.id).cloned().unwrap_or_default();
        let after = kind(planned_bill, s);
        let Some(&(c, how)) = of_planned.get(&k) else {
            let st = StructureStatus {
                structure: s.id.clone(),
                compared: None,
                status: Status::New,
                matched_by: None,
                moved_m: None,
                turned_deg: None,
                before: None,
                after,
                routes,
            };
            for r in our_rows {
                push(&mut rows, &st, Action::Order, r, r.quantity);
            }
            structures.push(st);
            continue;
        };
        let o = &compared.structures[c];
        let moved = apart(s, o);
        let turn = turned(s.orientation_deg, o.orientation_deg);
        let their_rows = theirs.get(o.id.as_str()).unwrap_or(&empty);
        let types = types((s, planned_bill, our_rows), (o, compared_bill, their_rows));
        // (Two versions of the same parts: nothing is said of them.)
        let before = match types {
            Types::SameParts => after.clone(),
            _ => kind(compared_bill, o),
        };
        let status = if types == Types::Other {
            Status::TypeChanged
        } else if moved > tol.place_m || turn.abs() > tol.angle_deg {
            Status::Moved
        } else {
            Status::Existing
        };
        let st = StructureStatus {
            structure: s.id.clone(),
            compared: (o.id != s.id).then(|| o.id.clone()),
            status,
            matched_by: Some(how),
            moved_m: Some(moved),
            turned_deg: Some(turn),
            before,
            after,
            routes,
        };
        if how == MatchedBy::Place {
            match_notes.push(Note {
                structure: Some(s.id.clone()),
                text: format!(
                    "{}: matched by place with {} of {compared_with} ({moved:.2} m apart): \
                     read as the same structure, renumbered",
                    s.id, o.id
                ),
            });
        }
        if status == Status::TypeChanged {
            for r in their_rows {
                push(&mut rows, &st, Action::Dismantle, r, r.quantity);
            }
            for r in our_rows {
                push(&mut rows, &st, Action::Order, r, r.quantity);
            }
        } else {
            let common_action = if status == Status::Moved {
                Action::Reuse
            } else {
                Action::Keep
            };
            let a = keyed(our_rows);
            let b = keyed(their_rows);
            for (key, qa, r) in &a {
                let qb = b
                    .iter()
                    .find(|(k, _, _)| k == key)
                    .map_or(0.0, |(_, q, _)| *q);
                let common = qa.min(qb);
                if common > NOTHING {
                    push(&mut rows, &st, common_action, r, common);
                }
                if qa - common > NOTHING {
                    push(&mut rows, &st, Action::Order, r, qa - common);
                }
            }
            for (key, qb, r) in &b {
                let qa = a
                    .iter()
                    .find(|(k, _, _)| k == key)
                    .map_or(0.0, |(_, q, _)| *q);
                if qb - qa.min(*qb) > NOTHING {
                    push(&mut rows, &st, Action::Dismantle, r, qb - qa.min(*qb));
                }
            }
        }
        structures.push(st);
    }
    for (c, o) in compared.structures.iter().enumerate() {
        if matched_compared[c] {
            continue;
        }
        let st = StructureStatus {
            structure: o.id.clone(),
            compared: None,
            status: Status::Removed,
            matched_by: None,
            moved_m: None,
            turned_deg: None,
            before: kind(compared_bill, o),
            after: None,
            routes: their_routes.get(&o.id).cloned().unwrap_or_default(),
        };
        for r in theirs.get(o.id.as_str()).unwrap_or(&empty) {
            push(&mut rows, &st, Action::Dismantle, r, r.quantity);
        }
        structures.push(st);
    }
    let mut notes = planned_bill.notes.clone();
    notes.extend(compared_bill.notes.iter().map(|n| Note {
        structure: n.structure.clone(),
        text: format!("{compared_with}: {}", n.text),
    }));
    notes.extend(match_notes);
    let mut keys = compared_bill.keys.clone();
    keys.extend(planned_bill.keys.clone());
    let mut key_names: BTreeSet<String> = planned_bill.key_names.iter().cloned().collect();
    key_names.extend(compared_bill.key_names.iter().cloned());
    let mut bill = DifferenceBill {
        line: planned_bill.line.clone(),
        compared_with: compared_with.to_owned(),
        scope: "line".into(),
        tolerance: tol,
        library: planned_bill.library.clone(),
        compared_library: compared_bill.library.clone(),
        structures,
        rows,
        totals: Vec::new(),
        notes,
        key_names: key_names.into_iter().collect(),
        keys,
    };
    bill.add_up();
    bill
}

impl DifferenceBill {
    /// The totals made again from the rows: per action (in
    /// [`Action::ALL`]'s order), per part (by id).
    fn add_up(&mut self) {
        let mut totals: BTreeMap<(Action, String), ActionTotal> = BTreeMap::new();
        for r in &self.rows {
            let t = totals
                .entry((r.action, r.part.clone()))
                .or_insert_with(|| ActionTotal {
                    action: r.action,
                    part: r.part.clone(),
                    description: r.description.clone(),
                    unit: r.unit.clone(),
                    quantity: 0.0,
                    mass_kg: Some(0.0),
                    structures: Vec::new(),
                    keys: self.keys.get(&r.part).cloned().unwrap_or_default(),
                    missing: r.missing,
                });
            t.quantity += r.quantity;
            t.mass_kg = match (t.mass_kg, r.mass_kg) {
                (Some(a), Some(b)) => Some(a + b),
                _ => None,
            };
            if t.structures.last() != Some(&r.structure) {
                t.structures.push(r.structure.clone());
            }
        }
        self.totals = totals.into_values().collect();
    }

    /// The structures whose status is one of `statuses`, as a bill of
    /// their own (their rows and notes, totals again): a bill per status.
    pub fn only_statuses(&self, statuses: &[Status]) -> Self {
        let ids: BTreeSet<String> = self
            .structures
            .iter()
            .filter(|s| statuses.contains(&s.status))
            .flat_map(|s| std::iter::once(s.structure.clone()).chain(s.compared.clone()))
            .collect();
        let words: Vec<&str> = statuses.iter().map(|s| s.words()).collect();
        let scope = format!("{}, {}", self.scope, words.join(" or "));
        self.only(scope, |s| statuses.contains(&s.status), &ids)
    }

    /// The structures on `route` (a planned structure on the planned
    /// line's routes, a removed one on the compared line's).
    pub fn for_route(&self, route: &str) -> Self {
        let on = |s: &StructureStatus| s.routes.iter().any(|r| r == route);
        let ids: BTreeSet<String> = self
            .structures
            .iter()
            .filter(|s| on(s))
            .flat_map(|s| std::iter::once(s.structure.clone()).chain(s.compared.clone()))
            .collect();
        self.only(format!("route {route}"), on, &ids)
    }

    /// The structures `ids` (an id of either line).
    pub fn for_structures(&self, ids: &[String]) -> Self {
        let given: BTreeSet<&String> = ids.iter().collect();
        let keep = |s: &StructureStatus| {
            given.contains(&s.structure) || s.compared.as_ref().is_some_and(|c| given.contains(c))
        };
        let ids: BTreeSet<String> = self
            .structures
            .iter()
            .filter(|s| keep(s))
            .flat_map(|s| std::iter::once(s.structure.clone()).chain(s.compared.clone()))
            .collect();
        self.only("structures".into(), keep, &ids)
    }

    /// The structures `keep` says, their rows and notes (the bill's own
    /// too), totals again.
    fn only(
        &self,
        scope: String,
        keep: impl Fn(&StructureStatus) -> bool,
        ids: &BTreeSet<String>,
    ) -> Self {
        let mut out = self.clone();
        out.scope = scope;
        out.structures.retain(&keep);
        let kept: BTreeSet<&str> = out
            .structures
            .iter()
            .map(|s| s.structure.as_str())
            .collect();
        out.rows.retain(|r| kept.contains(r.structure.as_str()));
        out.notes
            .retain(|n| n.structure.as_ref().is_none_or(|s| ids.contains(s)));
        out.add_up();
        out
    }

    /// How many structures have each status (every status, in
    /// [`Status::ALL`]'s order).
    pub fn counts(&self) -> Vec<(Status, usize)> {
        Status::ALL
            .into_iter()
            .map(|st| {
                (
                    st,
                    self.structures.iter().filter(|s| s.status == st).count(),
                )
            })
            .collect()
    }

    /// The counts in words: `2 new, 5 existing, 1 moved, 1 type changed,
    /// 1 removed`.
    pub fn counts_text(&self) -> String {
        self.counts()
            .iter()
            .map(|(s, n)| format!("{n} {}", s.words()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The mass of each action, kg, and the parts counted without a mass
    /// (every action, in [`Action::ALL`]'s order).
    pub fn masses(&self) -> Vec<(Action, f64, Vec<String>)> {
        Action::ALL
            .into_iter()
            .map(|a| {
                let mut kg = 0.0;
                let mut without = Vec::new();
                for t in self.totals.iter().filter(|t| t.action == a) {
                    match t.mass_kg {
                        Some(m) => kg += m,
                        None => without.push(t.part.clone()),
                    }
                }
                (a, kg, without)
            })
            .collect()
    }

    fn key_cells(&self, keys: &BTreeMap<String, String>) -> String {
        self.key_names
            .iter()
            .map(|k| format!(",{}", csv_field(keys.get(k).map_or("", String::as_str))))
            .collect()
    }

    fn key_header(&self) -> String {
        self.key_names
            .iter()
            .map(|k| format!(",{}", csv_field(&format!("key:{k}"))))
            .collect()
    }

    /// The header of [`DifferenceBill::structures_csv`].
    pub const STRUCTURES_HEADER: &'static str =
        "structure,compared_structure,status,matched_by,moved_m,turned_deg,before,after,routes";

    /// The header of [`DifferenceBill::rows_csv`] before the key columns.
    pub const ROWS_HEADER: &'static str = "structure,compared_structure,status,action,routes,\
source,via,part,description,unit,quantity,mass_kg,missing";

    /// The header of [`DifferenceBill::totals_csv`] before the key
    /// columns.
    pub const TOTALS_HEADER: &'static str =
        "action,part,description,unit,quantity,mass_kg,structures,structure_ids,missing";

    /// Each structure's status as CSV (moved to the centimetre, turned to
    /// the tenth of a degree), then the notes, each a row `# note`.
    pub fn structures_csv(&self) -> String {
        let mut out = format!("{}\n", Self::STRUCTURES_HEADER);
        for s in &self.structures {
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{}",
                csv_field(&s.structure),
                csv_field(s.compared.as_deref().unwrap_or("")),
                s.status.key(),
                match s.matched_by {
                    Some(MatchedBy::Id) => "id",
                    Some(MatchedBy::Place) => "place",
                    None => "",
                },
                s.moved_m.map_or(String::new(), |m| format!("{m:.2}")),
                s.turned_deg.map_or(String::new(), |d| format!("{d:.1}")),
                csv_field(s.before.as_deref().unwrap_or("")),
                csv_field(s.after.as_deref().unwrap_or("")),
                csv_field(&s.routes.join(";")),
            );
        }
        self.notes_csv(&mut out);
        out
    }

    /// Every row as CSV: a part on a structure, its status and action,
    /// its source, the part's keys in `key:<name>` columns. Then the
    /// notes.
    pub fn rows_csv(&self) -> String {
        let mut out = format!("{}{}\n", Self::ROWS_HEADER, self.key_header());
        for r in &self.rows {
            let keys = self.keys.get(&r.part).cloned().unwrap_or_default();
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{},{},{}{}",
                csv_field(&r.structure),
                csv_field(r.compared.as_deref().unwrap_or("")),
                r.status.key(),
                r.action.key(),
                csv_field(&r.routes.join(";")),
                csv_field(&r.source),
                csv_field(&r.via.join(";")),
                csv_field(&r.part),
                csv_field(&r.description),
                csv_field(&r.unit),
                quantity_text(r.quantity),
                r.mass_kg.map_or(String::new(), |m| format!("{m:.3}")),
                if r.missing { "yes" } else { "" },
                self.key_cells(&keys),
            );
        }
        self.notes_csv(&mut out);
        out
    }

    /// The totals per action and part as CSV — what to order, to
    /// dismantle, to re-use and what is kept — the part's keys in
    /// `key:<name>` columns. Then the notes.
    pub fn totals_csv(&self) -> String {
        let mut out = format!("{}{}\n", Self::TOTALS_HEADER, self.key_header());
        for t in &self.totals {
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{}{}",
                t.action.key(),
                csv_field(&t.part),
                csv_field(&t.description),
                csv_field(&t.unit),
                quantity_text(t.quantity),
                t.mass_kg.map_or(String::new(), |m| format!("{m:.3}")),
                t.structures.len(),
                csv_field(&t.structures.join(";")),
                if t.missing { "yes" } else { "" },
                self.key_cells(&t.keys),
            );
        }
        self.notes_csv(&mut out);
        out
    }

    fn notes_csv(&self, out: &mut String) {
        crate::notes_csv(out, self.notes.iter().map(|n| n.text.clone()));
    }

    /// The comparison part of the exchange file
    /// ([`crate::parts::Exchange::compared`]).
    pub fn exchange(&self) -> ComparedExchange<'_> {
        ComparedExchange {
            with: &self.compared_with,
            scope: &self.scope,
            tolerance_m: self.tolerance.place_m,
            angle_tolerance_deg: self.tolerance.angle_deg,
            library: &self.compared_library,
            structures: &self.structures,
            totals: &self.totals,
            rows: &self.rows,
            notes: &self.notes,
        }
    }

    /// A text table: the counts per status, the totals per action, the
    /// masses and the notes.
    pub fn text(&self) -> String {
        let lib = |l: &[String]| {
            if l.is_empty() {
                "no parts library".to_owned()
            } else {
                l.join(", ")
            }
        };
        let mut out = format!(
            "Difference of the parts of {} ({}) and {} (from {}; compared: {})\n\
             same place within {} m and {}°\n{}\n",
            self.line,
            self.scope,
            self.compared_with,
            lib(&self.library),
            lib(&self.compared_library),
            self.tolerance.place_m,
            self.tolerance.angle_deg,
            self.counts_text(),
        );
        let w = self
            .totals
            .iter()
            .map(|t| t.part.chars().count())
            .max()
            .unwrap_or(4)
            .max(4);
        for (a, kg, without) in self.masses() {
            let these: Vec<&ActionTotal> = self.totals.iter().filter(|t| t.action == a).collect();
            if these.is_empty() {
                continue;
            }
            let _ = writeln!(out, "{}:", a.words());
            for t in these {
                let _ = writeln!(
                    out,
                    "  {:<w$}  {:>12}  {:<5}  {:>10}  {:>4}  {}",
                    t.part,
                    quantity_text(t.quantity),
                    t.unit,
                    t.mass_kg.map_or("—".into(), |m| format!("{m:.1}")),
                    t.structures.len(),
                    t.description
                );
            }
            let _ = write!(out, "  mass {kg:.1} kg");
            if !without.is_empty() {
                let _ = write!(out, " (without {}: no mass given)", without.join(", "));
            }
            out.push('\n');
        }
        for n in &self.notes {
            let _ = writeln!(out, "note: {}", n.text);
        }
        out
    }
}

/// The comparison in the exchange file (`compared`, version 2).
#[derive(Debug, Serialize)]
pub struct ComparedExchange<'a> {
    /// What the line is compared with.
    pub with: &'a str,
    /// `line`, `route <id>`, `structures`, a status kept.
    pub scope: &'a str,
    /// [`Tolerance::place_m`].
    pub tolerance_m: f64,
    /// [`Tolerance::angle_deg`].
    pub angle_tolerance_deg: f64,
    /// The compared line's parts library.
    pub library: &'a [String],
    /// Each structure's status.
    pub structures: &'a [StructureStatus],
    /// Per action and part.
    pub totals: &'a [ActionTotal],
    /// Per part, structure, source and action.
    pub rows: &'a [StatusRow],
    /// Both bills' notes and the matching's.
    pub notes: &'a [Note],
}

#[cfg(test)]
#[path = "parts_status_tests.rs"]
mod tests;
