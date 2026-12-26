// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Library sets per route (roadmap O17, the one country-wide model's C3,
//! question 16; decided 2026-12-11: "Yes but it should be reachable from
//! the same menu and shared entries should be only one line").
//!
//! A model holds one set of library files; a route of a country server's
//! model may be pinned to releases of its own of the wires, structure
//! types and insulator assemblies (`ohl_session::country::ROUTE_KINDS`).
//! Its **library set** is the model's files with the entries of its
//! releases that differ laid over them; routes pinned alike share one set,
//! and an entry several sets share is kept once. The engine reads such an
//! entry under a **qualified id** (`ENTRY__VERSION12`) from a file of its
//! own beside the model's (the readers of the program take both), and the
//! line knows which route takes which entries ([`RouteLibraries`], given by
//! the program reading the line; not stored in the line file).
//!
//! **How a section is solved under its route's set**: a route's set is part
//! of the route's parameter set ([`crate::parameters::Parameters::library`]),
//! so the sections are solved per set exactly as under parameters per
//! route ([`crate::parameters::per_set`]): each set on the sections it
//! governs, a section on routes of several sets solved under each and the
//! checks keeping the worst. Under a set, its sections and jumpers read
//! their wires under the set's qualified ids ([`Line::with_parameters`]).
//!
//! **Structures** take the structure types and insulator assemblies of
//! the set of the first of their routes (in the line's order) that
//! differs from the model's in them ([`Line::resolve`]); a structure
//! whose routes' sets hold different versions of its type or of an
//! insulator assembly it uses is resolved under one of them only —
//! **NOT ON THE SAFE SIDE** ([`Line::route_library_notes`]): its strings
//! and attachments are one version's, the sections on the other route
//! hang from them.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::{InsulatorLibrary, StructureLibrary};

use crate::Line;

/// The routes' own library sets of a line ([`Line::route_libraries`]):
/// empty for a line whose routes all take the model's library.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteLibraries {
    /// The sets beyond the model's library, each with its routes.
    pub sets: Vec<RouteLibrary>,
    /// The set a route takes when no set names it (0: the model's; `k`:
    /// `sets[k - 1]`): the line's own ([`Line::preferring`] changes it).
    pub own: usize,
    /// Routes taking the model's library by name (after
    /// [`Line::preferring`] made another set the line's own).
    pub model_routes: Vec<String>,
    /// C3's question 26 (decided 2026-12-11: "go ahead for 24 and 26"):
    /// each structure on routes whose sets hold different versions of its
    /// type or of an insulator assembly it names, resolved under each of
    /// those sets — set → structure id → the structure resolved under it
    /// ([`Line::resolve_with`]). A set's solve takes its own versions
    /// ([`Line::with_parameters`]); empty for a line not resolved or
    /// without such structures.
    pub resolved: BTreeMap<usize, BTreeMap<String, crate::Structure>>,
}

/// One library set of routes ([`RouteLibraries`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteLibrary {
    /// The routes taking it, sorted.
    pub routes: Vec<String>,
    /// Its entries that differ from the model's: library kind (`cables`,
    /// `structures`, `insulators`) → entry id → the qualified id the
    /// engine reads it under.
    pub entries: BTreeMap<String, BTreeMap<String, String>>,
    /// The releases it is pinned to, in words (shown only).
    pub words: String,
}

impl RouteLibraries {
    /// No route takes a set of its own.
    pub fn is_empty(&self) -> bool {
        self.sets.is_empty() && self.own == 0
    }

    /// The set route `route` takes (0: the model's library; `k`:
    /// `sets[k - 1]`).
    pub fn of_route(&self, route: &str) -> usize {
        if self.model_routes.iter().any(|r| r == route) {
            return 0;
        }
        self.sets
            .iter()
            .position(|s| s.routes.iter().any(|r| r == route))
            .map_or(self.own, |k| k + 1)
    }

