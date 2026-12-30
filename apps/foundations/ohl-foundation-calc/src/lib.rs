// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The calculator of OpenOHL's foundations application: from a foundation,
//! the ground and a structure's loads to resistances and rotations by
//! published methods. It gives **no verdict** and holds no value of any
//! standard: what a ratio or a rotation may be, the factors on loads,
//! ground and resistances, and the depths asked for are a norm plugin's.
//! The numbers in the methods are their sources' own.
//!
//! A pole set in the ground, one block under one foot, or separate footings
//! under the legs of a structure.
//! - [`broms`]: failure in sand, and in clay;
//! - [`hays`]: failure in clay;
//! - `along`: what a pole or block has in it along its depth;
//! - [`ivey`]: ground with cohesion and friction, for comparison;
//! - [`sulzberger`]: the rotation of a block, as published;
//! - [`springs`]: the rotation in full equilibrium, on the same springs;
//! - [`beam`]: a pole that bends in the ground, on the same springs;
//! - [`bearing`]: what the ground under a base can carry;
//! - [`downhill`]: what ground that falls away beside it gives less;
//! - [`uphill`]: the push of the higher ground on a slope;
//! - [`uplift`]: a footing pulled up;
//! - [`movement`]: how far a footing settles, rises and tilts, and what that
//!   does to the structure on it;
//! - [`giving`]: the same movements as the structure's calculation takes them;
//! - [`group`]: a footing's pad and its micropiles on common springs;
//! - [`frame`]: footings tied to a frame by beams, with the ground;
//! - [`wide`]: beams that are the footing, across their width;
//! - [`plate`]: a plate that bends on its bed; [`slab`]: the slab under all legs as one;
//! - [`slope`]: the slope as a whole, sliding with the foundation on it;
//! - [`within`]: what the concrete and the steel inside take.
//!
//! Theory: `docs/theory/foundations.md`.

mod along;
pub mod beam;
pub mod bearing;
mod bending;
pub mod broms;
mod buckle;
mod carried;
pub mod column;
pub mod downhill;
pub mod feet;
mod fine;
mod footings;
pub mod frame;
pub mod framed;
pub mod giving;
pub mod group;
pub mod hays;
pub mod hold;
pub mod ivey;
mod methods;
pub mod movement;
mod on_piles;
pub mod pairs;
mod pile_axis;
mod piled;
pub mod plane;
pub mod plate;
pub mod report;
pub mod result;
mod root;
pub mod search;
pub mod sections;
pub mod site;
pub mod slab;
pub mod slope;
pub mod springs;
pub mod sulzberger;
mod tied;
pub mod uphill;
pub mod uplift;
mod water;
pub mod wide;
pub mod within;

use column::Column;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::{GroundProfile, less_steep};
use ohl_foundation_model::loads::SupportLoads;
use ohl_foundation_model::parts::EntryOrigin;

pub use result::{FootResult, Results};
use result::{RESULTS_FORMAT, RESULTS_VERSION, Value};
use site::Site;

/// The largest rotation allowed, given by whoever knows the rule for it.
#[derive(Debug, Clone, PartialEq)]
pub struct RotationLimit {
    /// Its tangent.
    pub tan: f64,
    /// Whose value it is, in words.
    pub source: String,
}

/// What is calculated.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    /// The foundation.
    pub foundation: &'a FoundationType,
    /// The ground.
    pub ground: &'a GroundProfile,
    /// The loads.
    pub loads: &'a SupportLoads,
    /// The largest rotation (none: rotations are given without a ratio).
    pub rotation_limit: Option<&'a RotationLimit>,
    /// The program, for the results.
    pub software: &'a str,
}

/// Calculates every method that applies. The error says what cannot be
/// calculated at all; a value missing for one method is said there.
pub fn calculate(input: &Input) -> Result<Results, String> {
    calculate_with(input, &[])
}

