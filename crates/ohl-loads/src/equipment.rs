// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the equipment fixed to a structure (`[[equipment]]`,
//! [`ohl_structures::Equipment`]) puts on it in a load case (2026-12-27,
//! built, in active development, not approved yet; theory: Structure wind,
//! *Equipment on the structure*): its weight, and the case's wind, ice and
//! snow on it, at its middle.
//!
//! One place for both applications and every calculation: the member check and
//! the pole check of a line and of OHL-Structure, the structure's own
//! deflection at calculation levels 3 and 4, the list of structure loads, the
//! exports.
//!
//! What a piece puts on a structure can also **relieve** it (its weight
//! against an uplift, a platform opposite the wires), and equipment is taken
//! off, or not there yet. So a check is made with it and without it, and the
//! larger usage counts: a lattice twice (`larger`); a pole, whose check
//! takes no time, in every combination of its weight, its ice and snow, and
//! the wind on it from either side ([`ways`]).

use ohl_core::units::STANDARD_GRAVITY;
use ohl_structures::equipment::MEAN_REACHED;
use ohl_structures::{Equipment, StructureType};
use ohl_structures_fe::check::usage_order;
use ohl_structures_fe::model::NodalLoad;
use ohl_structures_fe::{Model, PoleLoad};
use ohl_weather::WeatherCase;

use crate::LoadCase;
use crate::capacity::Check;
use crate::pole::{CaseCheck, Checked, PoleCase, ShaftIce};

/// Without the equipment, in words.
pub const WITHOUT: &str = "without its equipment";
/// Without its weight.
pub const NO_WEIGHT: &str = "without the weight of its equipment";
/// Without the ice and snow on it.
pub const NO_ICE: &str = "without the ice and snow on its equipment";
/// With the wind on it from the other side.
pub const OTHER_SIDE: &str = "with the wind on its equipment from the other side";

/// What a load case puts on the equipment of a structure.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnEquipment {
    /// The factor on its weight: the one on the structure's own.
    pub weight: f64,
    /// The factored wind pressure along where it blows, Pa (structure axes
    /// x, y), without a shape: the drag factor is the piece's.
    pub wind: [f64; 2],
    /// The ice layers, each with the factor on its weight.
    pub ice: Vec<(ShaftIce, f64)>,
    /// The factored snow load on its plan, Pa.
    pub snow: f64,
    /// The case gives its wind by height: `wind` is the largest of it.
    pub by_height: bool,
}

impl OnEquipment {
    /// Its weight alone, times `factor`.
    pub fn weight_alone(factor: f64) -> Self {
        Self {
            weight: factor,
            ..Self::default()
        }
    }

    /// The same without its weight.
    #[must_use]
    pub fn without_weight(self) -> Self {
        Self {
            weight: 0.0,
            ..self
        }
    }

    /// What `case` with the weather `weather` puts on the equipment of a
    /// structure placed as `placed`: the wind, ice and snow the case has for
    /// the structure's own body, with its factors (`factored`) or without;
    /// with what the case says of them (an ice without a density, a snow not
    /// known). A wind relative to the line: `case` in the structure's axes
    /// ([`LoadCase::in_structure_axes`]).
    pub(crate) fn of(
        case: &LoadCase,
        weather: Option<&WeatherCase>,
        placed: Option<&ohl_line::Structure>,
        factored: bool,
    ) -> (Self, Vec<String>) {
        let vertical = if factored { case.vertical } else { 1.0 };
        let mut out = Self::weight_alone(vertical);
        let mut said = Vec::new();
        let Some(w) = weather else {
            return (out, said);
        };
        let body = case.structure_wind_at(w, placed);
        let q = if factored {
            body.factored()
        } else {
            body.pressure
        };
        out.wind = body.towards_xy().map(|t| t * q);
        if case.ices_or_snows(w) {
            match case.structure_ice_at(w, placed) {
                Ok(ice) => out.ice.extend(ice.map(|i| (ShaftIce::Layer(i), vertical))),
                Err(e) => said.push(format!(
                    "NOT ON THE SAFE SIDE: no ice on its equipment, so it can carry more than \
                     computed: {e}"
                )),
            }
            match case.structure_snow_at(placed) {
                Ok(snow) => out.snow = snow.map_or(0.0, |s| s.load() * vertical),
                Err(e) => said.push(e),
            }
            said.extend(case.structure_snow_not_given(placed));
            said.extend(case.structure_snow_beyond(placed));
        }
        (out, said)
    }
}

