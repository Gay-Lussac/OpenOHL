// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What stands under each foot where the ground is not level: its own column
//! of layers, its own water, and how far the foot stands above its surface.
//!
//! The foundation goes as deep below the surface at every foot. How high the
//! surface lies is not in the ground's file: it meets the height given for
//! the foundation where it comes nearest to its foot, and the others stand
//! higher above theirs, never lower. That is the longer arm for the loads.

use ohl_core::units::{Angle, Length};
use ohl_foundation_model::boreholes::Between;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::origin::Given;
use ohl_foundation_model::piles::PileRow;
use ohl_foundation_model::units::WATER;
use serde::Serialize;

use crate::Input;
use crate::footings::Held;
use crate::pile_axis::Toe;
use crate::site::Site;

/// A foot standing higher than that above its surface is said, m.
const SAID: f64 = 0.05;

/// The ground under one foot.
#[derive(Debug, Clone)]
pub(crate) struct Column {
    pub ground: GroundProfile,
    /// With its water down at the foundation's underside; none: it stands
    /// higher under no foot, or a pole stands in it.
    pub low: Option<GroundProfile>,
    /// How much more the foot stands above its surface than the foundation
    /// gives, m.
    pub higher: f64,
    /// How the foot lies between the boreholes (none: the ground has none).
    pub between: Option<Between>,
    /// Beams tie the footings at one level: where the surface lies lower than
    /// under the highest foot, the footing with its beams is that much less
    /// deep and stands that much more out of the ground (none: as given).
    pub foundation: Option<FoundationType>,
}

/// The ground under one foot, for the results: where the ground is not the
/// same under all.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Under {
    /// The foot's name.
    pub foot: String,
    /// The depth of each layer's underside below the surface there, m: as
    /// that of the layer above where the layer is not there; the last one
    /// none, it goes on.
    pub to: Vec<Option<f64>>,
    /// The water's depth there, m (none: none found, or not known).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub water: Option<f64>,
    /// Between which boreholes it is taken, in words (empty: none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub between: String,
    /// How much more the foot stands above its surface than the foundation
    /// gives, m; where beams tie the footings each is that much less deep.
    pub higher: f64,
}

/// How much more each foot stands above its surface than the one that
/// stands lowest above it, m. Level ground, or its slope or direction not
/// given: 0, every foot stands as given. `feet`: where they are, m.
pub fn stand_higher(ground: &GroundProfile, feet: &[[f64; 3]]) -> Vec<f64> {
    let slopes = match &ground.slope {
        Some(s) => s.value.si() > 0.0,
        None => !ground.boreholes.is_empty(),
    };
    let over: Option<Vec<f64>> = (feet.iter())
        .filter(|_| slopes)
        .map(|[x, y, z]| Some(z - ground.surface_at([*x, *y])?))
        .collect();
    let over = over.unwrap_or_default();
    let least = over.iter().copied().fold(f64::INFINITY, f64::min);
    (0..feet.len())
        .map(|k| over.get(k).map_or(0.0, |v| v - least))
        .collect()
}

/// The same of the feet of `foundation`: none where beams or a slab tie them,
/// all of which stand as given.
pub fn feet_higher(
    foundation: &FoundationType,
    ground: Option<&GroundProfile>,
    feet: &[[f64; 3]],
) -> Vec<f64> {
    let tied = foundation.frame.is_some() || foundation.slab.is_some();
    match ground.filter(|_| !tied) {
        Some(g) => stand_higher(g, feet),
        None => vec![0.0; feet.len()],
    }
}

fn positions(input: &Input) -> Vec<[f64; 3]> {
    input.loads.feet.iter().map(|f| f.position).collect()
}