/// The same with the push of the ground uphill ([`uphill`]) `times` as large
/// in each load case (none given: 1): what a design code puts on loads that
/// are not the structure's own weight.
pub fn calculate_with(input: &Input, times: &[f64]) -> Result<Results, String> {
    input.foundation.check()?;
    input.ground.check()?;
    input.loads.check()?;
    if let Some(l) = input.rotation_limit
        && !(l.tan.is_finite() && l.tan > 0.0)
    {
        return Err("the largest rotation is not above 0".into());
    }
    if let Some((foundation, ground)) = slipped(input.foundation, input.ground) {
        let weaker = Input {
            foundation: &foundation,
            ground: &ground,
            ..*input
        };
        let mut out = calculate_with(&weaker, times)?;
        out.notes.insert(0, strength_left(input.ground));
        return Ok(out);
    }
    if let Some(foundation) = input.foundation.slab_as_footing() {
        return on_a_slab(input, &foundation, times);
    }
    let feet = &input.loads.feet;
    if input.foundation.footing.is_none() && feet.len() != 1 {
        return Err(format!(
            "structure {} stands on {} feet: a pole in the ground or a block takes one, pads under \
             each leg one each ([footing] in the file)",
            input.loads.structure,
            feet.len()
        ));
    }
    apart(input)?;
    let columns = column::columns(input)?;
    let mut sites = sites(input, &columns)?;
    if input.foundation.frame.is_some() {
        framed::prepare(&mut sites, input)?;
    }
    let pushes = uphill::pushes(&sites, input);
    match pushes.and_then(|all| Ok((all, uphill::across(&sites, input)?))) {
        Ok((all, _)) if all.is_empty() => {
            let mut out = by_every_method(input, &columns, &sites);
            out.notes.extend(uphill::left_out(&sites, input.ground));
            Ok(out)
        }
        Ok((all, across)) => {
            let mut without = by_every_method(input, &columns, &sites);
            let loads = uphill::added(input.loads, &all, times);
            let pushed = Input {
                loads: &loads,
                ..*input
            };
            let mut with = by_every_method(&pushed, &columns, &sites);
            uphill::on_chimneys(&mut with, input.loads, &all, times);
            if let Some(across) = &across {
                uphill::on_beams(&mut with, input.loads, across, times);
            }
            if input.foundation.block.is_some() {
                let above = uphill::at_the_surface(&all, &sites);
                let loads = uphill::added(input.loads, &above, times);
                let pushed = Input {
                    loads: &loads,
                    ..*input
                };
                let mut there = by_every_method(&pushed, &columns, &sites);
                uphill::largest_as_in(&mut with, &there);
                if input.foundation.inside_parts().cage.is_some() {
                    uphill::turned(&mut there, &loads);
                    uphill::turned_as_in(&mut with, there);
                    uphill::turned(&mut without, input.loads);
                }
            }
            let mut out = uphill::worse(with, &without);
            uphill::say(&mut out, all, times, &sites);
            Ok(out)
        }
        Err(missing) => {
            let mut out = by_every_method(input, &columns, &sites);
            out.not_calculated.push(uphill::not_known(&missing));
            Ok(out)
        }
    }
}

/// Said first of a foundation with entries of the library whose values are
/// invented, then of one with values nobody has confirmed.
fn not_to_build_on(f: &FoundationType) -> Vec<String> {
    let of = |invented: bool| {
        let all = f.entries_to_confirm().into_iter();
        let own = all.filter(|(_, o)| (*o == EntryOrigin::Example) == invented);
        let words: Vec<String> = own
            .map(|(what, o)| match invented {
                true => what,
                false => format!("{what}: {}", o.words()),
            })
            .collect();
        (!words.is_empty()).then(|| words.join("; "))
    };
    let invented = of(true).map(|all| {
        format!(
            "FOR NO REAL FOUNDATION, NOT ON THE SAFE SIDE: calculated with invented values of the \
             library ({all}); the real ones can be lower; safe once the entries are replaced by \
             real ones"
        )
    });
    let open = of(false).map(|all| {
        format!(
            "NOT ON THE SAFE SIDE: calculated with values of the library that nobody has \
             confirmed ({all}); the real ones can be lower; safe once a data sheet, a test or a \
             standard gives them and the entry says so"
        )
    });
    invented.into_iter().chain(open).collect()
}

