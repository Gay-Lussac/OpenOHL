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

use crate::structure_picker::TypeRow;
use ohl_structures::{InsulatorLibrary, StructureLibrary};

/// The rows of a structure library's types, in the order of their ids.
#[derive(Debug, Default)]
pub struct TypeIndex(Vec<TypeRow>);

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
        Self(ohl_core::parallel::map_by_parts(&all, 16, row))
    }

    /// The row of type `id`.
    pub fn get(&self, id: &str) -> Option<&TypeRow> {
        let k = self.0.binary_search_by(|r| r.id.as_str().cmp(id)).ok()?;
        Some(&self.0[k])
    }

    /// The rows, in the order of their ids.
    pub fn iter(&self) -> std::slice::Iter<'_, TypeRow> {
        self.0.iter()
    }

    /// Number of types.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
