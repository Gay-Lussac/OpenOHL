// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a country server keeps beside each write (ADR-0013, phase 5), and
//! what a replica of one of its models needs. Nothing here changes what a
//! project file holds or how the desktop works alone.
//!
//! - **Routes of objects** ([`Session::object_routes`]): the routes a line
//!   object is on, counted as the rules of shared towers count them
//!   ([`crate::shared`]): the server keeps them in its database with every
//!   write (`object.routes`) so that the operation stream, the working
//!   sets and the rights can ask "what of route R".
//! - **References of objects** ([`Session::object_refs`]): what a line
//!   object refers to — the reference index's targets
//!   ([`ohl_line::index`]) — kept as rows (`object_ref`).
//! - **The next log number** ([`Session::set_next_seq`]): a network numbers
//!   the log entries of all its models in one sequence, so a replica of one
//!   model sees gaps; it takes the server's number for the entry an
//!   operation makes, and the same entries then carry the same numbers on
//!   both sides.

use std::collections::BTreeSet;

use ohl_line::Line;

use ohl_line::index::{LineIndex, Target};

use crate::in_place::{kind_of, of_kind};
use crate::{Kind, Session};

impl Session {
    /// The number the next log entry takes (`None`: the next of the store,
    /// as always). Taken by the next entry only; a replica of a network's
    /// model sets it before it replays an operation that made entries on
    /// the server, and clears it after.
    pub fn set_next_seq(&self, seq: Option<i64>) {
        *self.next_seq.lock().expect("not poisoned") = seq;
    }

    /// The routes of line objects of the line worked on, one set per
    /// object asked: a route itself; an alignment its route; an alignment
    /// point its alignments'; a structure the routes it gives itself, else
    /// those of the alignment points tied to it and of the alignments
    /// passing near it; a section those all its structures share (else
    /// those of any); a jumper those of the sections at its ends; a spacer
    /// its sections'. Objects that are not line objects (meta, libraries,
    /// reports) and objects not in the line: none.
    ///
    /// Expected cost: a lookup per object in the reference index; the
    /// first structure without routes of its own nor tied alignment points
    /// makes the search grid of the alignments once.
    pub fn object_routes(&mut self, objects: &[(Kind, String)]) -> Vec<BTreeSet<String>> {
        self.routes_of_objects(objects)
    }

    /// What line object `kind`/`id` of the line worked on refers to: other
    /// objects (kind, id, `None`), and wire points of structures (the
    /// structure, `Some(set)`), each once. Not a line object, or not in the
    /// line: nothing.
    pub fn object_refs(&mut self, kind: Kind, id: &str) -> Vec<(Kind, String, Option<u32>)> {
        self.line_index();
        refs_in(
            &self.line,
            self.index.as_ref().expect("made above"),
            kind,
            id,
        )
    }

    /// The line objects of the line worked on referring to line object
    /// `kind`/`id` (the alignments through an alignment point, the sections
    /// on a structure, …), each once.
    pub fn object_referrers(&mut self, kind: Kind, id: &str) -> Vec<(Kind, String)> {
        let Some(of) = of_kind(kind) else {
            return Vec::new();
        };
        self.line_index();
        let index = self.index.as_ref().expect("made above");
        let mut out: Vec<(Kind, String)> = index
            .referrers(&Target::Object(of, id.to_owned()))
            .map(|(of, id)| (kind_of(*of), id.clone()))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The part of the line worked on that drawing a tile reads (country
    /// server, phase 6: the tile packager's input instead of a copy of the
    /// whole line): the line's settings and, in the line's order,
    ///
    /// - `structures` and `alignments` (with their points and routes);
    /// - for each of `sections`, what solving it alone reads (the
    ///   packager's sub-line): its structures; every section and jumper at
    ///   them (a jumper tapped on a span of a section there too, with what
    ///   its taps lead to); its spacers and the sections they join; the
    ///   structures of every section kept; the alignments whose points'
    ///   bounds come within `near` of those structures, with their points
    ///   and routes; the structures' own routes.
    ///
    /// Taken from the session's line by its reference index: it costs what
    /// the tile holds, not the size of the line. A section's sub-line made
    /// from it is the one made from the whole line (tested in the
    /// packager, bit for bit).
    pub fn drawing_part(
        &mut self,
        structures: &[String],
        sections: &[String],
        alignments: &[String],
        near: f64,
    ) -> Line {
        self.line_index();
        let index = self.index.as_ref().expect("made above");
        ohl_line::part::part_of(&self.line, index, structures, sections, alignments, near)
    }

    /// Whether the line worked on takes anything from the structure
    /// libraries ([`crate::libraries::needed`]): a structure with a type,
    /// or a string that names an insulator assembly.
    pub fn any_typed(&self) -> bool {
        crate::libraries::needed(&self.line)
    }
}

/// [`Session::drawing_part`] of any line (phase 12: an offline working
/// set's neighbours, taken again from the part the server wrote — the
/// same sub-line for the sections it holds whole): [`ohl_line::part::line_part`].
pub fn line_part(
    line: &Line,
    structures: &[String],
    sections: &[String],
    alignments: &[String],
    near: f64,
) -> Line {
    ohl_line::part::line_part(line, structures, sections, alignments, near)
}

/// How far around a section the alignments are read when it is solved
/// alone, m ([`ohl_line::part::SOLVE_NEAR`]).
pub const SOLVE_NEAR: f64 = ohl_line::part::SOLVE_NEAR;

pub(crate) use ohl_line::part::solve_reads;

/// [`Session::object_refs`] of `line` with its `index`.
pub(crate) fn refs_in(
    line: &Line,
    index: &LineIndex,
    kind: Kind,
    id: &str,
) -> Vec<(Kind, String, Option<u32>)> {
    let Some(item) = of_kind(kind).and_then(|of| index.get(line, of, id)) else {
        return Vec::new();
    };
    item.targets()
        .into_iter()
        .map(|t| match t {
            Target::Object(of, id) => (kind_of(of), id, None),
            Target::Point(structure, set) => (Kind::Structure, structure, Some(set)),
        })
        .collect()
}
