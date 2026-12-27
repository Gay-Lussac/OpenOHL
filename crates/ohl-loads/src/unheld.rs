// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What hangs on a structure and is in no solve: a string without a wire (or
//! whose wire a case removes), a counterweight on a wire point fixed to the
//! structure or where only a jumper ends, one at another section's clamp in an
//! assembly several share, a hinged post holding nothing
//! (2026-12-27; before, none of them loaded the structure: not on the safe
//! side). Each string has its weight and the wind on it, each counterweight
//! its weight, once, where they hang from:
//!
//! - a single string: at its top, as it hangs;
//! - several strings holding one wire point (a V), strings below strings: half
//!   of each at its two ends, a force at a wire point carried by the strings
//!   holding it along their directions **as drawn** (none pushes but a post or
//!   a string that may take compression). Simplification: not turned to where
//!   they would swing in the wind; what no string can carry along itself is
//!   shared equally between them. Their sum is always the whole load;
//! - a counterweight on a fixed post's top: at the post's base with its lever;
//! - a hinged post holding nothing: as it hangs with its brace
//!   ([`ohl_line::post::hinged_post_loads`] without a wire).
//!
//! No ice on them, as on the strings a wire hangs on.
//!
//! Not here, since counted where the loads are summed: the strings and
//! counterweights moving with a section's clamp, the strings and the
//! counterweight of a jumper's support clamp, the strings a jumper ends on,
//! the fixed posts. Those of a wire that did not solve are missing with it
//! ([`crate::CaseLoads::missing`]).

use std::collections::HashMap;

use nalgebra::{DMatrix, DVector, Vector3};
use ohl_line::solve::SectionShape;
use ohl_line::{InsulatorString, Line, Point, Structure};
use ohl_weather::WeatherCase;

use super::{LoadSource, MissingWire, Place, Sums, WireKind};

/// What the solves of a case have of a structure's strings and wire points
/// (its counterweights), by their numbers.
struct Has {
    strings: Vec<bool>,
    wires: Vec<bool>,
}

/// Whether nothing holds a fixed post's own load here (it is always summed).
fn fixed_post(s: &InsulatorString) -> bool {
    s.post && !s.hinged
}

