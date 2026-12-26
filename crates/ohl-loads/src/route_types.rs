// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure types of a line whose routes hold library sets of their own,
//! as each structure reads its own (roadmap O17, question 32;
//! `docs/theory/route-parameters.md`).
//!
//! A route pinned to a release of its own of the structure types takes its
//! versions from files beside the model's, under qualified ids
//! (`ENTRY__VERSION12`, [`ohl_line::route_libraries`]). A structure names its
//! type by the plain id, which in the library is the **model's** version:
//! whatever looks a type up by that id (a strength check, a structure's
//! stiffness, its body, its members, its feet) reads the wrong one for a
//! structure on such a route. [`reading_types`] is the line to look types up
//! with, as [`Line::reading_wires`] is for the wires: each structure names the
//! version it stands as.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::Line;

use crate::capacity::{StructureUsage, marks};
use crate::parameter_sets::{left_out, show, used, worse_of};

/// The library kind of the structure types.
const KIND: &str = "structures";

/// Some route holds a structure type of its own.
pub fn has_types(line: &Line) -> bool {
    (line.route_libraries.sets.iter()).any(|s| s.entries.get(KIND).is_some_and(|m| !m.is_empty()))
}

/// The version of its type each structure of a line reads where its library set
/// ([`Line::structure_library`]) holds one of its own: the qualified id, by the
/// structure's id. Empty for a line whose routes hold no type of their own.
///
/// A structure on routes of several versions is of the one the line is
/// resolved under: of the first of its routes that differs from the model; in a
/// line preferring a set ([`Line::preferring`]), of that set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TypeVersions(HashMap<String, String>);

impl TypeVersions {
    /// Those of `line`.
    ///
    /// Expected cost: none without routes' own types; else a pass over the
    /// line's structures and routes.
    pub fn of(line: &Line) -> Self {
        if !has_types(line) {
            return Self::default();
        }
        let libs = &line.route_libraries;
        let preferred = preferred(line);
        let of = line.structure_routes();
        // (A type named by its qualified id already is no set's plain id.)
        let own = |s: &ohl_line::Structure| {
            let k = match preferred {
                Some(m) if m.contains_key(&s.id) => libs.own,
                _ => line.structure_library(&s.id, &of),
            };
            let version = libs.qualified(k, KIND, s.structure_type.as_deref()?)?;
            Some((s.id.clone(), version.to_owned()))
        };
        Self(line.structures.iter().filter_map(own).collect())
    }

    /// The id to look the type of `s` up by: its version's, else the one it
    /// names (none: it has no type).
    pub fn type_of<'a>(&'a self, s: &'a ohl_line::Structure) -> Option<&'a str> {
        (self.0.get(&s.id).map(String::as_str)).or(s.structure_type.as_deref())
    }

    /// Every structure reads the type it names.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// `line` with each structure's type under the id its version is read by
/// ([`TypeVersions`]). Borrowed, the line itself, where every structure reads
/// the type it names.
///
/// For looking types up only: such a line is not to be resolved, stored or
/// compared with the line itself.
///
/// Expected cost: none without routes' own types; else a copy of the line and
/// a pass over its structures.
pub fn reading_types(line: &Line) -> Cow<'_, Line> {
    let versions = TypeVersions::of(line);
    if versions.is_empty() {
        return Cow::Borrowed(line);
    }
    let mut out = line.clone();
    for s in &mut out.structures {
        if let Some(v) = versions.0.get(&s.id) {
            s.structure_type = Some(v.clone());
        }
    }
    Cow::Owned(out)
}

/// The structures of several versions a line preferring a set holds as that
/// set has them. None: a line as given. ([`Line::preferring`] names every
/// route's set, so that none takes the line's own; a line as given leaves the
/// routes on the model's library unnamed, and one of them is what makes a
/// structure of the model's version one of several.)
fn preferred(line: &Line) -> Option<&BTreeMap<String, ohl_line::Structure>> {
    let libs = &line.route_libraries;
    let named = |r: &str| {
        libs.model_routes.iter().any(|x| x == r)
            || (libs.sets.iter()).any(|s| s.routes.iter().any(|x| x == r))
    };
    let here = libs.resolved.get(&libs.own)?;
    line.routes.iter().all(|r| named(&r.id)).then_some(here)
}