/// What a case puts on one piece, N, factored.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OnPiece {
    /// Its weight, down.
    pub weight: f64,
    /// The ice on it, down.
    pub ice: f64,
    /// The snow on it, down.
    pub snow: f64,
    /// The wind on it (structure axes x, y).
    pub wind: [f64; 2],
}

impl OnPiece {
    /// Its loads together, structure axes (z up).
    pub fn force(&self) -> [f64; 3] {
        let [x, y] = self.wind;
        [x, y, -(self.weight + self.ice + self.snow)]
    }

    /// What `on` puts on `e`; a value `e` does not give is left out
    /// ([`lacking`] says it).
    pub fn of(e: &Equipment, on: &OnEquipment) -> Self {
        let iced = Iced::of(e, &on.ice);
        let areas = e.drag_areas().map(|a| a.unwrap_or(0.0));
        Self {
            weight: e.weight.map_or(0.0, |w| w.si() * on.weight),
            ice: iced.weight,
            snow: e.plan().map_or(0.0, |a| a * on.snow),
            wind: wind_on(
                on.wind,
                [0, 1].map(|k| areas[k] * iced.wider[k] * e.height_factor.unwrap_or(1.0)),
            ),
        }
    }
}

/// The ice on a piece.
struct Iced {
    /// Its weight, factored, N.
    weight: f64,
    /// How many times its area it makes for a wind across and along the line.
    wider: [f64; 2],
    /// Some of it is left out: the piece does not say what it settles on.
    left_out: bool,
}

impl Iced {
    /// - An open frame (`length` and `outline`): on its bars as on a member,
    ///   ρ·g·(P·t + π·t²) per metre, a bar's width a quarter of its outline
    ///   (a square's or an angle's; a tube is wider, so its wind grows less).
    /// - Else a closed box (`size`): the layer all round it, its edges and
    ///   corners rounded, V = S·t + π·(a + b + c)·t² + 4/3·π·t³; each side
    ///   2·t longer for the wind. An ice given as a load per metre of member
    ///   has no thickness to put on it.
    fn of(e: &Equipment, ice: &[(ShaftIce, f64)]) -> Self {
        let widening: f64 = ice.iter().map(|(i, _)| i.widening()).sum();
        let mut out = Self {
            weight: 0.0,
            wider: [1.0; 2],
            left_out: false,
        };
        if let (Some(length), Some(outline)) = (e.length, e.outline) {
            let p = outline.si();
            out.weight = (ice.iter())
                .map(|(i, factor)| i.weight_per_metre(p) * length.si() * factor)
                .sum();
            out.wider = [1.0 + widening / (p / 4.0); 2];
        } else if let Some([a, b, c]) = e.box_size() {
            for (i, factor) in ice {
                match i {
                    ShaftIce::Layer(i) => {
                        let (t, pi) = (i.thickness, std::f64::consts::PI);
                        let volume = 2.0 * (a * b + b * c + c * a) * t
                            + pi * (a + b + c) * t * t
                            + 4.0 / 3.0 * pi * t.powi(3);
                        out.weight += i.density * STANDARD_GRAVITY * volume * factor;
                    }
                    ShaftIce::PerMetre(_) => out.left_out = true,
                }
            }
            let side = |s: f64| (s + widening) * (c + widening) / (s * c);
            out.wider = [side(b), side(a)];
        } else {
            out.left_out = !ice.is_empty();
        }
        out
    }
}