/// Per structure of `line` with strings or counterweights, what is in the
/// solves: `shapes` the sections solved (one not there: as solved), `missing`
/// the wires that did not solve.
fn in_the_solves<'l>(
    line: &'l Line,
    shapes: &[SectionShape],
    missing: &[MissingWire],
) -> HashMap<&'l str, (&'l Structure, Has)> {
    let mut out: HashMap<&str, (&Structure, Has)> = line
        .structures
        .iter()
        .filter(|s| {
            s.strings.iter().any(|x| !fixed_post(x)) || s.wires.iter().any(|w| w.weight != 0.0)
        })
        .map(|s| {
            let has = Has {
                strings: s.strings.iter().map(fixed_post).collect(),
                wires: s.wires.iter().map(|w| w.weight == 0.0).collect(),
            };
            (s.id.as_str(), (s, has))
        })
        .collect();
    if out.is_empty() {
        return out;
    }
    let failed = |kind: WireKind, id: &str| missing.iter().any(|m| m.kind == kind && m.id == id);
    let solved: HashMap<&str, &SectionShape> =
        shapes.iter().map(|s| (s.section.as_str(), s)).collect();
    // The section points.
    let ends: std::collections::HashSet<(&str, u32)> = (line.sections.iter())
        .flat_map(|s| &s.points)
        .map(|p| (p.structure.as_str(), p.set))
        .collect();
    for section in &line.sections {
        let gone = failed(WireKind::Section, &section.id);
        let shape = solved.get(section.id.as_str());
        let broken = shape.map_or(&[][..], |s| &s.broken_spans);
        for (k, point) in section.points.iter().enumerate() {
            let Some((structure, has)) = out.get_mut(point.structure.as_str()) else {
                continue;
            };
            let Some(wire) = structure
                .wires
                .iter()
                .position(|w| w.set == Some(point.set))
            else {
                continue;
            };
            let moving = structure.moving_component(&structure.wires[wire].label);
            for &i in &moving.strings {
                has.strings[i] = true;
            }
            // Between two broken spans (or the end beside one) its strings
            // hang alone, without what hangs on them.
            let alone = !broken.is_empty()
                && k.checked_sub(1).is_none_or(|s| broken.contains(&s))
                && (k + 1 >= section.points.len() || broken.contains(&k));
            if gone {
                has.wires[wire] = true;
            }
            if gone || !(alone || moving.strings.is_empty()) {
                // Where several sections hang on one assembly one of them
                // solves it (the one with loads there), with the weights at
                // its own clamp and where no other wire hangs.
                let solves = shape
                    .is_none_or(|s| (s.attachment_loads.get(k)).is_some_and(|l| !l.is_empty()));
                for &i in &moving.wires {
                    let other = i != wire
                        && (structure.wires[i].set)
                            .is_some_and(|set| ends.contains(&(point.structure.as_str(), set)));
                    has.wires[i] |= gone || shape.is_none() || solves && !other;
                }
            }
        }
    }
    for jumper in &line.jumpers {
        let gone = failed(WireKind::Jumper, &jumper.id);
        // Its support clamps: their strings and what hangs at the clamp.
        for clamp in jumper.supports() {
            let id = (clamp.structure.as_deref())
                .or_else(|| jumper.from.point().map(|p| p.structure.as_str()));
            let Some((structure, has)) = id.and_then(|id| out.get_mut(id)) else {
                continue;
            };
            for (i, s) in structure.strings.iter().enumerate() {
                has.strings[i] |= s.wire == clamp.wire;
            }
            for (i, w) in structure.wires.iter().enumerate() {
                has.wires[i] |= w.label == clamp.wire;
            }
        }
        // Its ends where no section ends: the strings it ends on, a hinged
        // post's assembly whole.
        for point in [&jumper.from, &jumper.to]
            .into_iter()
            .filter_map(|e| e.point())
        {
            if ends.contains(&(point.structure.as_str(), point.set)) {
                continue;
            }
            let Some((structure, has)) = out.get_mut(point.structure.as_str()) else {
                continue;
            };
            let Some(wire) = structure
                .wires
                .iter()
                .position(|w| w.set == Some(point.set))
            else {
                continue;
            };
            let label = &structure.wires[wire].label;
            has.wires[wire] |= gone;
            if structure.strings_to(label).any(|s| s.post && s.hinged) {
                let moving = structure.component(label);
                moving.strings.iter().for_each(|&i| has.strings[i] = true);
                moving.wires.iter().for_each(|&i| has.wires[i] = true);
            } else {
                for (i, s) in structure.strings.iter().enumerate() {
                    has.strings[i] |= s.wire == *label;
                }
            }
        }
    }
    out.retain(|_, (_, has)| has.strings.iter().chain(&has.wires).any(|h| !h));
    out
}

/// Adds the loads of what is in no solve of the case ([the module](self)):
/// `shapes` its sections as solved, `missing` its wires that did not solve.
///
/// Expected cost: a walk through the section points; a structure with nothing
/// of the kind adds nothing (its loads stay bit for bit).
pub(super) fn add(
    sums: &mut Sums,
    w: &WeatherCase,
    shapes: &[SectionShape],
    missing: &[MissingWire],
    failed: &mut Vec<String>,
) {
    let line = sums.line;
    let has = in_the_solves(line, shapes, missing);
    if has.is_empty() {
        return;
    }
    for structure in &line.structures {
        let Some((_, has)) = has.get(structure.id.as_str()) else {
            continue;
        };
        let mut left = has.strings.iter().map(|h| !h).collect::<Vec<bool>>();
        let mut weights = has.wires.iter().map(|h| !h).collect::<Vec<bool>>();
        // An assembly the library does not have: nothing made up.
        for (x, left) in structure.strings.iter().zip(&mut left) {
            let named = x.insulator.as_deref().filter(|i| {
                !i.is_empty() && x.stiffness.is_none() && (x.weight == 0.0 || x.wind_area == 0.0)
            });
            if let Some(i) = named.filter(|_| *left) {
                *left = false;
                failed.push(format!(
                    "string {} of structure {}: its insulator assembly \"{i}\" is not in the \
                     insulator library, so its own weight and the wind on it are not known",
                    x.label, structure.id
                ));
            }
        }
        for k in 0..structure.strings.len() {
            if left[k] && structure.strings[k].post {
                free_post(sums, structure, k, w, &mut left, &mut weights);
            }
        }
        let mut forces: HashMap<&str, Vector3<f64>> = HashMap::new();
        for (x, _) in structure.strings.iter().zip(&left).filter(|(_, l)| **l) {
            let Some((_, own)) = ohl_line::post::own_load(line, structure, x, w) else {
                continue;
            };
            for end in [&x.top, &x.wire] {
                *forces.entry(end).or_default() += Vector3::from(own) / 2.0;
            }
        }
        for (x, _) in structure.wires.iter().zip(&weights).filter(|(_, l)| **l) {
            forces.entry(&x.label).or_default().z -= x.weight;
        }
        carry(sums, structure, forces);
    }
}