/// The foundation under the loads of `input` as they are, by every method
/// that applies.
fn by_every_method(input: &Input, columns: &[Column], sites: &[Site]) -> Results {
    let feet = &input.loads.feet;
    let framed = (input.foundation.frame.as_ref()).map(|_| framed::all(sites, input));
    let site = &sites[0];
    let mut left_out = not_calculated(site, input);
    left_out.extend(downhill::not_calculated(sites, input.ground));
    let (feet, movement, frame) = if let Some(f) = framed {
        left_out.splice(0..0, f.not_calculated);
        let mut frame = f.frame;
        frame.extend(pairs::all(input, columns));
        (f.feet, Some(f.movement), frame)
    } else {
        let feet: Vec<FootResult> = (feet.iter().zip(sites))
            .map(|(foot, site)| {
                let mut all = methods::all(site, input);
                along::note(site, input, &mut all);
                FootResult::new(&foot.id, all, input.loads.cases.len())
            })
            .collect();
        let movement = (site.pad())
            .then(|| movement::of_structure(input, &feet))
            .flatten();
        (feet, movement, Vec::new())
    };
    let whole = if site.pad() {
        footings::as_a_whole(sites, input)
    } else {
        None
    };
    let mut notes: Vec<String> = not_to_build_on(input.foundation);
    notes.extend(input.loads.notes.iter().cloned());
    // (Where the ground differs, so can what is taken for it.)
    for note in sites.iter().flat_map(|s| &s.notes) {
        if !notes.contains(note) {
            notes.push(note.clone());
        }
    }
    notes.extend(column::notes(columns, sites, input));
    for f in &input.loads.failed {
        // (On giving feet the reason is what came of it, not that it was
        // not solved.)
        if f.on_giving() {
            // (That it fails is a result.)
            let mark = if f.why.starts_with("fails") {
                ""
            } else {
                "NOT ON THE SAFE SIDE: "
            };
            notes.push(format!("{mark}load case \"{}\": {}", f.case, f.why));
            continue;
        }
        notes.push(format!(
            "NOT ON THE SAFE SIDE: load case \"{}\" is not calculated, the structure has no \
             result for it ({}); it can be the governing one; safe once it is solved",
            f.case, f.why
        ));
    }
    Results {
        format: RESULTS_FORMAT,
        version: RESULTS_VERSION,
        software: input.software.to_owned(),
        structure: input.loads.structure.clone(),
        foundation: input.foundation.id.clone(),
        ground: input.ground.id.clone(),
        measures: measures(site, input, columns),
        under: column::said(columns, input),
        feet,
        whole,
        movement,
        frame,
        inside: Vec::new(),
        slope: None,
        notes,
        not_calculated: left_out,
        to_confirm: (input.ground.to_confirm().into_iter())
            .chain(input.foundation.to_confirm())
            .collect(),
        from_uphill: Vec::new(),
    }
}

/// The ground and a pit's fill with the strengths left after a slip; none:
/// nothing is said of one, or they are taken already.
pub fn slipped(
    foundation: &FoundationType,
    ground: &GroundProfile,
) -> Option<(FoundationType, GroundProfile)> {
    let weaker = ground.weakened()?;
    let mut foundation = foundation.clone();
    if let (Some(left), Some(fill)) = (
        weaker.taken_times,
        (foundation.footing.as_mut()).and_then(|f| f.fill.as_mut()),
    ) {
        fill.friction_angle.value = less_steep(fill.friction_angle.value, left);
    }
    Some((foundation, weaker))
}

/// What is said of the strength `ground` has left after a slip.
pub fn strength_left(ground: &GroundProfile) -> String {
    let Some(v) = &ground.strength_left else {
        return String::new();
    };
    let origin = v.origin.unwrap_or(ground.origin).words();
    let of = [origin, &v.source]
        .map(str::trim)
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "the ground has slipped: {:.0} % of its strength is left ({of}). Taken under every foot \
         (safe side): the tangent of the friction angles, the cohesion, the undrained, bond and \
         rock strengths and the friction beside the foundation; what a pile held in a load test \
         stays as given",
        100.0 * v.value
    )
}

/// The foundation under every foot, each in its own of `columns`.
fn sites<'a>(input: &Input<'a>, columns: &'a [Column]) -> Result<Vec<Site<'a>>, String> {
    (input.loads.feet.iter().zip(columns).enumerate())
        .map(|(index, (foot, column))| {
            let site = |ground| {
                let foundation = column.foundation.as_ref().unwrap_or(input.foundation);
                let mut site = Site::new(foundation, ground, foot)?;
                site.index = index;
                site.clear = clear(input, index);
                if column.foundation.is_none() {
                    site.foot += column.higher;
                }
                Ok::<_, String>(site)
            };
            let mut at = site(&column.ground)?;
            at.low = column.low.as_ref().map(site).transpose()?.map(Box::new);
            at.levels = column.levels.iter().map(site).collect::<Result<_, _>>()?;
            if at.differs_round(input.ground) {
                at.whole = Some((input.ground, foot.position));
            }
            // (What they hold does not depend on the water.)
            let bonds = at.bonds_along(input.ground, foot.position);
            if let Some(low) = &mut at.low {
                low.along.clone_from(&bonds);
            }
            at.along = bonds;
            Ok(at)
        })
        .collect()
}