/// The wind on a piece, N: `wind` its pressure along where it blows, `areas`
/// drag factor × area across and along the line. At an angle each direction
/// takes the larger of its own area and the area the whole piece shows, that
/// of a box: the sum of both by the angle (on the safe side).
fn wind_on(wind: [f64; 2], areas: [f64; 2]) -> [f64; 2] {
    let p = wind[0].hypot(wind[1]);
    if p == 0.0 {
        return [0.0; 2];
    }
    let shown = (areas[0] * wind[0].abs() + areas[1] * wind[1].abs()) / p;
    [wind[0] * areas[0].max(shown), wind[1] * areas[1].max(shown)]
}

/// What `on` puts on the equipment of `t`, at the joints of `model`: each
/// piece at its joint, with the moment of its lever where its middle is not
/// in it. What cannot be put there is said in `notes`: a piece without a
/// joint of the model, a lever at a joint that takes no moment.
pub fn on_joints(
    t: &StructureType,
    model: &Model,
    on: &OnEquipment,
    notes: &mut Vec<String>,
) -> Vec<NodalLoad> {
    let mut out = Vec::new();
    for (k, e) in t.equipment.iter().enumerate() {
        let force = OnPiece::of(e, on).force();
        if force == [0.0; 3] {
            continue;
        }
        let joint = e.joint.as_deref().unwrap_or_default();
        if joint.is_empty() && t.pole.is_some() {
            continue; // On the pole beside the members ([`on_pole`]).
        }
        let Some(node) = model.nodes.iter().position(|n| n.id == joint) else {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: equipment {}: {}, so its loads are left out and the \
                 members can carry more than computed; give it a joint ({WHERE})",
                e.name(k),
                if joint.is_empty() {
                    "it has no joint".to_owned()
                } else {
                    format!("no joint {joint} in the model")
                }
            ));
            continue;
        };
        // From the joint as the type has it: on an extension both rise.
        let from = t.joint_place(joint).unwrap_or(model.nodes[node].point);
        let r = (e.at).map_or([0.0; 3], |at| [0, 1, 2].map(|i| at[i].si() - from[i]));
        let mut moment = [
            r[1] * force[2] - r[2] * force[1],
            r[2] * force[0] - r[0] * force[2],
            r[0] * force[1] - r[1] * force[0],
        ];
        let size = moment.iter().map(|m| m * m).sum::<f64>().sqrt();
        if size > 1e-9 && !model.frame_at(node) {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: equipment {}: the moment of its lever to joint {joint} \
                 ({:.2} kN m) left out: only bars (trusses, tension-only members) meet there, \
                 and they take no moment, so the members there can carry more than computed; \
                 give it as two or more pieces on the joints that hold it, or make a member \
                 there a frame",
                e.name(k),
                size / 1e3
            ));
            moment = [0.0; 3];
        }
        out.push(NodalLoad {
            node,
            force,
            moment,
        });
    }
    out
}

/// Where the values are given, for the messages.
const WHERE: &str = "Loads, Equipment, in OHL-Structure ([[equipment]])";

/// How much an extension of `t` called `name` (none: none) raises it, m.
pub fn raised(t: &StructureType, name: Option<&str>) -> f64 {
    (name.and_then(|n| t.extension(n))).map_or(0.0, |e| e.dz.si())
}

