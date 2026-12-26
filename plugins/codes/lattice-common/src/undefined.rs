// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is not a number never ends as a pass (2026-12-26). A comparison
//! with NaN is false and `f64::max` and `min` drop it, so a check that
//! takes the larger of two usages or the smaller of two resistances loses
//! it without a word. Instead of guarding every such place, the values of
//! a call are looked at before its checks: one that is not a number, and
//! nothing is checked, said. OpenOHL's files hold none (they are refused
//! when read) and its solve gives none; this is the second lock.

use crate::groups::{BoltTension, Group, Load};
use crate::joints::{BoltGroup, Extra, PlateSteel, WeldInput};
use crate::model::{Member, MemberForces, Supported};

/// The first of `values` (what it is, the value) that is not a number.
fn first<'a>(values: impl IntoIterator<Item = (&'a str, f64)>) -> Option<&'a str> {
    values.into_iter().find(|(_, x)| x.is_nan()).map(|v| v.0)
}

/// The values of the list `x` that are given, all named `what`.
fn given(
    what: &str,
    x: impl IntoIterator<Item = Option<f64>>,
) -> impl Iterator<Item = (&str, f64)> {
    x.into_iter().flatten().map(move |x| (what, x))
}

/// What of member `m`, its forces `f` and the member it braces
/// (`supported`) is not a number, in words (none: everything is one).
pub fn of_member(
    m: &Member,
    f: &MemberForces,
    supported: &Option<Result<Supported, String>>,
) -> Option<&'static str> {
    let s = &m.section;
    let d = &m.design;
    let braced = supported.as_ref().and_then(|s| s.as_ref().ok());
    let forces = [f.axial, f.length]
        .into_iter()
        .chain(f.end_forces)
        .chain(f.span_load)
        .chain(f.lumped_load)
        .chain(braced.map(|s| s.force))
        .map(|x| ("a force or moment", x));
    let section = [s.area, s.iy, s.iz, s.j, s.i_min, s.e, s.g]
        .into_iter()
        .map(|x| ("a value of the section or its steel", x))
        .chain(given(
            "a value of the section or its steel",
            [
                s.wy,
                s.wz,
                s.yield_strength,
                s.ultimate,
                s.tension,
                s.compression,
                s.moment_y,
                s.moment_z,
            ],
        ));
    let lengths = [m.length, m.k]
        .into_iter()
        .chain(m.lk)
        .chain(d.length_ratios.into_iter().flatten())
        .map(|x| ("a buckling length", x));
    let capacities = given(
        "a capacity of the member",
        [m.capacity_tension, m.capacity_compression],
    );
    let member = given(
        "a value of the member's design data",
        [
            d.width_thickness,
            d.thickness,
            d.edge_distance,
            d.end_distance,
            d.spacing,
        ],
    );
    let bolts = d.bolts.iter().flat_map(|b| {
        given(
            "a value of its bolts",
            [Some(b.diameter), b.hole, b.shear_capacity, b.ultimate],
        )
    });
    let ends = d.ends.iter().flatten().flat_map(|e| {
        let b = e.bolts.unwrap_or_default();
        given(
            "a value of its connections",
            [
                e.onto_thickness,
                e.edge_distance,
                e.end_distance,
                e.pitch,
                b.diameter,
                b.hole,
                b.shear_capacity,
                b.shear_capacity_shank,
                b.ultimate,
            ],
        )
        .chain(e.gauges.iter().map(|g| ("a value of its connections", *g)))
    });
    let onto = m.onto.iter().flatten().flat_map(|o| {
        given(
            "a value of the leg it bolts onto",
            [Some(o.thickness), o.fu],
        )
    });
    first(
        forces
            .chain(section)
            .chain(lengths)
            .chain(capacities)
            .chain(member)
            .chain(bolts)
            .chain(ends)
            .chain(onto),
    )
}

/// What of a member's bolts in a plate is not a number ([`of_member`]).
pub fn of_plate(
    g: &BoltGroup,
    s: &PlateSteel,
    n: f64,
    x: &Extra,
    free: Option<f64>,
) -> Option<&'static str> {
    first(
        [n, x.shear, x.in_plane, x.out_of_plane, x.normal]
            .map(|x| ("a force or moment", x))
            .into_iter()
            .chain([g.diameter, g.span, g.width].map(|x| ("a value of the bolts", x)))
            .chain(given(
                "a value of the bolts",
                [g.hole, g.bolt_ultimate, g.pitch, g.end[0], g.end[1], g.edge],
            ))
            .chain(given(
                "a value of the plate",
                [Some(s.thickness), s.fy, s.fu, free],
            )),
    )
}

/// What of a weld is not a number ([`of_member`]).
pub fn of_weld(w: &WeldInput, force: f64, x: &Extra) -> Option<&'static str> {
    first(
        [force, x.in_plane, x.out_of_plane]
            .map(|x| ("a force or moment", x))
            .into_iter()
            .chain(given(
                "a value of the weld or its plates",
                [
                    w.size,
                    Some(w.length),
                    Some(w.angle),
                    w.fy,
                    Some(w.thickness[0]),
                    Some(w.thickness[1]),
                ],
            )),
    )
}

/// What of bolt `k` of the group `g` under its load `l`, pulled as `pull`
/// says, is not a number ([`of_member`]).
pub fn of_bolt(
    g: &Group,
    k: usize,
    l: &Load,
    pull: Option<(&BoltTension, f64)>,
) -> Option<&'static str> {
    let b = g.bolts.get(k)?;
    let distances = [&l.ends, &l.sides, &l.ahead].into_iter().flatten().copied();
    let packing = g.packings.iter().flat_map(|p| p.get(k).copied().flatten());
    // (Where every bolt is: a long joint's length.)
    let places = g.bolts.iter().flat_map(|b| b.at);
    let plies = g.plies.iter().flat_map(|p| [Some(p.thickness), p.fy, p.fu]);
    let pulled = pull.iter().flat_map(|(t, _)| {
        given("the bolt's tension capacity", [t.capacity]).chain(
            t.tees.iter().chain(&t.plates).flat_map(|x| {
                given(
                    "a value of a flange or plate it pulls",
                    [
                        Some(x.thickness),
                        x.fy,
                        Some(x.edge),
                        Some(x.web),
                        Some(x.width),
                    ],
                )
            }),
        )
    });
    first(
        [Some(l.force), pull.map(|p| p.1)]
            .into_iter()
            .flatten()
            .map(|x| ("the bolt's force", x))
            .chain(given(
                "a value of the bolt",
                [
                    Some(b.diameter),
                    b.hole,
                    b.ultimate,
                    b.shear_capacity,
                    b.shank,
                ],
            ))
            .chain(given("a distance of the bolt", distances))
            .chain(given("a packing's thickness", packing.map(Some)))
            .chain(given("a bolt's place", places.map(Some)))
            .chain(given("a value of a part it carries", plies))
            .chain(pulled),
    )
}