/// A slab under all four legs, as one stiff footing.
fn on_a_slab(input: &Input, foundation: &FoundationType, times: &[f64]) -> Result<Results, String> {
    let loads = framed::on_one(input.loads)?;
    reaches(foundation, input.loads)?;
    let as_footing = Input {
        foundation,
        loads: &loads,
        ..*input
    };
    let mut out = calculate_with(&as_footing, times)?;
    out.notes.insert(0, SLAB.to_owned());
    let of_separate = &FOOTINGS_LEAVE_OUT[1..];
    (out.not_calculated).retain(|t| !of_separate.contains(&t.as_str()));
    let gives = (input.loads.cases.iter()).any(|c| c.solve.starts_with(giving::ON_GIVING));
    let mut leaves_out: Vec<String> = SLAB_LEAVES_OUT.map(str::to_owned).to_vec();
    leaves_out.truncate(if gives { 1 } else { 2 });
    let columns = column::columns(&as_footing)?;
    let sites = sites(&as_footing, &columns)?;
    let mut bends = slab::methods(input, &sites[0]);
    if bends[0].missing.is_empty() {
        slab::NOT_COMPARED.clone_into(&mut leaves_out[0]);
        if !out.from_uphill.is_empty() {
            (bends.iter_mut()).for_each(|m| m.assumptions.push(slab::pushed()));
        }
    }
    out.frame.append(&mut bends);
    out.not_calculated.splice(0..0, leaves_out);
    Ok(out)
}

/// Whether `foundation`, a slab as one footing, reaches under all feet.
fn reaches(foundation: &FoundationType, loads: &SupportLoads) -> Result<(), String> {
    if let Some(f) = &foundation.footing
        && !framed::stand_on(loads, [f.width, f.length])
    {
        return Err(format!(
            "foundation {}: the slab does not reach under all legs of structure {}",
            foundation.id, loads.structure
        ));
    }
    Ok(())
}

const SLAB: &str = "the slab is taken as one stiff body under all legs: their loads are summed at \
                    its middle, its tilt is the structure's, and its four chimneys count as one of \
                    twice their width";

const SLAB_LEAVES_OUT: [&str; 2] = [
    "NOT ON THE SAFE SIDE: how the slab bends is not calculated, nor its \
                          strength or how the legs punch through it: a slab that bends presses more \
                          under the legs than a stiff one, and its middle can rise; safe once it is \
                          designed as a plate on the ground",
    "NOT ON THE SAFE SIDE: the slab's tilt is not given back to the structure, which leans with it \
     and gets a little more moment; safe once the structure is calculated with the tilt given",
];

/// Whether the pads of a structure's footings lie apart; the error names
/// two that do not.
fn apart(input: &Input) -> Result<(), String> {
    let Some(f) = &input.foundation.footing else {
        return Ok(());
    };
    let feet = &input.loads.feet;
    for (k, a) in feet.iter().enumerate() {
        for b in &feet[..k] {
            let [x, y] = [0, 1].map(|i| (a.position[i] - b.position[i]).abs());
            if x < f.width.si() && y < f.length.si() {
                return Err(format!(
                    "foundation {}: the pads under feet {} and {} overlap",
                    input.foundation.id, b.id, a.id
                ));
            }
        }
    }
    Ok(())
}

/// The smallest distance in plan from the pad under foot `k` to another
/// foot's, m.
fn clear(input: &Input, k: usize) -> Option<f64> {
    let f = input.foundation.footing.as_ref()?;
    let feet = &input.loads.feet;
    let pad = [f.width.si(), f.length.si()];
    (feet.iter().enumerate())
        .filter(|(i, _)| *i != k)
        .map(|(_, b)| {
            let [x, y] =
                [0, 1].map(|i| ((feet[k].position[i] - b.position[i]).abs() - pad[i]).max(0.0));
            x.hypot(y)
        })
        .reduce(f64::min)
}

/// A value for the results.
pub(crate) fn value(name: &str, symbol: &str, value: f64, unit: &'static str) -> Value {
    Value {
        name: name.to_owned(),
        symbol: symbol.to_owned(),
        value,
        unit,
    }
}

fn measures(site: &Site, input: &Input, columns: &[Column]) -> Vec<Value> {
    let mut out = vec![
        value(
            "depth below the surface",
            "D",
            input.foundation.depth(),
            "m",
        ),
        value("depth counted on", "L", site.depth, "m"),
        value("smallest width", "B", site.width, "m"),
        value(
            "depth counted on over width",
            "L/B",
            site.depth / site.width,
            "",
        ),
        value(
            "longest edge",
            "",
            site.plan[0].max(site.plan[1]).max(input.foundation.depth()),
            "m",
        ),
    ];
    // (Between boreholes each foot has its own: the steepest.)
    let slopes = (columns.iter()).filter_map(|c| Some(c.ground.slope.as_ref()?.value.si()));
    if let Some(a) = slopes.reduce(f64::max) {
        out.push(value("slope of the surface", "", a, "rad"));
    }
    for (what, l) in [
        (
            "level downhill before it falls away",
            &input.ground.level_beside,
        ),
        ("level uphill before it rises", &input.ground.level_uphill),
    ] {
        out.extend((l.as_ref()).map(|l| value(what, "", l.value.si(), "m")));
    }
    if let Some(a) = &input.ground.slope_direction {
        out.push(value(
            "the way it falls to, clockwise from the line ahead",
            "",
            a.value.si(),
            "rad",
        ));
    }
    if input.ground.lies_uneven() {
        out.push(value(
            "how much deeper or higher a layer or the water lies under a foot than given, at the \
             most",
            "",
            column::off_given(columns, input.ground),
            "m",
        ));
    }
    out
}