/// Said of the pieces so high on `t`, on an extension of `dz` m, that the
/// case's one pressure can be too low for them (2026-12-27).
fn one_pressure(t: &StructureType, on: &OnEquipment, dz: f64) -> Option<String> {
    if on.wind == [0.0; 2] || on.by_height {
        return None;
    }
    let high: Vec<String> = (t.equipment.iter().enumerate())
        .filter_map(|(k, e)| {
            let at = t.too_high_for_a_mean(e, dz)?;
            Some(match at.piece {
                Some(z) => format!("{} ({z:.1} m up)", e.name(k)),
                None => format!("{} (its height not known)", e.name(k)),
            })
        })
        .collect();
    let height = t.height_above_feet() + dz;
    (!high.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: equipment: the wind on {} is the case's one pressure for every \
             height; the wind grows with the height, and higher than {:.1} m (37 % of the \
             structure's {height:.1} m) a mean pressure is below the one there, so the structure \
             can carry more than computed; give the height factor, the pressure at its height \
             over the case's (1 where the case's already holds there; {WHERE})",
            high.join(", "),
            MEAN_REACHED * height,
        )
    })
}

/// What the pieces of `t`, on an extension of `dz` m, lack for the loads of
/// `on`, each NOT ON THE SAFE SIDE with why and what makes it safe.
pub fn lacking(t: &StructureType, on: &OnEquipment, dz: f64) -> Vec<String> {
    let mut out = Vec::new();
    let mut lacks = |what: &str, why: &str, not: &dyn Fn(&Equipment) -> bool| {
        let names: Vec<String> = (t.equipment.iter().enumerate())
            .filter(|(_, e)| not(e))
            .map(|(k, e)| e.name(k))
            .collect();
        if !names.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: equipment: {what} of {} not given: {why}, so the structure \
                 can carry more than computed; give it ({WHERE})",
                names.join(", ")
            ));
        }
    };
    if on.weight != 0.0 {
        lacks("the weight", "it is left out", &|e| e.weight.is_none());
    }
    for (k, side) in ["across", "along"].into_iter().enumerate() {
        if on.wind[k] != 0.0 {
            lacks(
                &format!("the wind area {side} the line (or a box and a drag factor)"),
                "the wind on it is left out",
                &|e| e.drag_areas()[k].is_none(),
            );
        }
    }
    if !on.ice.is_empty() {
        lacks(
            "what the ice settles on (a box, or a frame's length and outline; for an ice given \
             per metre of member the length and outline)",
            "the ice on it is left out, its weight and the wind on it",
            &|e| Iced::of(e, &on.ice).left_out,
        );
    }
    if on.snow > 0.0 {
        lacks(
            "the area seen from above (or a box)",
            "the snow on it is left out",
            &|e| e.plan().is_none(),
        );
    }
    out.extend(one_pressure(t, on, dz));
    out
}

/// The loads of `on` on each piece of `t`, in words: "S1 weight 1.50 kN, wind
/// 0.40 kN; …".
pub fn words(t: &StructureType, on: &OnEquipment) -> String {
    let kn = |f: f64| format!("{:.2} kN", f / 1e3);
    let one = |(k, e): (usize, &Equipment)| {
        let p = OnPiece::of(e, on);
        let wind = p.wind[0].hypot(p.wind[1]);
        let mut out = format!("{} weight {}", e.name(k), kn(p.weight));
        for (what, f) in [("wind", wind), ("ice", p.ice), ("snow", p.snow)] {
            if f > 0.0 {
                out.push_str(&format!(", {what} {}", kn(f)));
            }
        }
        out
    };
    let pieces: Vec<String> = t.equipment.iter().enumerate().map(one).collect();
    pieces.join("; ")
}

/// What is said of the equipment of `t`, on an extension of `dz` m, on its
/// members in a case: what is
/// left out ([`lacking`]), then what is taken.
pub fn said_on_members(t: &StructureType, on: &OnEquipment, dz: f64) -> Vec<String> {
    let mut out = lacking(t, on, dz);
    out.push(format!(
        "equipment on its joints, factored: {}; each case solved with it and without it, the \
         larger usage counts",
        words(t, on)
    ));
    if on.weight > 1.0 && t.equipment.iter().any(|e| e.weight.is_some()) {
        out.push(format!(
            "equipment: its weight times {} also where it relieves a member, as the structure's \
             own: a case with the lowest factor on the weight is needed too",
            on.weight
        ));
    }
    out
}