/// The hinged post `k` of `structure` with its assembly, as it hangs with
/// nothing at its top; where no balance is found its members are left to be
/// taken as drawn.
fn free_post(
    sums: &mut Sums,
    structure: &Structure,
    k: usize,
    w: &WeatherCase,
    left: &mut [bool],
    weights: &mut [bool],
) {
    let post = &structure.strings[k];
    let moving = structure.component(&post.wire);
    // (Something of it in a solve: only what is left, as drawn.)
    let whole = moving.strings.iter().all(|&i| left[i])
        && moving
            .wires
            .iter()
            .all(|&i| weights[i] || structure.wires[i].weight == 0.0);
    if !whole {
        return;
    }
    // The wind on one square metre of it.
    let unit = InsulatorString {
        weight: 0.0,
        wind_area: 1.0,
        ..post.clone()
    };
    let wind =
        ohl_line::post::own_load(sums.line, structure, &unit, w).map_or([0.0; 3], |(_, f)| f);
    let stiffness = sums.line.defaults.insulator_stiffness;
    let Ok((members, _)) = ohl_line::post::hinged_post_loads(
        structure, &post.wire, [0.0; 3], [0.0; 3], None, wind, stiffness,
    ) else {
        return;
    };
    // (A member below another: its top is no point of the structure.)
    if members.iter().any(|m| structure.point(&m.top).is_none()) {
        return;
    }
    for m in &members {
        let place = Place {
            structure: &structure.id,
            label: &m.top,
            at: m.at,
        };
        sums.add(place, m.on_top, &[], &LoadSource::Unheld);
    }
    moving.strings.iter().for_each(|&i| left[i] = false);
    moving.wires.iter().for_each(|&i| weights[i] = false);
}

/// Adds the `forces` (line axes, N) at the structure points and wire points
/// of `structure`, those at a wire point carried up the strings to the
/// structure: everything at one together, since what is slack under one part
/// of it may not be under all.
fn carry<'s>(
    sums: &mut Sums,
    structure: &'s Structure,
    mut forces: HashMap<&'s str, Vector3<f64>>,
) {
    let mut on = |label: &str, at: Point, f: Vector3<f64>| {
        if f != Vector3::zeros() {
            let place = Place {
                structure: &structure.id,
                label,
                at,
            };
            sums.add(place, f.into(), &[], &LoadSource::Unheld);
        }
    };
    // From the lowest wire points up.
    let mut open: Vec<&str> = structure.wires.iter().map(|w| w.label.as_str()).collect();
    while !open.is_empty() {
        let below = |label: &str| {
            (structure.strings.iter()).any(|s| s.top == label && open.contains(&s.wire.as_str()))
        };
        // (Strings in a ring are refused by the line's own check.)
        let k = open.iter().position(|label| !below(label)).unwrap_or(0);
        let label = open.remove(k);
        let Some(f) = forces.remove(label) else {
            continue;
        };
        let Some(wire) = structure.wire(label) else {
            continue;
        };
        if let Some(post) = structure.post_at(label) {
            on(&post.top, wire.position, f);
            continue;
        }
        let strings: Vec<&InsulatorString> = structure.strings_to(label).collect();
        if strings.is_empty() {
            on(label, wire.position, f);
            continue;
        }
        let shares = shares(structure, wire.position, &strings, f);
        for (s, share) in strings.into_iter().zip(shares) {
            *forces.entry(&s.top).or_default() += share;
        }
    }
    for p in &structure.points {
        if let Some(f) = forces.remove(p.label.as_str()) {
            on(&p.label, p.position, f);
        }
    }
}