/// The structures on routes whose library sets hold different versions of
/// their **type** (of an insulator assembly alone: not one of them), each with
/// those sets.
pub fn of_several_types(line: &Line) -> Vec<(String, BTreeSet<usize>)> {
    if !has_types(line) {
        return Vec::new();
    }
    let libs = &line.route_libraries;
    (line.structures_of_several_versions(&line.structure_routes()))
        .into_iter()
        .filter_map(|(i, sets)| {
            let s = &line.structures[i];
            let id = s.structure_type.as_deref()?;
            let versions: BTreeSet<Option<&str>> =
                sets.iter().map(|&k| libs.qualified(k, KIND, id)).collect();
            (versions.len() > 1).then(|| (s.id.clone(), sets))
        })
        .collect()
}

/// `line` with structure `id` as each other version of its type that its
/// routes' library sets hold, the set in words. None: one version. For loads
/// already at hand; those computed under each set:
/// [`crate::parameter_sets::load_variants`].
pub fn other_versions(line: &Line, id: &str) -> Vec<(String, Line)> {
    let Some((_, sets)) = (of_several_types(line).into_iter()).find(|(s, _)| s == id) else {
        return Vec::new();
    };
    let libs = &line.route_libraries;
    let read = reading_types(line);
    let (Some(at), Some(own)) = (
        line.structures.iter().position(|s| s.id == id),
        read.structure(id).and_then(|s| s.structure_type.clone()),
    ) else {
        return Vec::new();
    };
    let Some(plain) = line.structures[at].structure_type.clone() else {
        return Vec::new();
    };
    let mut seen = BTreeSet::from([own]);
    let mut out = Vec::new();
    for k in sets {
        let version = libs.qualified(k, KIND, &plain).unwrap_or(&plain).to_owned();
        if !seen.insert(version.clone()) {
            continue;
        }
        let mut under = read.clone().into_owned();
        if let Some(s) = libs.resolved.get(&k).and_then(|m| m.get(id)) {
            under.structures[at] = s.clone();
        }
        under.structures[at].structure_type = Some(version);
        // (Every type is named: not read again, this one not under the
        // structure's first set.)
        for s in &mut std::sync::Arc::make_mut(&mut under.route_libraries).sets {
            s.entries.remove(KIND);
        }
        out.push((libs.words(k), under));
    }
    out
}

/// Every version structure `id` of `line` is to be checked as, by the ids its
/// library holds them under: its own first ([`TypeVersions`]), then the others
/// its routes' library sets hold ([`other_versions`]). Empty: it has no type.
pub fn every_version(line: &Line, id: &str) -> Vec<String> {
    let Some(s) = line.structure(id) else {
        return Vec::new();
    };
    let own = TypeVersions::of(line);
    let mut out: Vec<String> = own.type_of(s).map(str::to_owned).into_iter().collect();
    for (_, under) in other_versions(line, id) {
        out.extend(under.structure(id).and_then(|s| s.structure_type.clone()));
    }
    out
}

/// The other version of a structure's type a usage is of ([`keep_larger`]).
#[derive(Debug, Clone, Copy)]
pub struct Other<'a> {
    /// Why there is one: what the notes start with.
    pub why: &'a str,
    /// Whose it is, in words that follow "under".
    pub words: &'a str,
    /// Its type's id.
    pub type_id: Option<&'a str>,
    /// What makes it safe where it gives no usage.
    pub safe: &'a str,
}

impl<'a> Other<'a> {
    /// That of another library set of the structure's routes.
    pub fn of_routes(words: &'a str, type_id: Option<&'a str>) -> Self {
        Self {
            why: "Library sets per route",
            words,
            type_id,
            safe: "the routes meeting there pinned alike, or that release with a capacity, a \
                   model or a pole",
        }
    }
}