/// The larger of the member check with the equipment (`with`) and without it;
/// equal: with it. True: the one without it is taken.
pub(crate) fn larger(with: Option<Check>, without: Option<Check>) -> (Option<Check>, bool) {
    match (with, without) {
        (Some(a), Some(b)) if usage_order(b.usage, a.usage).is_gt() => {
            let governs = format!("{} ({WITHOUT})", b.governs);
            (Some(Check { governs, ..b }), true)
        }
        (with, without) => (with.or(without), false),
    }
}

/// The member check of the structure type of `text`, or its pole check where
/// it has a pole, in `case` under the factored loads `at` (point, force
/// across, along and down) alone, as a line's check runs it with its
/// equipment; not checked: why.
pub fn check_alone(
    text: &str,
    at: &[(String, [f64; 3])],
    case: &LoadCase,
    weather: Option<&WeatherCase>,
) -> Result<Check, String> {
    use ohl_structures::LibraryItem;
    let path = std::path::Path::new("structure.ohls");
    let t = &StructureType::parse(path, text).map_err(|e| e.to_string())?;
    let mut types = ohl_structures::StructureLibrary::default();
    types.insert(path, t.clone()).map_err(|e| e.to_string())?;
    let analyses = crate::analysis::Analyses::of_text(&types, &Default::default(), text);
    let loads: Vec<_> = (at.iter())
        .map(|(point, force)| (point.clone(), *force, [0.0; 3]))
        .collect();
    let mut notes = Vec::new();
    let check = if t.pole.is_some() {
        analyses.pole(t, None, &loads, case, weather, &mut notes)
    } else {
        analyses.fe(t, None, &loads, case, weather, &mut notes)
    };
    check.ok_or_else(|| format!("not checked: {}", notes.join("; ")))
}

/// The place of `e` above the feet of `t`, m.
fn above_the_feet(t: &StructureType, e: &Equipment) -> Option<[f64; 3]> {
    let [x, y, z] = t.equipment_place(e)?;
    Some([x, y, z - t.foot_level()])
}

/// The heights of the equipment of `t` above its feet, m.
pub(crate) fn heights(t: &StructureType) -> impl Iterator<Item = f64> {
    (t.equipment.iter()).filter_map(|e| Some(above_the_feet(t, e)?[2]))
}

/// What `on` puts on a pole of type `t`, each piece at its middle.
pub fn on_pole(t: &StructureType, on: &OnEquipment) -> Vec<PoleLoad> {
    (t.equipment.iter())
        .filter_map(|e| {
            let force = OnPiece::of(e, on).force();
            (force != [0.0; 3]).then_some(())?;
            Some(PoleLoad {
                point: above_the_feet(t, e)?,
                force,
                moment: [0.0; 3],
            })
        })
        .collect()
}

/// One way the equipment's loads can act on a pole beside the others of a
/// case.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    /// Which, in words, joined by ", "; empty: all of them as the case has
    /// them.
    pub words: String,
    /// The case with them.
    pub case: PoleCase,
}