/// How force `f` at `at` goes to the tops of the `strings` holding that point:
/// along each string as drawn, the smallest forces that carry it, no string
/// pushing that cannot; what is left (across all of them) equally between those
/// taking part. The shares add up to `f`.
fn shares(
    structure: &Structure,
    at: Point,
    strings: &[&InsulatorString],
    f: Vector3<f64>,
) -> Vec<Vector3<f64>> {
    let mut out = vec![Vector3::zeros(); strings.len()];
    // Their directions, up to their tops.
    let up: Vec<Vector3<f64>> = strings
        .iter()
        .map(|s| {
            let top = structure.node(&s.top).map_or(at, |n| n.position());
            let d = Vector3::from(top) - Vector3::from(at);
            d.try_normalize(0.0).unwrap_or_else(Vector3::z)
        })
        .collect();
    let mut holding: Vec<usize> = (0..strings.len()).collect();
    while holding.len() > 1 {
        let a = DMatrix::from_fn(3, holding.len(), |r, c| up[holding[c]][r]);
        let b = DVector::from_iterator(3, f.iter().map(|x| -x));
        let Ok(pull) = a.svd(true, true).solve(&b, 1e-9) else {
            break;
        };
        // The one that would push most, if it cannot: slack.
        let slack = (0..holding.len())
            .filter(|&c| {
                let s = strings[holding[c]];
                !s.post && s.compression.is_none() && pull[c] < -1e-9 * f.norm()
            })
            .min_by(|&x, &y| pull[x].total_cmp(&pull[y]));
        if let Some(c) = slack {
            holding.remove(c);
            continue;
        }
        let mut rest = f;
        for (c, &i) in holding.iter().enumerate() {
            out[i] = -up[i] * pull[c];
            rest -= out[i];
        }
        for &i in &holding {
            out[i] += rest / holding.len() as f64;
        }
        return out;
    }
    let n = holding.len() as f64;
    for i in holding {
        out[i] = f / n;
    }
    out
}

/// What the loads of `line` say of the strings and counterweights on no wire
/// and of the hinged posts holding nothing: that they are in the loads, and
/// how. Empty: none.
pub(super) fn notes(line: &Line) -> Vec<String> {
    let has = in_the_solves(line, &[], &[]);
    let free = ohl_line::post::free_hinged_posts(line);
    // (The posts' own assemblies are said below.)
    let of_a_free_post = |s: &Structure, wire: &str| {
        let moving = s.component(wire);
        (moving.strings.iter()).any(|&i| {
            free.iter()
                .any(|(id, post)| *id == s.id && *post == s.strings[i].label)
        })
    };
    let mut named = Vec::new();
    for s in &line.structures {
        let Some((_, has)) = has.get(s.id.as_str()) else {
            continue;
        };
        let strings = (s.strings.iter().zip(&has.strings))
            .filter(|(x, has)| !**has && (x.weight != 0.0 || x.wind_area != 0.0))
            .filter(|(x, _)| !of_a_free_post(s, &x.wire))
            .map(|(x, _)| &x.label);
        let weights = (s.wires.iter().zip(&has.wires))
            .filter(|(w, has)| !**has && !of_a_free_post(s, &w.label))
            .map(|(w, _)| &w.label);
        named.extend(
            strings
                .chain(weights)
                .map(|label| format!("{} {label}", s.id)),
        );
    }
    let more = named.len().saturating_sub(10);
    named.truncate(10);
    if more > 0 {
        named.push(format!("and {more} more"));
    }
    let free = free.iter().map(|(structure, post)| {
        format!(
            "hinged post {post} at {structure}: nothing holds it (free to pivot); its own and its \
             brace's weight and the wind on them are in {structure}'s loads, as they hang"
        )
    });
    (!named.is_empty())
        .then(|| {
            format!(
                "strings and counterweights on which no wire of this calculation hangs: their \
                 weight, and the wind on the strings, load the structures where they hang: {}",
                named.join(", ")
            )
        })
        .into_iter()
        .chain(free)
        .collect()
}
