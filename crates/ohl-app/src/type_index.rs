// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the lists show of the structure types (2026-12-21): each type's
//! id, name, kind, level, extensions and description
//! ([`crate::structure_picker::TypeRow`]), made once when the library is
//! read. The types themselves are let go once the project is open
//! ([`crate::model::Model::types`], a light library) and each read again
//! when a structure of it is drawn near, worked on or computed; a list of
//! a country's 1 556 types reads none of them.
//!
//! A row is not a structure type and cannot be taken for one: everything
//! computed, checked or drawn asks the library, which always gives the
//! whole type ([`ohl_structures::Library::get`]).

//!
//! Beside the rows, whole: the equipment of the types that have some
//! ([`Equipped`], 2026-12-27), so that drawing a country's structures asks
//! no type for it.

use std::collections::BTreeMap;
use std::sync::Arc;

use ohl_bom::equipment::Piece;
use ohl_line::Structure;
use ohl_loads::route_types::TypeVersions;
use ohl_structure_edit::geometry::EquipmentDrawn;
use ohl_structures::structures::to_global;
use ohl_structures::{InsulatorLibrary, StructureLibrary, StructureType};

use crate::structure_picker::TypeRow;

/// The rows of a structure library's types, in the order of their ids.
#[derive(Debug, Default)]
pub struct TypeIndex {
    rows: Vec<TypeRow>,
    equipped: BTreeMap<String, Equipped>,
    /// Some type has a pole.
    poles: bool,
}

/// The equipment of one structure type, as given.
#[derive(Debug)]
pub struct Equipped {
    /// Each piece where it stands in the type's axes, as OHL-Structure
    /// draws it (one at a joint of a separate model is not known here).
    drawn: Vec<EquipmentDrawn>,
    /// The corners of a box all of it lies in, and of one that holds the
    /// boxes drawn with faces (none has a size: no corner).
    reach: [Vec<[f64; 3]>; 2],
    /// Each piece, for the bill of materials.
    pub pieces: Arc<[Piece]>,
    /// How far each extension raises it, m, and the type without one.
    lifts: BTreeMap<Option<String>, f64>,
}

impl Equipped {
    fn of(t: &StructureType, insulators: &InsulatorLibrary) -> Self {
        let on = (t.extensions.iter().map(|e| Some(e.name.clone()))).chain([None]);
        let drawn = ohl_structure_edit::geometry(t, insulators).equipment;
        let within = |sized: bool| {
            let mut b = None;
            for e in drawn.iter().filter(|e| !sized || e.size.is_some()) {
                let held = e.held_at.filter(|_| !sized);
                for p in e.corners().into_iter().chain(held) {
                    crate::scene::grow(&mut b, p);
                }
            }
            b.map_or(Vec::new(), |b| {
                let ends = [b.min, b.max];
                (0..8)
                    .map(|n| [0, 1, 2].map(|k| ends[(n >> k) & 1][k]))
                    .collect()
            })
        };
        Self {
            reach: [within(false), within(true)],
            drawn,
            pieces: ohl_bom::equipment::pieces(t).into(),
            lifts: on
                .filter_map(|e| Some((e.clone(), t.lift(e.as_deref()).ok()?)))
                .collect(),
        }
    }
}

/// The equipment of a structure where the structure stands.
#[derive(Clone, Copy)]
pub struct Placed<'a> {
    of: &'a Equipped,
    feet: [f64; 3],
    turned: f64,
    lift: f64,
}

/// One piece of it.
pub struct PlacedPiece<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its middle.
    pub at: [f64; 3],
    /// Whether it has a box; else its edges stand for its place only.
    pub sized: bool,
    /// The twelve edges of its box, one line.
    pub edges: Vec<[f64; 3]>,
    /// The triangles of its box (three by three), outside
    /// counter-clockwise; without a box none.
    pub faces: Vec<[f64; 3]>,
    /// From what holds it to its middle, where it is not there.
    pub rod: Option<[[f64; 3]; 2]>,
}

impl<'a> Placed<'a> {
    fn point(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        to_global(self.feet, self.turned, [x, y, z + self.lift])
    }

    /// Points round all of it, and round the boxes with faces: what it is
    /// drawn within.
    pub fn reach(self) -> [impl Iterator<Item = [f64; 3]> + 'a; 2] {
        let of = self.of;
        [&of.reach[0], &of.reach[1]].map(|c| c.iter().map(move |p| self.point(*p)))
    }