    /// Set `k` (0: none, the model's library).
    pub fn set(&self, k: usize) -> Option<&RouteLibrary> {
        k.checked_sub(1).and_then(|i| self.sets.get(i))
    }

    /// The qualified id of entry `id` of `kind` in set `k`, if it differs
    /// from the model's there.
    pub fn qualified(&self, k: usize, kind: &str, id: &str) -> Option<&str> {
        self.set(k)?.entries.get(kind)?.get(id).map(String::as_str)
    }

    /// Set `k` in words: "the model's library" or "the library set of
    /// route A" ("of routes A, B").
    pub fn words(&self, k: usize) -> String {
        match self.set(k) {
            None => "the model's library".to_owned(),
            Some(s) if s.routes.len() == 1 => format!("the library set of route {}", s.routes[0]),
            Some(s) => format!("the library set of routes {}", s.routes.join(", ")),
        }
    }

    /// The structure types and insulator assemblies of set `k`: those of
    /// `structures` and `insulators` (the model's and every set's
    /// qualified entries, as the program reads them) with the set's own
    /// versions under the ids the structures name, the qualified entries
    /// left out. Set 0 (the model's): the libraries as given, borrowed.
    pub fn structure_libraries<'a>(
        &self,
        k: usize,
        structures: &'a StructureLibrary,
        insulators: &'a InsulatorLibrary,
    ) -> (
        std::borrow::Cow<'a, StructureLibrary>,
        std::borrow::Cow<'a, InsulatorLibrary>,
    ) {
        use std::borrow::Cow;
        let Some(set) = self.set(k) else {
            return (Cow::Borrowed(structures), Cow::Borrowed(insulators));
        };
        let qualified: BTreeSet<&str> = self
            .sets
            .iter()
            .flat_map(|s| s.entries.values().flat_map(|m| m.values()))
            .map(String::as_str)
            .collect();
        let empty = BTreeMap::new();
        let types = set.entries.get("structures").unwrap_or(&empty);
        let assemblies = set.entries.get("insulators").unwrap_or(&empty);
        let mut st = StructureLibrary::default();
        for t in structures.iter() {
            if qualified.contains(t.id.as_str()) || types.contains_key(&t.id) {
                continue;
            }
            let path = structures
                .path(&t.id)
                .map(|p| p.to_path_buf())
                .unwrap_or_default();
            let _ = st.insert(&path, t.clone());
        }
        for (id, q) in types {
            if let Some(t) = structures.get(q) {
                let mut t = t.clone();
                t.id = id.clone();
                let path = structures
                    .path(q)
                    .map(|p| p.to_path_buf())
                    .unwrap_or_default();
                let _ = st.insert(&path, t);
            }
        }
        let mut ins = InsulatorLibrary::default();
        for a in insulators.iter() {
            if qualified.contains(a.id.as_str()) || assemblies.contains_key(&a.id) {
                continue;
            }
            let path = insulators
                .path(&a.id)
                .map(|p| p.to_path_buf())
                .unwrap_or_default();
            let _ = ins.insert(&path, a.clone());
        }
        for (id, q) in assemblies {
            if let Some(a) = insulators.get(q) {
                let mut a = a.clone();
                a.id = id.clone();
                let path = insulators
                    .path(q)
                    .map(|p| p.to_path_buf())
                    .unwrap_or_default();
                let _ = ins.insert(&path, a);
            }
        }
        (Cow::Owned(st), Cow::Owned(ins))
    }
}

/// The wire ids of a line's sections and jumpers as their library sets
/// read them ([`Line::route_wires`], C3's question 24): in the line's
/// order, a section's or a jumper's own id where its set takes the model's
/// version of its wire, else the set's qualified id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteWires {
    /// For each section, in order: its wire id under its governing set.
    pub sections: Vec<String>,
    /// For each jumper, in order: its wire id under its set (that of the
    /// structure at its first wire end, [`Line::structure_library`]; a
    /// tap: the tapped section's).
    pub jumpers: Vec<String>,
    /// For each section, in order: its wire ids under each of its own
    /// routes' sets ([`crate::parameters::ParameterSets::own`]), the
    /// governing one first, without repeats.
    pub section_each: Vec<Vec<String>>,
}