/// The ground under every foot of `input`.
pub(crate) fn columns(input: &Input) -> Result<Vec<Column>, String> {
    let (f, g) = (input.foundation, input.ground);
    let feet = &input.loads.feet;
    let higher = stand_higher(g, &positions(input));
    let mut out = (feet.iter().zip(higher))
        .map(|(foot, higher)| {
            let at = [foot.position[0], foot.position[1]];
            let less_deep = (f.frame.is_some() && higher > 0.0)
                .then(|| level_frame(f, higher, &foot.id))
                .transpose()?;
            let depth = Length::from_si(less_deep.as_ref().unwrap_or(f).depth());
            let (mut ground, between) = g.under_of(at)?;
            if ground.slope.is_none() {
                ground.slope = between_boreholes(g, at, half(input));
            }
            // A footing or a block weighs less in the water: what presses is
            // calculated with it at its highest and down at the underside.
            let low = (f.embedded.is_none())
                .then(|| ground.water_lowered(depth))
                .flatten();
            Ok(Column {
                ground,
                low,
                higher,
                between,
                foundation: less_deep,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    // (Down under one foot: down under all.)
    if out.iter().any(|c| c.low.is_some()) {
        for c in &mut out {
            c.low.get_or_insert_with(|| c.ground.clone());
        }
    }
    Ok(out)
}

/// `f` under the foot `of`, whose surface lies `lower` m lower than where the
/// frame has the depth given: the frame is level.
fn level_frame(f: &FoundationType, lower: f64, of: &str) -> Result<FoundationType, String> {
    let mut out = f.clone();
    let by = Length::from_si(lower);
    if let Some(p) = &mut out.footing {
        let left = p.depth.si() - lower;
        if left < p.pad_height.si() {
            return Err(format!(
                "foundation {}: its frame is level, and the surface at foot {of} lies {lower:.2} m \
                 lower than at the highest foot: the pad there would stand {:.2} m out of the \
                 ground; set it deeper, or give the slope that is left where the ground is made \
                 level",
                f.id,
                p.pad_height.si() - left
            ));
        }
        p.depth -= by;
        p.above_ground += by;
    }
    if let Some(b) = &mut out.frame {
        b.underside -= by;
    }
    Ok(out)
}

/// The largest `of` over all ways out, each right and ahead: of 16, and
/// between the two beside every one that has more than they. The surface and
/// the layers are flat between the boreholes, so there it has one top. None:
/// one of the 16 has none.
fn most_round(of: impl Fn([f64; 2]) -> Option<f64>) -> Option<f64> {
    const APART: f64 = std::f64::consts::FRAC_PI_8;
    // (The way is found to 0.1 millirad, what is there to 1e-8 of it.)
    const HALVINGS: usize = 20;
    let of = |way: f64| {
        let (right, ahead) = way.sin_cos();
        of([right, ahead])
    };
    let all: Vec<f64> = (0..16)
        .map(|k| of(APART * f64::from(k)))
        .collect::<Option<_>>()?;
    let mut most = all.iter().copied().fold(0.0, f64::max);
    let golden = 0.5 * (5.0_f64.sqrt() - 1.0);
    for (k, own) in (0_u8..).zip(&all) {
        let [before, after] = [15, 1].map(|by| all[(usize::from(k) + by) % 16]);
        if *own <= 0.0 || before > *own || after > *own {
            continue;
        }
        let mid = APART * f64::from(k);
        let (mut a, mut b) = (mid - APART, mid + APART);
        let (mut c, mut d) = (b - golden * (b - a), a + golden * (b - a));
        let (mut at_c, mut at_d) = (of(c)?, of(d)?);
        for _ in 0..HALVINGS {
            most = most.max(at_c).max(at_d);
            if at_c >= at_d {
                (b, d, at_d) = (d, c, at_c);
                c = b - golden * (b - a);
                at_c = of(c)?;
            } else {
                (a, c, at_c) = (c, d, at_d);
                d = a + golden * (b - a);
                at_d = of(d)?;
            }
        }
    }
    Some(most)
}

/// How steep the surface straight between the boreholes is at a foot, the
/// steepest way out to the foundation's edge (at least 1 m) and as far back;
/// none: there are none, or their heights are not given.
fn between_boreholes(g: &GroundProfile, at: [f64; 2], half: f64) -> Option<Given<Angle>> {
    if g.boreholes.is_empty() {
        return None;
    }
    let far = half.max(1.0);
    let there = g.surface_at(at)?;
    let steepest = most_round(|[right, ahead]| {
        let up = g.surface_at([at[0] + far * right, at[1] + far * ahead])? - there;
        Some(up.abs() / far)
    })?;
    // (What is left of adding heights in the hundreds of metres.)
    let steepest = if steepest < 1e-9 { 0.0 } else { steepest };
    Some(Given::plain(Angle::from_si(steepest.atan())))
}

/// `columns` for the results; empty: the ground is the same under every
/// foot, and all stand as high above it as given.
pub(crate) fn said(columns: &[Column], input: &Input) -> Vec<Under> {
    if !input.ground.lies_uneven() && columns.iter().all(|c| c.higher < SAID) {
        return Vec::new();
    }
    (columns.iter().zip(&input.loads.feet))
        .map(|(c, foot)| Under {
            foot: foot.id.clone(),
            to: (c.ground.layers.iter())
                .map(|l| l.to.map(Length::si))
                .collect(),
            water: (c.ground.water.as_ref()).and_then(|w| w.depth.as_ref().map(|d| d.value.si())),
            higher: c.higher,
            between: (c.between.as_ref())
                .map(|b| input.ground.between_words(b))
                .unwrap_or_default(),
        })
        .collect()
}

/// What is said of ground that is not the same everywhere.
pub(crate) fn notes(columns: &[Column], sites: &[Site], input: &Input) -> Vec<String> {
    let mut out = Vec::new();
    let toes = toes(sites, input);
    let most = columns.iter().map(|c| c.higher).fold(0.0, f64::max);
    let framed = input.foundation.frame.is_some();
    if most >= SAID && framed {
        out.push(format!(
            "the surface slopes under the feet, and the frame is level: where the surface is \
             highest it has the depth given, and at the other feet the footings and the beams lie \
             up to {most:.2} m less deep and stand as much more out of the ground (safe side); \
             where the ground is made level, give the slope that is left"
        ));
    } else if most >= SAID {
        out.push(format!(
            "the surface slopes under the feet: the foundation goes as deep below it at each, and \
             a foot stands up to {most:.2} m more above it than given (the longer arm, safe \
             side); where legs or the ground are made to fit, give the slope that is left"
        ));
    }
    let falls = (input.ground.slope.as_ref()).is_some_and(|s| s.value.si() > 0.0);
    if framed && falls && input.ground.slope_direction.is_none() {
        out.push(
            "NOT ON THE SAFE SIDE: the way the surface falls to is not given (page Ground layers, \
             *It falls towards*: `slope_direction`), and every footing of the frame is taken as \
             deep as given; those downhill lie less deep and hold less; safe once it is given, or \
             with the depth of the lowest"
                .into(),
        );
    }
    if input.ground.lies_uneven() {
        let across = across(input);
        out.push(format!(
            "each foot has the layers and the water straight below its middle; at the \
             foundation's edge a layer or the water lies up to {across:.2} m higher or lower. NOT \
             ON THE SAFE SIDE where that brings weaker ground nearer; safe with that much added \
             to the undersides of the weaker layers{}",
            match toes.is_empty() {
                true => "",
                false => " (of its piles the bond is calculated along their own axis)",
            }
        ));
    }
    if framed {
        out.extend(water_by_foot(sites));
    }
    out.extend(water_tilts(sites, input));
    out.extend(of_boreholes(columns, input));
    // (Farther out than their feet, of which that is said.)
    let feet = columns
        .iter()
        .map(|c| c.between.as_ref().map_or(0.0, |b| b.beside));
    let feet: Vec<f64> = feet.collect();
    let out_there = toes.iter().filter(|(k, t)| t.beside > feet[*k] + SAID);
    let beside = out_there.map(|(_, t)| t.beside).fold(0.0, f64::max);
    if beside > 0.0 {
        out.push(format!(
            "NOT ON THE SAFE SIDE: piles end up to {beside:.1} m beside the boreholes; the ground \
             of the nearest place between them is carried on level, and it can be weaker there; \
             safe with boreholes all round the toes"
        ));
    }
    out.extend(looked_at(columns, &toes, input));
    out
}

/// Said of footings that beams tie where the water does not stand as high over
/// the underside of each: the frame has it high under all or down under all.
fn water_by_foot(sites: &[Site]) -> Option<String> {
    let over = |s: &Site| {
        let depth = s.top + s.depth;
        s.water.map_or(0.0, |w| (depth - w).max(0.0))
    };
    let least = sites.iter().map(over).fold(f64::INFINITY, f64::min);
    let most = sites.iter().map(over).fold(0.0, f64::max);
    if most - least < SAID {
        return None;
    }
    let weighs = |s: &Site| Some(Held::of(s).ok()?.weight());
    let off = (sites.iter())
        .filter_map(|s| Some(weighs(s.low.as_deref()?)? - weighs(s)?))
        .fold(0.0, f64::max);
    Some(format!(
        "NOT ON THE SAFE SIDE: over the underside of one footing of the frame the water stands up \
         to {:.2} m higher than over another's, and the frame is calculated with it at its highest \
         under all four or down at the underside under all four. High under some of them only is \
         left out: it takes up to {:.0} kN off one footing and not off the next, which bends and \
         twists the beams more and presses more on the ground; safe once it is calculated too, \
         with a borehole at each foot, the water in some and none in the others (page Ground \
         layers, *No water down to*: `no_water_to`), each way round. \"The feet give\" does not \
         do that",
        most - least,
        off / 1e3
    ))
}

/// Said where the water is not level under a foundation that it lifts: more
/// under one edge than under the other.
fn water_tilts(sites: &[Site], input: &Input) -> Option<String> {
    let (mut higher, mut moment) = (0.0_f64, 0.0_f64);
    for (site, foot) in sites.iter().zip(&input.loads.feet) {
        // (A pole's weight in the water is not counted.)
        if site.water.is_none() || input.foundation.embedded.is_some() {
            continue;
        }
        let deep = site.top + site.depth;
        let level = |right: f64, ahead: f64| {
            let at = [foot.position[0] + right, foot.position[1] + ahead];
            let water = input.ground.under(at).ok()?.water_taken(deep).depth?;
            Some(input.ground.surface_at(at)? - water)
        };
        let [b, l] = site.plan;
        let ends = [
            (level(b / 2.0, 0.0), level(-b / 2.0, 0.0)),
            (level(0.0, l / 2.0), level(0.0, -l / 2.0)),
        ];
        // (Not known which way it falls: that is said of the ground.)
        let [across, along] =
            ends.map(|(one, other)| one.zip(other).map_or(0.0, |(one, other)| one - other));
        higher = higher.max(0.5 * (across.abs() + along.abs()));
        // (A plane pressure p over b × l, at the edges ± p: p·b²·l/6.)
        let of = |rise: f64, b: f64, l: f64| WATER.si() * 0.5 * rise * b * b * l / 6.0;
        moment = moment.max(of(across, b, l).hypot(of(along, l, b)));
    }
    (higher >= SAID).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: the water does not stand level under the foundation, at a corner \
             up to {higher:.2} m higher than in the middle, and lifts it more there; it is taken \
             level, as in the middle. Left out is a moment of up to {:.1} kN\u{b7}m on the \
             underside; safe with that moment added to the loads, the way that is worse",
            moment / 1e3
        )
    })
}

/// How deep `ground` was looked at, m: down to the end of the boreholes round
/// the place, or to the last underside typed. (A last layer without one ends
/// nowhere in words of the file: known is what lies over it.)
pub(crate) fn looked_to(ground: &GroundProfile, between: Option<&Between>) -> f64 {
    let typed = || ground.layers.iter().rev().find_map(|l| l.to);
    between.map_or_else(|| typed().map_or(0.0, Length::si), |b| b.looked_to)
}

/// Where the piles of all feet end; `sites`: the feet, each with the way its
/// piles are mirrored.
fn toes(sites: &[Site], input: &Input) -> Vec<(usize, Toe)> {
    (sites.iter().zip(&input.loads.feet).enumerate())
        .flat_map(|(k, (site, foot))| {
            let round = site.all_round(input.ground, foot.position);
            let toe = move |row: &PileRow, at: &[Length; 2]| {
                let toe = round.toe(row, site.mirrored(at.map(Length::si)), site.axis(row))?;
                Some((k, toe))
            };
            (site.piles().iter())
                .flat_map(move |row| row.at.iter().filter_map(move |at| toe(row, at)))
        })
        .collect()
}

/// Said where nobody looked at the ground as deep as it counts: the lowest
/// layer goes on in the calculation, whatever lies there. It counts down to the
/// foundation's depth and once its width, and to the toes of its piles.
fn looked_at(columns: &[Column], toes: &[(usize, Toe)], input: &Input) -> Option<String> {
    let below = input.foundation.depth() + 2.0 * half(input);
    let under = (columns.iter()).map(|c| {
        let to = looked_to(&c.ground, c.between.as_ref());
        (to, below, ", its depth and once its width")
    });
    let ends = toes.iter();
    let ends = ends.map(|(_, t)| (t.looked_to, t.depth, ", where a pile ends"));
    // (Where the most is missing.)
    let (to, counts, by) =
        (under.chain(ends)).max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))?;
    if counts - to < 1e-6 {
        return None;
    }
    let (ground, last) = (input.ground, input.ground.layers.last()?);
    let foundation = format!("the foundation counts on it down to {counts:.1} m{by}");
    let (how, safe) = if !ground.boreholes.is_empty() {
        (
            format!("a borehole ends {to:.1} m deep, and {foundation}; its lowest layer is"),
            "boreholes that deep",
        )
    } else if last.to.is_some() {
        (
            format!("the ground is given down to {to:.1} m, and {foundation}; its lowest layer is"),
            "the ground looked at that deep",
        )
    } else {
        (
            format!(
                "how deep the ground was looked at is not given, and {foundation}; its lowest \
                 layer ({}), from {to:.1} m on, is",
                last.name
            ),
            "the depth it was looked at given for that layer (page Ground layers, *Down to*: \
             `to`), as deep as that or deeper",
        )
    };
    Some(format!(
        "NOT ON THE SAFE SIDE: {how} taken to go on, and a weaker one can lie below; safe with {safe}"
    ))
}