    /// Its pieces.
    pub fn pieces(self) -> impl Iterator<Item = PlacedPiece<'a>> {
        self.of.drawn.iter().map(move |e| {
            let sized = e.size.is_some();
            let faces = (e.faces().into_iter().filter(|_| sized))
                .flat_map(|(_, q)| [q[0], q[1], q[2], q[0], q[2], q[3]])
                .map(|p| self.point(p))
                .collect();
            PlacedPiece {
                name: &e.name,
                at: self.point(e.at),
                sized,
                edges: e.edges().map(|p| self.point(p)).to_vec(),
                faces,
                rod: e.held_at.map(|h| [self.point(h), self.point(e.at)]),
            }
        })
    }

    /// Every line it is drawn with: edges and rods.
    pub fn lines(self) -> impl Iterator<Item = Vec<[f64; 3]>> + 'a {
        (self.pieces()).flat_map(|p| {
            [Some(p.edges), p.rod.map(|r| r.to_vec())]
                .into_iter()
                .flatten()
        })
    }
}

impl TypeIndex {
    /// The rows of `types` (strings of `insulators`), one for each type.
    ///
    /// Expected cost: drawing each type once, on every core (0.1 s for a
    /// country's 1 556); a light library reads every type for it: made
    /// from the library as it was read.
    pub fn of(types: &StructureLibrary, insulators: &InsulatorLibrary) -> Self {
        let all: Vec<&ohl_structures::StructureType> = types.iter().collect();
        let row =
            |t: &&ohl_structures::StructureType| TypeRow::of(t, insulators, types.path(&t.id));
        let equipped = (all.iter())
            .filter(|t| !t.equipment.is_empty())
            .map(|t| (t.id.clone(), Equipped::of(t, insulators)))
            .collect();
        Self {
            rows: ohl_core::parallel::map_by_parts(&all, 16, row),
            equipped,
            poles: all.iter().any(|t| t.pole.is_some()),
        }
    }

    /// Whether some type has equipment (nothing else is looked at when none
    /// has).
    pub fn has_equipment(&self) -> bool {
        !self.equipped.is_empty()
    }

    /// The ids of the versions of types the routes' library sets hold.
    pub fn versions(
        libs: &ohl_line::route_libraries::RouteLibraries,
    ) -> std::collections::BTreeSet<&str> {
        (libs.sets.iter())
            .filter_map(|s| s.entries.get("structures"))
            .flat_map(|m| m.values().map(String::as_str))
            .collect()
    }

    /// The types as library set `set` of `libs` holds them: each under the id a
    /// structure names it by, in the set's own version; the versions the
    /// routes' sets hold are no types of their own. For a list to choose from:
    /// without the equipment.
    pub fn in_set(
        self: &std::sync::Arc<Self>,
        libs: &ohl_line::route_libraries::RouteLibraries,
        set: usize,
    ) -> std::sync::Arc<Self> {
        let versions = Self::versions(libs);
        if versions.is_empty() {
            return self.clone();
        }
        let row = |r: &TypeRow| {
            let version = libs.qualified(set, "structures", &r.id);
            let read = version.and_then(|v| self.get(v)).unwrap_or(r);
            TypeRow {
                id: r.id.clone(),
                ..read.clone()
            }
        };
        let plain = |r: &&TypeRow| !versions.contains(r.id.as_str());
        std::sync::Arc::new(Self {
            rows: self.rows.iter().filter(plain).map(row).collect(),
            ..Self::default()
        })
    }

    /// Whether some type can have a higher point than the line holds of its
    /// structures: equipment, or a pole ([`ohl_reports::heights::Tops`]).
    pub fn adds_to_heights(&self) -> bool {
        self.poles || self.has_equipment()
    }

    /// The equipment of the type `st` stands as.
    pub fn equipped(&self, versions: &TypeVersions, st: &Structure) -> Option<&Equipped> {
        if self.equipped.is_empty() {
            return None;
        }
        self.equipped.get(versions.type_of(st)?)
    }

    /// The same where `st` stands.
    pub fn placed(&self, versions: &TypeVersions, st: &Structure) -> Option<Placed<'_>> {
        let of = self.equipped(versions, st)?;
        let lift = (of.lifts.get(&st.extension)).or_else(|| of.lifts.get(&None));
        Some(Placed {
            of,
            feet: crate::scene::type_origin(st),
            turned: st.orientation_deg,
            lift: lift.copied().unwrap_or(0.0),
        })
    }

    /// The equipment on the structures of `line`, for its bill.
    pub fn on_line(&self, line: &ohl_line::Line) -> ohl_bom::equipment::OfLine {
        if self.equipped.is_empty() {
            return Default::default();
        }
        let versions = TypeVersions::of(line);
        ohl_bom::equipment::OfLine::new(line, |s| Some(self.equipped(&versions, s)?.pieces.clone()))
    }

    /// The row of type `id`.
    pub fn get(&self, id: &str) -> Option<&TypeRow> {
        let k = self.rows.binary_search_by(|r| r.id.as_str().cmp(id)).ok()?;
        Some(&self.rows[k])
    }

    /// The rows, in the order of their ids.
    pub fn iter(&self) -> std::slice::Iter<'_, TypeRow> {
        self.rows.iter()
    }

    /// Number of types.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}