/// Into `ours`, the usage of a structure, that of the same structure and case
/// as another version of its type, `theirs` (none: it is not listed there): the
/// larger kept and named, what either could not check said of it.
pub fn keep_larger(ours: &mut StructureUsage, theirs: Option<StructureUsage>, other: &Other<'_>) {
    let Some(mut theirs) = theirs else {
        // (What is not even listed is not checked.)
        say_not_checked(ours, other.type_id, other.words, other.safe);
        return;
    };
    let (a, b) = (used(&theirs), used(ours));
    if a.is_none() && b.is_none() {
        left_out(ours, theirs);
        return;
    }
    let own = ours.structure_type.clone();
    let (worse, _) = worse_of((a, None), (b, None));
    if worse {
        std::mem::swap(&mut theirs, ours);
        ours.under = Some(other.words.to_owned());
    }
    // (`theirs` is now the one not kept.)
    let Other { why, words, .. } = other;
    ours.notes.push(if worse {
        format!(
            "{why}: under {words} — the larger usage, kept (else {}; the safe side)",
            show(b)
        )
    } else {
        format!(
            "{why}: also checked under {words} — usage {}, not larger",
            show(a)
        )
    });
    if used(&theirs).is_none() {
        // The one without a usage: the other's, or the structure's own.
        let (id, whose) = if worse {
            (own.as_deref(), "its own route or line")
        } else {
            (other.type_id, *words)
        };
        say_not_checked(ours, id, whose, other.safe);
    }
    left_out(ours, theirs);
}

/// Into the usage kept, `ours`: that `theirs`, of another version of the type,
/// has none. (Without this, the version nobody can check would pass by the
/// other's usage.)
pub(crate) fn not_checked(ours: &mut StructureUsage, theirs: &StructureUsage) {
    if ours.structure_type == theirs.structure_type
        || used(ours).is_none()
        || used(theirs).is_some()
    {
        return;
    }
    let other = Other::of_routes("another of its routes' library sets", None);
    say_not_checked(
        ours,
        theirs.structure_type.as_deref(),
        other.words,
        other.safe,
    );
}

/// Into `ours`, once: that version `type_id` of its type, held under `whose`,
/// is not checked.
fn say_not_checked(ours: &mut StructureUsage, type_id: Option<&str>, whose: &str, safe: &str) {
    let note = format!(
        "NOT ON THE SAFE SIDE: type {}, as it stands under {whose}, is not checked (it gives no \
         capacity, model or pole, or none that computes). That version may be weaker than the one \
         this usage is of. Safe: {safe}",
        type_id.unwrap_or("(none)")
    );
    debug_assert!(marks(&note));
    // (Once: the usage may be kept against the same version again.)
    if !ours.notes.contains(&note) {
        ours.notes.push(note);
        ours.noted += 1;
    }
}

/// What calculation levels 3 and 4 say of structures on routes of several
/// versions of their type: their stiffness is of one. None: no such structure.
pub(crate) fn stiffness_note(line: &Line) -> Option<String> {
    let several: Vec<String> = (of_several_types(line).into_iter())
        .map(|(s, _)| s)
        .collect();
    if several.is_empty() {
        return None;
    }
    Some(format!(
        "NOT ON THE SAFE SIDE: {} structure(s) on routes whose library sets hold different \
         versions of their type give way as one version only ({}): the structure loads take each \
         version in turn, a check of the wires does not. Another version may give way more, and \
         its wires hang lower or closer. Safe: the routes meeting there pinned alike",
        several.len(),
        crate::parameter_sets::list(&several)
    ))
}

/// The structures of `line` that stand as another version of their type than
/// the model's file, or as several: whoever works from that file alone (a
/// structure or its foundations opened in a program of their own) works on
/// another version than theirs. Empty without routes' own types.
///
/// Expected cost: as [`TypeVersions::of`], twice.
pub fn not_the_models(line: &Line) -> BTreeSet<String> {
    (TypeVersions::of(line).0.into_keys())
        .chain(of_several_types(line).into_iter().map(|(s, _)| s))
        .collect()
}

/// What is said where the structures `of` ([`not_the_models`]) are worked on
/// from the model's files. None: no such structure.
pub fn models_file_note<'a>(of: impl IntoIterator<Item = &'a String>) -> Option<String> {
    let of: Vec<String> = of.into_iter().cloned().collect();
    if of.is_empty() {
        return None;
    }
    Some(format!(
        "NOT ON THE SAFE SIDE: {} structure(s) are on routes pinned to a release of their own of \
         the structure types ({}), and here the model's file of the type is read: its members, \
         feet and capacity, not the release's. The release's version may be weaker. Safe: the \
         structure's usage in OHL-Design (Checks \u{203a} Structure loads), which reads the \
         release's, or the routes pinned to the model's release",
        of.len(),
        crate::parameter_sets::list(&of)
    ))
}
