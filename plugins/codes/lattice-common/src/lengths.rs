// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A member's buckling lengths from its bracing as both codes work them out
//! (from both plugins' `lengths`, 2026-12-25): which points of its run hold
//! it, the stretch about each axis, the length free to twist, what is said
//! of a free end. Which members count as bracing, what else holds a point
//! and the axes are each code's own (its plugin's `lengths`).

use crate::bracing::{Axis, Bracing, End, Held, Point, Restraint, Span, span};
use crate::model::Member;

/// Whether member `m` gives its own buckling lengths: they win. The `lk` of
/// a piece cut at an attachment point is not given: the whole member's.
pub fn given(m: &Member) -> bool {
    (m.lk.is_some() && !m.lk_from_cut) || m.k != 1.0 || m.design.length_ratios.is_some()
}

/// Buckling about the section's y: the displacement along its z.
pub const ABOUT_Y: Axis = Axis {
    name: "y",
    displacement: Some([0.0, 1.0]),
    any: false,
};

/// Buckling about the section's z: the displacement along its y.
pub const ABOUT_Z: Axis = Axis {
    name: "z",
    displacement: Some([1.0, 0.0]),
    any: false,
};

/// The section's principal axes u and v, local y and z (none: not known).
/// Buckling about v displaces along u, about u along v.
pub fn principal(m: &Member) -> Option<[[f64; 2]; 2]> {
    let a = m.section.properties.as_ref()?.principal_angle;
    Some([[a.cos(), a.sin()], [-a.sin(), a.cos()]])
}

/// How each point of `b` holds the run, and the members not counted there
/// in words ("D3 at N4"): inside the run a member is left out by the code's
/// rule `left_out`; a run's end at a joint other members frame into is a working
/// point, the end of a bar's theoretical length, held every way as the
/// member's own ends always were; so is a support, and a point the code
/// says (`forced`, with whether it is inside the run).
pub fn held(
    b: &Bracing,
    left_out: impl Fn(&Restraint) -> bool,
    forced: impl Fn(&Point, bool) -> bool,
) -> (Vec<Held>, Vec<String>) {
    let mut dropped: Vec<String> = Vec::new();
    let held = b
        .points
        .iter()
        .map(|p| {
            let inside = !b.is_end(p.at);
            let mut dirs = Vec::new();
            for r in &p.restraints {
                if inside && !r.member.is_empty() && left_out(r) {
                    let w = format!("{} at {}", r.member, p.name());
                    if !dropped.contains(&w) {
                        dropped.push(w);
                    }
                    continue;
                }
                dirs.push(r.direction);
            }
            let end_node = !inside && !p.restraints.is_empty();
            Held::new(dirs, p.support || end_node || forced(p, inside))
        })
        .collect();
    (held, dropped)
}

/// Member `m`'s stretch about `axis` in its run `b`, held as `held` (its
/// own length where it is not in the run).
pub fn stretch(m: &Member, b: &Bracing, held: &[Held], axis: &Axis) -> Span {
    span(b, &m.id, held, axis)
        .unwrap_or_else(|| Span {
            length: m.length,
            ends: [End::Own(0), End::Own(1)],
            between: [m.joints[0].clone(), m.joints[1].clone()],
            points: [None, None],
            free: false,
            unheld: false,
        })
        .snapped(m.length)
}

/// The length member `m` is free to twist over, m: held at every point
/// anything holds.
pub fn twist(m: &Member, b: &Bracing, held: &[Held]) -> f64 {
    let axis = Axis {
        name: "twist",
        displacement: None,
        any: true,
    };
    span(b, &m.id, held, &axis).map_or(m.length, |s| s.snapped(m.length).length)
}

/// What is said of the stretches `spans` about `axes` that nothing holds or
/// that end free.
pub fn free_notes(axes: &[Axis], spans: &[Span]) -> Vec<String> {
    axes.iter()
        .zip(spans)
        .filter_map(|(a, s)| {
            if s.unheld {
                Some(format!(
                    "nothing holds its run about {}: twice the run's length taken — a mechanism \
                     unless the joints' bending holds it, not checked",
                    a.name
                ))
            } else if s.free {
                Some(format!(
                    "about {} a free end ({}–{}): a cantilever, twice its length",
                    a.name, s.between[0], s.between[1]
                ))
            } else {
                None
            }
        })
        .collect()
}

/// A key of a member's lengths (the capacities' store): the numbers they
/// are made of mixed one after the other.
#[derive(Debug, Clone, Copy)]
pub struct Key(u64);

impl Default for Key {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Key {
    /// Mixes `x` in.
    pub fn mix(&mut self, x: u64) {
        self.0 = (self.0 ^ x).wrapping_mul(0x0100_0000_01b3);
    }

    /// The key.
    pub fn value(self) -> u64 {
        self.0
    }
}