/// What is said of ground taken from boreholes.
fn of_boreholes(columns: &[Column], input: &Input) -> Vec<String> {
    let all: Vec<(&str, &Between)> = (columns.iter().zip(&input.loads.feet))
        .filter_map(|(c, f)| Some((f.id.as_str(), c.between.as_ref()?)))
        .collect();
    let mut out = Vec::new();
    if all.is_empty() {
        return out;
    }
    let feet = |that: &dyn Fn(&Between) -> bool| -> String {
        let names: Vec<&str> = all.iter().filter(|(_, b)| that(b)).map(|a| a.0).collect();
        names.join(", ")
    };
    out.push(
        "the undersides of the layers and the water are taken straight between the boreholes; \
         where a layer ends between two of them is assumed"
            .to_owned(),
    );
    let beside = all.iter().map(|(_, b)| b.beside).fold(0.0, f64::max);
    if beside > 0.0 {
        out.push(format!(
            "NOT ON THE SAFE SIDE: feet {} do not lie between the boreholes, up to {beside:.1} m \
             beside them; the ground of the nearest place between them is carried on level, and it \
             can be weaker or wetter there; safe with a borehole at the foot, or with boreholes \
             all round",
            feet(&|b| b.beside > 0.0)
        ));
    }
    let off = all.iter().map(|(_, b)| b.above.abs()).fold(0.0, f64::max);
    if off >= SAID {
        out.push(format!(
            "the surface lies up to {off:.2} m off the one straight between the boreholes: the \
             layers are taken along with it and at their heights, the weaker one at every depth"
        ));
    }
    let mut taken: Vec<&str> = Vec::new();
    for t in all.iter().flat_map(|(_, b)| &b.taken) {
        if !taken.contains(&t.as_str()) {
            taken.push(t);
        }
    }
    out.extend(taken.iter().map(|t| {
        let of = feet(&|b| b.taken.iter().any(|b| b == t));
        format!("feet {of}: {t} (safe side)")
    }));
    out
}

