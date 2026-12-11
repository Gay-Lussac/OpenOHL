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

impl Line {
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
        let wires: Vec<&str> = libs
            .sets
            .iter()
            .filter(|s| s.entries.get("cables").is_some_and(|m| !m.is_empty()))
            .flat_map(|s| s.routes.iter().map(String::as_str))
            .collect();
        if !wires.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: routes {} take wires of their own releases (library sets \
                 per route): the solves take them (sags, tensions, clearances, the pulls on the \
                 structures as solved), but what reads a wire's own values by its id beside the \
                 solve — the wind and ice on the wires in the structure loads, thermal ratings, \
                 the bill of materials, the tables — takes the model's version. Why it can be \
                 unsafe: a thicker or heavier wire in a route's release catches more wind and \
                 ice than the model's. What makes it safe: the routes pinned to the model's \
                 release of the wires, or those values checked with the route's release",
                wires.join(", ")
            ));
        }
        let of = self.structure_routes();
        for s in &self.structures {
            let Some(routes) = of.get(&s.id) else {
                continue;
            };
            let sets: BTreeSet<usize> = routes.iter().map(|r| libs.of_route(r)).collect();
            if sets.len() < 2 {
                continue;
            }
            let mut names: Vec<(&str, String)> = Vec::new();
            if let Some(t) = &s.structure_type {
                names.push(("structures", t.clone()));
            }
            for st in &s.strings {
                if let Some(i) = &st.insulator {
                    names.push(("insulators", i.clone()));
                }
            }
            let differing: Vec<String> = names
                .into_iter()
                .filter(|(kind, id)| {
                    let versions: BTreeSet<Option<&str>> =
                        sets.iter().map(|&k| libs.qualified(k, kind, id)).collect();
                    versions.len() > 1
                })
                .map(|(_, id)| id)
                .collect();
            if differing.is_empty() {
                continue;
            }
            let k = self.structure_library(&s.id, &of);
            out.push(format!(
                "NOT ON THE SAFE SIDE: structure {} is on routes {} whose library sets hold \
                 different versions of {}; it is resolved under {} only — its strings and \
                 attachment points are that version's, the sections of the other routes hang \
                 from them. Why it can be unsafe: a longer string or a lower cross-arm in their \
                 own version would bring their wires lower or closer. What makes it safe: pin the routes meeting there alike (Update \
                 library pins of a route), or check it under each version by hand",
                s.id,
                routes.join(", "),
                differing.join(", "),
                libs.words(k)
            ));
        }
        out
    }
}