/// The entry id of a set's qualified id `ENTRY__VERSION12`
/// ([`RouteLibrary::entries`]), for files keyed by the model's ids (a
/// cost file's wires): `id` without its `__` and version (at most 12
/// letters or digits); `id` itself otherwise. A reader looks `id` up first
/// and this only where `id` is not found.
pub fn entry_of(id: &str) -> &str {
    match id.rsplit_once("__") {
        Some((entry, v))
            if !entry.is_empty()
                && !v.is_empty()
                && v.len() <= 12
                && v.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            entry
        }
        _ => id,
    }
}

impl RouteLibraries {
    /// Some set holds a wire of its own.
    pub fn has_wires(&self) -> bool {
        self.sets
            .iter()
            .any(|s| s.entries.get("cables").is_some_and(|m| !m.is_empty()))
    }

    /// The model's id of wire `id` where `id` is a set's qualified id,
    /// else `id` itself.
    pub fn model_wire<'a>(&'a self, id: &'a str) -> &'a str {
        self.sets
            .iter()
            .filter_map(|s| s.entries.get("cables"))
            .flat_map(|m| m.iter())
            .find(|(_, q)| q.as_str() == id)
            .map_or(id, |(e, _)| e.as_str())
    }

    /// Wire `id` (the model's id or a set's qualified id) as set `k` reads
    /// it: the set's qualified id where it holds a version of its own,
    /// else the model's id.
    pub fn wire_in<'a>(&'a self, k: usize, id: &'a str) -> &'a str {
        let id = self.model_wire(id);
        self.qualified(k, "cables", id).unwrap_or(id)
    }
}