/// The ways the equipment of `t` can act on the pole of `case`, the first
/// with all of its loads as `on` has them; without equipment `case` alone.
///
/// The bending of a shaft is the size of a sum in which the equipment's
/// weight, the ice and snow on it and the wind on it are a term each: the
/// weight and the ice between nothing and the whole, the wind from one side
/// to the other, nothing asks more than one of these ends (first order), and
/// the usage is never below that of the pole without its equipment.
pub fn ways(case: &PoleCase, t: &StructureType, on: &OnEquipment) -> Vec<Way> {
    let acting = on.clone().without_weight();
    // (The wind on a piece is wider for its ice whether or not the ice's
    // weight is taken.)
    let mut wind = on_pole(t, &acting);
    for l in &mut wind {
        l.force[2] = 0.0;
    }
    wind.retain(|l| l.force != [0.0; 3]);
    let iced = OnEquipment {
        wind: [0.0; 2],
        ..acting
    };
    let weight = on_pole(t, &OnEquipment::weight_alone(on.weight));
    let loads = [weight, on_pole(t, &iced), wind];
    let ends = |l: &[PoleLoad], other: f64| {
        if l.is_empty() {
            vec![1.0]
        } else {
            vec![1.0, other]
        }
    };
    let mut out = Vec::new();
    for w in ends(&loads[0], 0.0) {
        for i in ends(&loads[1], 0.0) {
            for v in ends(&loads[2], -1.0) {
                let mut case = case.clone();
                for (loads, times) in loads.iter().zip([w, i, v]) {
                    if times != 0.0 {
                        case.loads.extend(loads.iter().map(|l| PoleLoad {
                            force: l.force.map(|f| f * times),
                            ..*l
                        }));
                    }
                }
                let words: Vec<&str> = [(w, NO_WEIGHT), (i, NO_ICE), (v, OTHER_SIDE)]
                    .into_iter()
                    .filter_map(|(times, words)| (times != 1.0).then_some(words))
                    .collect();
                out.push(Way {
                    words: words.join(", "),
                    case,
                });
            }
        }
    }
    out
}

/// How many [`ways`] a case on a pole of type `t` has at most, by the values
/// its equipment gives: for the time a run takes.
pub fn most_ways(t: &StructureType) -> usize {
    let any = |f: &dyn Fn(&Equipment) -> bool| 1 + usize::from(t.equipment.iter().any(f));
    any(&|e| e.weight.is_some())
        * any(&|e| e.outline.is_some() || e.plan().is_some())
        * any(&|e| e.drag_areas().iter().any(Option::is_some))
}

/// The name a way called `words` has where only the structure's own weight
/// acts: without what is said of ice, snow and wind.
pub fn way_under_weight(words: &str) -> String {
    let kept: Vec<&str> = (words.split(", "))
        .filter(|w| ![NO_ICE, OTHER_SIDE].contains(w))
        .collect();
    kept.join(", ")
}

/// Which of the `checked` [`ways`] (by their words) counts, and its check:
/// the largest usage, the first of equal ones; said in what governs where it
/// is not the first way. Err: one of them is not checked.
pub fn worst(ways: &[&str], checked: Vec<CaseCheck>) -> Result<(usize, Checked), String> {
    let mut worst: Option<(usize, Checked)> = None;
    for (k, c) in checked.into_iter().enumerate() {
        let c = c.map_err(|e| match ways[k] {
            "" => e,
            words => format!("{words}: {e}"),
        })?;
        let more =
            (worst.as_ref()).is_none_or(|(_, (w, _))| usage_order(c.0.usage, w.usage).is_gt());
        if more {
            worst = Some((k, c));
        }
    }
    let (k, mut c) = worst.ok_or("no way to check")?;
    if !ways[k].is_empty() {
        c.0.governs.push_str(&format!(" ({})", ways[k]));
    }
    Ok((k, c))
}

/// What is said of the equipment of `t`, on an extension of `dz` m, on its
/// pole in a case: what is left
/// out, each NOT ON THE SAFE SIDE, then what is taken. Empty: none.
pub fn said_on_pole(t: &StructureType, on: &OnEquipment, dz: f64) -> Vec<String> {
    if t.equipment.is_empty() {
        return Vec::new();
    }
    let mut out = lacking(t, on, dz);
    for (k, e) in t.equipment.iter().enumerate() {
        if above_the_feet(t, e).is_none() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: equipment {}: its place is not known, so its loads are \
                 left out and the pole can carry more than computed; give its place ({WHERE})",
                e.name(k)
            ));
        }
    }
    out.push(format!(
        "equipment on the pole, factored: {}; the largest usage of: its weight with and without, \
         the ice and snow on it with and without, the wind on it from either side",
        words(t, on)
    ));
    out
}

#[cfg(test)]
#[path = "equipment_tests.rs"]
mod tests;