/// How much deeper or higher a layer or the water lies under a foot than the
/// file gives it, at the most, m.
pub(crate) fn off_given(columns: &[Column], given: &GroundProfile) -> f64 {
    // (Boreholes: than in the structure's middle.)
    let middle = given.under([0.0; 2]).ok();
    let given = depths(
        middle
            .as_ref()
            .filter(|_| !given.boreholes.is_empty())
            .unwrap_or(given),
    );
    (columns.iter())
        .flat_map(|c| depths(&c.ground).into_iter().zip(&given))
        .filter_map(|(a, b)| Some((a? - (*b)?).abs()))
        .fold(0.0, f64::max)
}

/// The depth of the water and of every underside, m.
fn depths(g: &GroundProfile) -> Vec<Option<f64>> {
    let water = g.water.as_ref().and_then(|w| w.depth.as_ref());
    ([water.map(|d| d.value.si())].into_iter())
        .chain(g.layers.iter().map(|l| l.to.map(Length::si)))
        .collect()
}

/// Half the longer side of what stands in the ground, m.
fn half(input: &Input) -> f64 {
    let plan = |f: &ohl_foundation_model::foundation::Footing| f.length.si().max(f.width.si());
    0.5 * (input.foundation.footing.as_ref().map(plan))
        .or(input.foundation.block.as_ref().map(|b| {
            [b.length, b.width, b.diameter]
                .into_iter()
                .flatten()
                .map(Length::si)
                .fold(0.0, f64::max)
        }))
        .or(input
            .foundation
            .embedded
            .as_ref()
            .map(|e| (e.hole_diameter.or(e.diameter)).map_or(0.0, Length::si)))
        .unwrap_or(0.0)
}