impl Line {
    /// The wire of each section and jumper as its route's library set
    /// reads it (C3's question 24, decided 2026-12-11: "go ahead for 24
    /// and 26"): a section's under its governing set
    /// ([`crate::parameters::ParameterSets::governing`]), a jumper's under
    /// the set of the structure at its first wire end. The one function
    /// every reader of a wire by its id outside the solve takes (the wind
    /// and ice on the wires, thermal ratings, the bill of materials, the
    /// tables, the properties: [`Line::reading_wires`]). The line's own
    /// ids where no route takes a set of its own.
    ///
    /// Expected cost: none without routes' wires; else the line's
    /// parameter sets once (a pass over the line).
    pub fn route_wires(&self) -> RouteWires {
        let libs = &self.route_libraries;
        if !libs.has_wires() {
            return RouteWires {
                sections: self.sections.iter().map(|s| s.cable.clone()).collect(),
                jumpers: self.jumpers.iter().map(|j| j.cable.clone()).collect(),
                section_each: self
                    .sections
                    .iter()
                    .map(|s| vec![s.cable.clone()])
                    .collect(),
            };
        }
        let sets = self.parameter_sets();
        let library_of = |i: usize| sets.sets.get(i).map_or(libs.own, |(p, _)| p.library);
        let section_set: Vec<usize> = (0..self.sections.len())
            .map(|k| library_of(sets.governing(k)))
            .collect();
        let sections: Vec<String> = self
            .sections
            .iter()
            .zip(&section_set)
            .map(|(s, &k)| libs.wire_in(k, &s.cable).to_owned())
            .collect();
        let section_each = self
            .sections
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let mut out = vec![sections[k].clone()];
                for &i in sets.own.get(k).map_or(&[][..], Vec::as_slice) {
                    let w = libs.wire_in(library_of(i), &s.cable).to_owned();
                    if !out.contains(&w) {
                        out.push(w);
                    }
                }
                out
            })
            .collect();
        let of = self.structure_routes();
        let index: BTreeMap<&str, usize> = self
            .sections
            .iter()
            .enumerate()
            .map(|(k, s)| (s.id.as_str(), k))
            .collect();
        let jumper_set = |j: &crate::Jumper| -> usize {
            for end in [&j.from, &j.to] {
                if let Some(t) = end.structure() {
                    return self.structure_library(t, &of);
                }
            }
            for end in [&j.from, &j.to] {
                if let crate::JumperEnd::Tap {
                    tap: crate::Tap::Span(r),
                } = end
                    && let Some(&k) = index.get(r.section.as_str())
                {
                    return section_set[k];
                }
            }
            libs.own
        };
        let jumpers = self
            .jumpers
            .iter()
            .map(|j| libs.wire_in(jumper_set(j), &j.cable).to_owned())
            .collect();
        RouteWires {
            sections,
            jumpers,
            section_each,
        }
    }

    /// Section `id`'s wire as its route's library set reads it
    /// ([`Line::route_wires`]): its own id without routes' own wires.
    pub fn section_wire(&self, id: &str) -> Option<String> {
        let k = self.sections.iter().position(|s| s.id == id)?;
        if !self.route_libraries.has_wires() {
            return Some(self.sections[k].cable.clone());
        }
        self.route_wires().sections.into_iter().nth(k)
    }

    /// Jumper `id`'s wire as its set reads it ([`Line::route_wires`]).
    pub fn jumper_wire(&self, id: &str) -> Option<String> {
        let k = self.jumpers.iter().position(|j| j.id == id)?;
        if !self.route_libraries.has_wires() {
            return Some(self.jumpers[k].cable.clone());
        }
        self.route_wires().jumpers.into_iter().nth(k)
    }

    /// This line as a reader of a wire by its id outside the solve reads
    /// it (C3's question 24): each section's and jumper's wire its set's
    /// ([`Line::route_wires`]); the line itself (borrowed, bit for bit)
    /// where no route takes wires of its own. It solves as the line itself
    /// ([`Line::with_parameters`] reads a set's qualified id back).
    pub fn reading_wires(&self) -> std::borrow::Cow<'_, Line> {
        use std::borrow::Cow;
        if !self.route_libraries.has_wires() {
            return Cow::Borrowed(self);
        }
        let w = self.route_wires();
        if self
            .sections
            .iter()
            .zip(&w.sections)
            .all(|(s, c)| s.cable == *c)
            && self
                .jumpers
                .iter()
                .zip(&w.jumpers)
                .all(|(j, c)| j.cable == *c)
        {
            return Cow::Borrowed(self);
        }
        let mut line = self.clone();
        for (s, c) in line.sections.iter_mut().zip(w.sections) {
            s.cable = c;
        }
        for (j, c) in line.jumpers.iter_mut().zip(w.jumpers) {
            j.cable = c;
        }
        Cow::Owned(line)
    }

    /// The sections on routes whose sets hold different versions of their
    /// wire ([`RouteWires::section_each`]), by id with those versions: a
    /// reader taking one wire per section names them in a NOT ON THE
    /// SAFE SIDE note ([`Line::route_wire_note`]).
    pub fn sections_of_several_wires(&self) -> Vec<(String, Vec<String>)> {
        if !self.route_libraries.has_wires() {
            return Vec::new();
        }
        self.sections
            .iter()
            .zip(self.route_wires().section_each)
            .filter(|(_, e)| e.len() > 1)
            .map(|(s, e)| (s.id.clone(), e))
            .collect()
    }

    /// The NOT ON THE SAFE SIDE note of a reader taking one wire per
    /// section (`what`, in words: "the thermal ratings") where sections
    /// lie on routes whose sets hold different versions of their wire:
    /// none where no section does.
    pub fn route_wire_note(&self, what: &str) -> Option<String> {
        let several = self.sections_of_several_wires();
        if several.is_empty() {
            return None;
        }
        let mut list: Vec<String> = several
            .iter()
            .take(10)
            .map(|(s, e)| format!("{s} ({})", e.join(" / ")))
            .collect();
        if several.len() > 10 {
            list.push("…".to_owned());
        }
        Some(format!(
            "NOT ON THE SAFE SIDE: {what} take each section's wire as its governing route's \
             library set reads it; {} section(s) lie on routes whose sets hold different \
             versions of their wire: {}. What is left out: the other versions. Why it can be \
             unsafe: another route's version may be thicker, heavier or of a lower rating. \
             What makes it safe: the routes meeting there pinned alike (Update library pins of \
             a route), or the section read under each version",
            several.len(),
            list.join(", ")
        ))
    }

    /// Some route takes a library set of its own ([`RouteLibraries`]).
    pub fn has_route_libraries(&self) -> bool {
        !self.route_libraries.is_empty()
    }

    /// The library set structure `id` takes its type and its strings'
    /// insulator assemblies from (0: the model's): that of the first of its
    /// routes (in the line's order) whose set is not the model's; `of`:
    /// [`Line::structure_routes`].
    pub fn structure_library(&self, id: &str, of: &BTreeMap<String, Vec<String>>) -> usize {
        let libs = &self.route_libraries;
        if libs.is_empty() {
            return 0;
        }
        let Some(routes) = of.get(id) else {
            return libs.own;
        };
        let mut sets = self
            .routes
            .iter()
            .filter(|r| routes.contains(&r.id))
            .map(|r| libs.of_route(&r.id));
        let first = sets.clone().next().unwrap_or(libs.own);
        sets.find(|&k| k != 0).unwrap_or(first)
    }

    /// The NOT ON THE SAFE SIDE notes of the routes' library sets
    /// ([`RouteLibraries`]): each structure on routes whose sets hold
    /// different versions of its type or of an insulator assembly it
    /// names — resolved under one set only (the first of its routes'
    /// differing from the model's). Empty for a line whose routes take
    /// one set.
    pub fn route_library_notes(&self) -> Vec<String> {
        let libs = &self.route_libraries;
        if libs.sets.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        // C3's question 24: the wires are read as each section's route's
        // set reads them; the readers taking one per section say so
        // themselves ([`Line::route_wire_note`]).
        let types: Vec<&str> = libs
            .sets
            .iter()
            .filter(|s| s.entries.get("structures").is_some_and(|m| !m.is_empty()))
            .flat_map(|s| s.routes.iter().map(String::as_str))
            .collect();
        if !types.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: routes {} take structure types of their own releases \
                 (library sets per route): their structures are resolved, solved and checked \
                 under them. What is left out: a detailed model or a pole that such a type names \
                 in a file of its own is the line's file of that name, not the release's; \
                 OHL-Structure and OHL-Foundations opened from the line get the model's file of \
                 the type. Why it can be unsafe: the release's may be weaker. What makes it \
                 safe: the model within the type's file, or under a new name; the usage of \
                 OHL-Design; or the routes pinned to the model's release of the structure types",
                types.join(", ")
            ));
        }
        let of = self.structure_routes();
        for (i, sets) in self.structures_of_several_versions(&of) {
            let s = &self.structures[i];
            let routes = of.get(&s.id).cloned().unwrap_or_default();
            let words: Vec<String> = sets.iter().map(|&k| libs.words(k)).collect();
            if libs.resolved.values().any(|m| m.contains_key(&s.id)) {
                // C3's question 26: resolved under each.
                out.push(format!(
                    "Structure {} is on routes {} whose library sets hold different versions of \
                     its type or insulator assemblies: resolved under each ({}), each set's \
                     sections solved with its own version and a section of several sets under \
                     each, the worst kept (the safe side); drawn as {}.",
                    s.id,
                    routes.join(", "),
                    words.join("; "),
                    libs.words(self.structure_library(&s.id, &of))
                ));
            } else {
                out.push(format!(
                    "NOT ON THE SAFE SIDE: structure {} is on routes {} whose library sets hold \
                     different versions of its type or insulator assemblies; the line is not \
                     resolved, so it is read under {} only. What is left out: the other \
                     versions' strings and attachment points. Why it can be unsafe: a longer \
                     string or a lower cross-arm in another version brings its wires lower or \
                     closer. What makes it safe: the line resolved with its libraries (each \
                     version then taken), or the routes meeting there pinned alike",
                    s.id,
                    routes.join(", "),
                    libs.words(self.structure_library(&s.id, &of))
                ));
            }
        }
        out
    }

    /// The structures (indices) on routes whose library sets hold
    /// different versions of their type or of an insulator assembly they
    /// name, each with those routes' sets (C3's question 26); `of`:
    /// [`Line::structure_routes`]. Empty without routes' own sets.
    pub fn structures_of_several_versions(
        &self,
        of: &BTreeMap<String, Vec<String>>,
    ) -> Vec<(usize, BTreeSet<usize>)> {
        let libs = &self.route_libraries;
        if libs.sets.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (i, s) in self.structures.iter().enumerate() {
            let Some(routes) = of.get(&s.id) else {
                continue;
            };
            let sets: BTreeSet<usize> = routes.iter().map(|r| libs.of_route(r)).collect();
            if sets.len() < 2 {
                continue;
            }
            let mut names: Vec<(&str, &str)> = Vec::new();
            if let Some(t) = &s.structure_type {
                names.push(("structures", t));
            }
            for st in &s.strings {
                if let Some(a) = &st.insulator {
                    names.push(("insulators", a));
                }
            }
            let differs = names.into_iter().any(|(kind, id)| {
                let versions: BTreeSet<Option<&str>> =
                    sets.iter().map(|&k| libs.qualified(k, kind, id)).collect();
                versions.len() > 1
            });
            if differs {
                out.push((i, sets));
            }
        }
        out
    }

    /// The structures on routes of several versions resolved under each
    /// of their routes' sets (C3's question 26): set → structure id → the
    /// structure resolved under it; `resolved`: this line resolved
    /// ([`Line::resolve_with`] keeps them in [`RouteLibraries::resolved`]).
    ///
    /// # Errors
    ///
    /// As [`Line::resolve`] under a set.
    pub(crate) fn resolved_per_set(
        &self,
        resolved: &Line,
        structures: &StructureLibrary,
        insulators: &InsulatorLibrary,
    ) -> Result<BTreeMap<usize, BTreeMap<String, crate::Structure>>, crate::LineError> {
        let libs = &self.route_libraries;
        let mut out = BTreeMap::new();
        if libs.sets.is_empty() {
            return Ok(out);
        }
        let several = resolved.structures_of_several_versions(&self.structure_routes());
        let all: BTreeSet<usize> = several
            .iter()
            .flat_map(|(_, s)| s.iter().copied())
            .collect();
        for k in all {
            // Every route under set `k` (the sets kept, their routes
            // emptied, as [`Line::with_parameters`]).
            let mut under = self.clone();
            under.route_libraries = std::sync::Arc::new(RouteLibraries {
                sets: libs
                    .sets
                    .iter()
                    .map(|s| RouteLibrary {
                        routes: Vec::new(),
                        entries: s.entries.clone(),
                        words: s.words.clone(),
                    })
                    .collect(),
                own: k,
                model_routes: Vec::new(),
                resolved: BTreeMap::new(),
            });
            let r = under.resolve_with(structures, insulators, None)?;
            let m: BTreeMap<String, crate::Structure> = several
                .iter()
                .filter(|(_, sets)| sets.contains(&k))
                .filter_map(|(i, _)| r.structures.get(*i))
                .map(|s| (s.id.clone(), s.clone()))
                .collect();
            out.insert(k, m);
        }
        Ok(out)
    }
}