/// Of loads on feet that do not move (left out with those on giving feet).
pub const ON_FIRM_FEET: &str = "NOT ON THE SAFE SIDE: the loads are those of a structure on feet that \
                            do not move; one foot out of the plane of the others puts more load on \
                            its members and on the other feet, and a structure that leans gets more \
                            from its own weight; safe once the structure is solved on feet that give";

/// Whether the loads are those of a structure solved on feet that give.
fn gives(input: &Input) -> bool {
    (input.loads.cases.iter()).any(|c| c.solve.starts_with(giving::ON_GIVING))
}

/// What a calculation of separate footings holds for: nothing left out of one
/// that is so.
pub const SAME_FOOTINGS: &str =
    "Every foot stands on the same footing: where they differ, calculate each kind";

/// What is not calculated for separate footings.
const FOOTINGS_LEAVE_OUT: [&str; 3] = [
    "NOT ON THE SAFE SIDE: the strength of the pad, the chimney, their reinforcement and the \
     leg's hold in the concrete is not calculated; each can fail before the ground does; safe \
     once they are checked for the forces given",
    ON_FIRM_FEET,
    SAME_FOOTINGS,
];

/// The same of a pole or a block.
const BODY: &str = "NOT ON THE SAFE SIDE: the strength of the pole in the ground, or of the \
                    block's concrete and reinforcement, is not calculated; the largest moment \
                    lies below the surface and is larger than there; safe once the pole or block \
                    is checked for the largest moment given";

fn not_calculated(site: &Site, input: &Input) -> Vec<String> {
    let mut out: Vec<String> = if site.pad() {
        let piles = (!site.piles().is_empty()).then_some(piled::LEAVES_OUT);
        let gives = gives(input);
        (FOOTINGS_LEAVE_OUT.iter().chain(piles.iter().flatten()))
            .filter(|t| !(gives && **t == ON_FIRM_FEET))
            .map(|t| (*t).to_owned())
            .collect()
    } else {
        vec![BODY.to_owned()]
    };
    if !site.embedded && !site.pad() {
        out.push(
            "The settlement of the block with time is not calculated: the springs give the first \
             one only"
                .to_owned(),
        );
    }
    if site.embedded {
        out.push(
            "NOT ON THE SAFE SIDE: what the ground carries under and beside a pole pushed down is \
             not calculated; a heavy pole on soft ground can sink; safe once the push down is \
             held against it"
                .to_owned(),
        );
    }
    let any = |f: fn(&ohl_foundation_model::loads::FootLoad) -> bool| {
        input.loads.cases.iter().any(|c| c.feet.iter().any(f))
    };
    if !site.pad() && any(|f| f.uplift() > 0.0) {
        out.push(
            "NOT ON THE SAFE SIDE: a load case pulls the foundation up; its resistance to being \
             pulled out is not calculated; safe once it is"
                .to_owned(),
        );
    }
    if any(|f| f.moment[2].abs() > 1e-6 * (f.moment[0].hypot(f.moment[1]) + 1.0)) {
        out.push(
            "NOT ON THE SAFE SIDE: a load case twists the foundation about its vertical axis; \
             the ground's resistance to it is not calculated, and it takes a part of what resists \
             the overturning; safe once the twist is held against the friction on the sides"
                .to_owned(),
        );
    }
    if let Some(note) = &site.contact {
        out.push(note.clone());
    }
    if site.embedded {
        out.push(if site.bending_stiffness().is_ok() {
            "The failure methods take the pole as rigid; its bending in the ground is calculated \
             on springs, beside them"
                .to_owned()
        } else {
            "NOT ON THE SAFE SIDE: the bending of the pole in the ground is not calculated, its \
             bending stiffness is not given; it is taken as rigid, and a slender pole shifts and \
             leans more; safe once it is given (page Measures, *Bending stiffness of the pole*: \
             `bending_stiffness`), or the elasticity with the structure"
                .to_owned()
        });
    }
    out
}
