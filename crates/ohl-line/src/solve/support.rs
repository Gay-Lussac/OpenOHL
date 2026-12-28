// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section's attachment points moved, and its stiffness there
//! (calculation levels 3 and 4 of the line solve, plan of 2026-11-15,
//! phase 2): what the coupling of structures and wires (in active
//! development, [`super::flexible`]) asks a section — "solved with these
//! points moved by these displacements, what are your forces on them and
//! how do they change when the points move?".
//!
//! - **Moved points** ([`super::Coupling::moved`]): each point of a
//!   structure that holds the section (a string's top on the structure, a
//!   wire point fixed to it, a post's top) placed at its position plus a
//!   given displacement (line axes, m), by structure and label — the
//!   labels the section reports its loads with
//!   ([`super::SectionShape::attachment_loads`]). The reference lengths
//!   (the stringing) stay as they are: displacements are measured from
//!   the structure as strung. None given (or all zero): the section is
//!   solved exactly as without, bit for bit.
//! - **Support stiffness** ([`super::Coupling::stiffness`],
//!   [`SupportStiffness`]): the wire model's tangent condensed to those
//!   points ([`ohl_wirefe::Model::support_stiffness`]), the whole
//!   bundle's.

use std::collections::BTreeMap;

use crate::{Line, Point, Section};

use super::{Built, Holder, v};

/// Displacements of structure points (line axes, m), by structure id and
/// point label (as [`super::Support::label`] names them).
pub type PointMoves = BTreeMap<(String, String), Point>;

/// A point of a structure in a section's support stiffness.
#[derive(Debug, Clone, PartialEq)]
pub struct SupportPoint {
    /// The section point (index) it holds.
    pub point: usize,
    /// Its structure.
    pub structure: String,
    /// Its label (as the section's attachment loads name it).
    pub label: String,
}

/// A section's stiffness at the structure points holding it, as solved:
/// moving them by δ (line axes, m; x, y, z per point in the order of
/// `points`) changes the force the section puts on them by −K δ. The
/// whole bundle's (the model is one subconductor's, times the bundle).
///
/// The tangent of the solved model: exact for the elements as solved; it
/// leaves out what the model re-solves around them — the sheaves'
/// sharing of a section in the blocks (each case shares its length out
/// again), the secant on stress-strain curves, the ice and wind per
/// stretched metre's dependence on the stretch, the jumpers' pull (a
/// load of its own pass). The coupling's iteration needs only an
/// approximate stiffness: an error costs iterations, never accuracy.
#[derive(Debug, Clone, PartialEq)]
pub struct SupportStiffness {
    /// The points, in the matrix's order (3 rows each).
    pub points: Vec<SupportPoint>,
    /// K, N/m: 3 × points square, symmetric.
    pub matrix: nalgebra::DMatrix<f64>,
}

/// The holders with their structure points moved: by `coupling`'s moves
/// ([`super::Coupling::moved`]) and, unless those are measured from the
/// structures as strung ([`super::Coupling::strung`]: the coupled solve
/// of levels 3 and 4), by the line's reference state in use
/// ([`Line::reference_move`], phase 5b) — the one place a section solve
/// takes it. Only points on a structure move — not another section's
/// clamp held where given. A zero displacement is not added; with
/// neither (no moves, no reference state in use) the positions stay the
/// same bit for bit.
pub(super) fn move_points(
    holders: &mut [Holder],
    section: &Section,
    line: &Line,
    coupling: &super::Coupling,
) {
    let reference = !coupling.strung && line.reference_in_use().is_some();
    if coupling.moved.is_empty() && !reference {
        return;
    }
    for (holder, point) in holders.iter_mut().zip(&section.points) {
        let post = holder.shape == super::Shape::Post;
        let mut moved = None;
        for (label, position, other) in &mut holder.fixed {
            if other.is_some() {
                continue;
            }
            let given = coupling
                .moved
                .get(&(point.structure.clone(), label.clone()))
                .copied();
            let kept = if reference {
                line.reference_move(&point.structure, label)
            } else {
                None
            };
            let u = match (given, kept) {
                (Some(a), Some(b)) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => continue,
            };
            if u != [0.0; 3] {
                *position += v(u);
                moved = Some(u);
            }
        }
        // The top of a post that gives way moves with its springs' far ends.
        if let Some(u) = moved.filter(|_| post) {
            for (_, position, _) in &mut holder.free {
                *position += v(u);
            }
        }
    }
}

/// The support stiffness of a solved section (`built`, `solution`) at
/// the structure points of the holders that report their loads (as
/// [`super::SectionShape::attachment_loads`] does), times `bundle`. Err:
/// why it could not be found (the wire model's error).
pub(super) fn stiffness(
    built: &Built,
    solution: &ohl_wirefe::Solution,
    holders: &[Holder],
    section: &Section,
    bundle: f64,
) -> Result<SupportStiffness, String> {
    let mut points: Vec<SupportPoint> = Vec::new();
    let mut nodes = Vec::new();
    // The point of each node: its own, but a post's springs share theirs.
    let mut point_of = Vec::new();
    for (k, ((supports, holder), dead)) in built
        .supports
        .iter()
        .zip(holders)
        .zip(&built.dead)
        .enumerate()
    {
        if !holder.reports || *dead {
            continue;
        }
        for (i, (label, node)) in supports.iter().enumerate() {
            if i == 0 || holder.shape != super::Shape::Post {
                points.push(SupportPoint {
                    point: k,
                    structure: section.points[k].structure.clone(),
                    label: label.clone(),
                });
            }
            point_of.push(points.len() - 1);
            nodes.push(*node);
        }
    }
    let matrix = built
        .model
        .support_stiffness(solution, &nodes)
        .map_err(|e| e.to_string())?
        * bundle;
    if points.len() == nodes.len() {
        return Ok(SupportStiffness { points, matrix });
    }
    // The far ends of a post's springs move together: their rows and columns
    // summed.
    let mut summed = nalgebra::DMatrix::zeros(3 * points.len(), 3 * points.len());
    for (i, &a) in point_of.iter().enumerate() {
        for (j, &b) in point_of.iter().enumerate() {
            for (r, c) in (0..3).flat_map(|r| (0..3).map(move |c| (r, c))) {
                summed[(3 * a + r, 3 * b + c)] += matrix[(3 * i + r, 3 * j + c)];
            }
        }
    }
    let matrix = summed;
    Ok(SupportStiffness { points, matrix })
}