/// How much higher or lower a layer or the water can lie at the
/// foundation's edge than below its middle, against the surface, m.
fn across(input: &Input) -> f64 {
    let g = input.ground;
    let half = half(input);
    if !g.boreholes.is_empty() {
        return round_about(input, half);
    }
    let falls = |slope: Option<f64>, way: Option<f64>| {
        let (right, ahead) = way.unwrap_or(0.0).sin_cos();
        let steep = slope.unwrap_or(0.0).tan();
        [steep * right, steep * ahead]
    };
    let si = |v: &Option<ohl_foundation_model::origin::Given<ohl_core::units::Angle>>| {
        v.as_ref().map(|v| v.value.si())
    };
    let surface = falls(si(&g.slope), si(&g.slope_direction));
    let water = g.water.iter().map(|w| (&w.slope, &w.slope_direction));
    (g.layers.iter().map(|l| (&l.slope, &l.slope_direction)))
        .chain(water)
        .filter(|(slope, _)| slope.is_some())
        .map(|(slope, way)| {
            let own = falls(si(slope), si(way));
            half * (own[0] - surface[0]).hypot(own[1] - surface[1])
        })
        .fold(0.0, f64::max)
}

/// The same between boreholes: looked at round every foot.
fn round_about(input: &Input, half: f64) -> f64 {
    let depths = |at: [f64; 2]| Some(depths(&input.ground.under(at).ok()?));
    let mut most = 0.0_f64;
    for foot in &input.loads.feet {
        let [x, y, _] = foot.position;
        let Some(middle) = depths([x, y]) else {
            continue;
        };
        let round = most_round(|[right, ahead]| {
            let edge = depths([x + half * right, y + half * ahead]).unwrap_or_default();
            let apart = (middle.iter().zip(&edge)).filter_map(|(a, b)| Some((*a)? - (*b)?));
            Some(apart.fold(0.0, |m, d| m.max(d.abs())))
        });
        most = most.max(round.unwrap_or(0.0));
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Boreholes round a foot on a surface that falls by `slope` towards
    /// `way`, rad, as the surface over it at each: `more` on top at the first.
    fn drilled(slope: f64, way: f64, more: f64) -> GroundProfile {
        let (right, ahead) = way.sin_cos();
        let mut text = String::from(
            "id = \"G\"\norigin = \"test\"\n[[layer]]\nname = \"Sand\"\nweight = \"19 kN/m3\"\n\
             friction_angle = \"30 deg\"\n",
        );
        let holes = [[-20.0, -20.0], [21.0, -19.0], [18.0, 22.0], [-19.0, 20.0]];
        for (k, [x, y]) in holes.into_iter().enumerate() {
            let high =
                500.0 - slope.tan() * (x * right + y * ahead) + if k == 0 { more } else { 0.0 };
            text += &format!(
                "[[borehole]]\nname = \"B{k}\"\nat = [{x:?}, {y:?}]\nsurface = \"{high} m\"\n\
                 no_water_to = \"9 m\"\nlayer = [{{ name = \"Sand\", to = \"9 m\" }}]\n"
            );
        }
        GroundProfile::parse(&text).unwrap()
    }

    /// A slope between boreholes is found whatever way it falls to: of 16 ways
    /// alone it was up to 1.9 % too flat (cos 11.25°).
    #[test]
    fn the_surface_between_boreholes_is_as_steep_as_it_falls_any_way() {
        let slope = 12f64.to_radians();
        for way in 0..360 {
            let g = drilled(slope, f64::from(way).to_radians(), 0.0);
            let found = between_boreholes(&g, [1.0, 0.5], 1.2).unwrap().value.si();
            assert!(
                (found.tan() / slope.tan() - 1.0).abs() < 1e-6,
                "falls to {way}°: {}°",
                found.to_degrees()
            );
        }
    }

    /// Where the surface has an edge under the foot, no way out of 3600 is
    /// steeper.
    #[test]
    fn no_way_out_over_an_edge_is_steeper() {
        for way in (0..360).step_by(15) {
            let g = drilled(0.1, f64::from(way).to_radians(), 6.0);
            let (at, far) = ([-0.5, 0.3], 1.5);
            let found = between_boreholes(&g, at, far).unwrap().value.si().tan();
            let there = g.surface_at(at).unwrap();
            let steepest = (0..3600)
                .map(|k| {
                    let (right, ahead) = (0.1 * f64::from(k)).to_radians().sin_cos();
                    let up = g.surface_at([at[0] + far * right, at[1] + far * ahead]);
                    (up.unwrap() - there).abs() / far
                })
                .fold(0.0, f64::max);
            assert!(
                found > steepest * (1.0 - 1e-9) && found < steepest * 1.0001,
                "{way}°: {found} {steepest}"
            );
        }
    }
}
