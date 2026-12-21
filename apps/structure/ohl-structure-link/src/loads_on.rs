// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The load table of a structure whose sections were changed**
//! (2026-12-21). Built, in active development, not approved yet.
//!
//! The rows of a load table on the members — the wind on the body, the
//! ice, the snow — are worked out from the sections the members had when
//! the table was made: a wider angle takes more wind, a member without a
//! section none at all (a row without a value, left out). A tool that
//! changes the sections and then says a usage (Choose the members, Create
//! the members from the outline, level 2 to 4, the layout's bigger
//! members) must take these loads of the sections it chose, or the usage
//! it says is not the one Results gives for the same file: before, it took
//! the old ones (not on the safe side; with a created structure the wind
//! on the body was missing).
//!
//! [`table_on`] gives that table: every row on the members worked out
//! again from the recipes for the structure as it is now, at its place in
//! the table; a value typed by hand stays as typed
//! ([`ohl_structure_loads::Source::Typed`]); every other row (the wires',
//! points') is as given. The members' own weight is not in the table: each
//! solve takes it from the sections it solves with. An extension's own
//! members take their loads in the solve itself.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structure_loads::{At, LineValues, LoadCaseRecipe, LoadRow, LoadTable, Source};
use ohl_structures::StructureType;

/// Whether `r` is a row worked out from the members' sections (typed over
/// or not): on a member, or a gusset plate's wind at its joint.
fn on_sections(r: &LoadRow) -> bool {
    r.at == At::Member || matches!(r.source, Source::Wind | Source::Ice | Source::Snow)
}

/// The rows of `table` typed by hand on members (they stay as typed
/// whatever the sections).
pub fn typed_on_members(table: &LoadTable) -> usize {
    table
        .rows
        .iter()
        .filter(|r| r.at == At::Member && r.source == Source::Typed)
        .count()
}

/// Whether the recipes put any load on the members: their rows change with
/// the sections.
pub fn has_loads_on_members(recipes: &[LoadCaseRecipe]) -> bool {
    recipes.iter().any(ohl_structure_loads::needs_members)
}

/// `table` for the structure `t` (`text`: its file as it is now) — see the
/// [module](self). `recipes`: those the table was made of, the line's
/// pressures written in ([`ohl_structure_loads::resolve_line_pressures`]).
///
/// Expected cost: the model built once and the member wind of every case
/// (some milliseconds for a few hundred members, less than the solve of
/// the cases); nothing without a load on the members.
pub fn table_on<'a>(
    table: &'a LoadTable,
    recipes: &[LoadCaseRecipe],
    t: &StructureType,
    text: &str,
    dir: Option<&Path>,
    sections: &SectionLibrary,
) -> Cow<'a, LoadTable> {
    let cases: HashSet<&str> = table.rows.iter().map(|r| r.case.as_str()).collect();
    let on_members: Vec<LoadCaseRecipe> = recipes
        .iter()
        .filter(|c| cases.contains(c.name.as_str()) && ohl_structure_loads::needs_members(c))
        .cloned()
        .collect();
    if on_members.is_empty() {
        return Cow::Borrowed(table);
    }
    let areas = crate::SectionAreas::new(t, text, dir, sections);
    let now =
        ohl_structure_loads::evaluate_with_areas(&on_members, t, &LineValues::default(), &areas);
    // Per load of a case its rows as they are now, and those given (on a
    // member or not, its name).
    type Load<'b> = (&'b str, Option<usize>);
    let mut fresh: HashMap<Load, Vec<&LoadRow>> = HashMap::new();
    for r in now.rows.iter().filter(|r| on_sections(r)) {
        fresh.entry((&r.case, r.load)).or_default().push(r);
    }
    let mut given: HashMap<Load, HashMap<(bool, &str), &LoadRow>> = HashMap::new();
    for r in &table.rows {
        if fresh.contains_key(&(r.case.as_str(), r.load)) {
            given
                .entry((&r.case, r.load))
                .or_default()
                .insert((r.at == At::Member, &r.label), r);
        }
    }
    let mut out = Vec::with_capacity(table.rows.len());
    let mut done: HashSet<Load> = HashSet::new();
    for r in &table.rows {
        let load: Load = (&r.case, r.load);
        let Some(rows) = fresh.get(&load) else {
            out.push(r.clone());
            continue;
        };
        if !done.insert(load) {
            continue; // (Put with the load's first row.)
        }
        let mut before = given.remove(&load).unwrap_or_default();
        for n in rows {
            out.push(
                match before.remove(&(n.at == At::Member, n.label.as_str())) {
                    Some(b) if b.source == Source::Typed => b.clone(),
                    // Worked out with values these recipes do not have (a line
                    // pressure not written in): kept, never dropped.
                    Some(b) if n.missing.is_some() && b.missing.is_none() => b.clone(),
                    _ => (*n).clone(),
                },
            );
        }
        // Rows typed where the load has none now.
        let mut left: Vec<&LoadRow> = before
            .into_values()
            .filter(|b| b.source == Source::Typed)
            .collect();
        left.sort_by(|a, b| a.label.cmp(&b.label));
        out.extend(left.into_iter().cloned());
    }
    Cow::Owned(LoadTable { rows: out })
}
