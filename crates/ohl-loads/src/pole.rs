// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a load case puts on a pole's own shaft besides the wires' loads:
//! its ice and its wind (theory: Structure wind, Ice on the structure).
//! One place for the line's pole check, its coupled solves at calculation
//! levels 3 and 4, and OHL-Structure's pole check
//! (`ohl_structure_link::run`), so that the same case gives the same
//! usage in both applications (2026-12-21). A shaft checked by a design
//! code is checked by its bundled plugin ([`ohl_member_check::pole`],
//! 2026-12-22).
//!
//! Every height is above the pole's feet (its ground line), as the pole
//! check, the wires' points ([`StructureType::point_local`]) and the
//! pole's frame model count them — never the structure type's own z,
//! whose 0 may lie above or below the feet (`foot`; before 2026-12-21 the
//! ice took it, so it hung too low where the feet are below z = 0).
//!
//! [`StructureType::point_local`]: ohl_structures::StructureType::point_local

use ohl_core::budget::Budget;
use ohl_structures_fe::condense::PoleBody;
use ohl_structures_fe::pole::{PoleDemand, PoleLoading, ShaftCode, pole_demand};
use ohl_structures_fe::{Pole, PoleCheck, PoleLoad};
use ohl_weather::WeatherCase;

use crate::pole_torsion::{self, Bent};
use crate::{IceOn, LoadCase};

/// The pieces a pole's ice is put on.
const POLE_ICE_PIECES: usize = 8;

/// The heights a pole's ice is put at: the middle of each of
/// [`POLE_ICE_PIECES`] pieces of equal height above its feet, m.
pub(crate) fn ice_heights(pole: &Pole) -> impl Iterator<Item = f64> {
    let piece = pole.height() / POLE_ICE_PIECES as f64;
    (0..POLE_ICE_PIECES).map(move |k| (k as f64 + 0.5) * piece)
}

/// The ice on a pole's shaft as one case gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShaftIce {
    /// A radial thickness of a density all round the shaft.
    Layer(IceOn),
    /// A weight per metre of the shaft, N/m (no thickness: no wider for
    /// the wind).
    PerMetre(f64),
}

impl ShaftIce {
    /// Its weight per metre of a shaft of perimeter `p` (m), N/m.
    pub(crate) fn weight_per_metre(self, p: f64) -> f64 {
        match self {
            Self::Layer(i) => i.weight_per_metre(p),
            Self::PerMetre(w) => w,
        }
    }

    /// How much wider it makes the shaft for the wind, m (2·t).
    pub fn widening(self) -> f64 {
        match self {
            Self::Layer(i) => 2.0 * i.thickness,
            Self::PerMetre(_) => 0.0,
        }
    }
}

/// The ice on a pole's shaft above the ground (version 4): ρ·g·(P·t +
/// π·t²) per metre, P its perimeter at that height (a polygon's own,
/// corners included, 2026-11-08: before π·D, not on the safe side), or
/// the weight per metre given, as vertical loads on its axis at the
/// middle of [`POLE_ICE_PIECES`] pieces of equal height above its feet;
/// with the total weight, N. Unfactored.
pub(crate) fn pole_ice(pole: &Pole, ice: ShaftIce) -> (Vec<PoleLoad>, f64) {
    let piece = pole.height() / POLE_ICE_PIECES as f64;
    let mut total = 0.0;
    let loads = ice_heights(pole)
        .map(|z| {
            let w = ice.weight_per_metre(pole.perimeter_at(z)) * piece;
            total += w;
            PoleLoad {
                point: [0.0, 0.0, z],
                force: [0.0, 0.0, -w],
                moment: [0.0; 3],
            }
        })
        .collect();
    (loads, total)
}

/// What the wind's pressure on a pole is times for its ice, `widening`
/// (m, 2·t) wider: (D + 2t)/D at the top, the largest ratio along the
/// pole (conservative).
fn iced_wind(pole: &Pole, widening: f64) -> f64 {
    let top = pole.diameter_at(pole.height());
    if top > 0.0 {
        (top + widening) / top
    } else {
        1.0
    }
}

/// The wind, ice and snow of a case at a placed structure on the pole of
/// type `t` and its equipment, unfactored, as the pole check takes them: for
/// the line's coupled solves (calculation levels 3 and 4) and the deflected
/// pole drawn. (The equipment's weight is there as the wires are strung.)
pub(crate) fn pole_body(
    t: &ohl_structures::StructureType,
    pole: &Pole,
    placed: Option<&ohl_line::Structure>,
    case: &LoadCase,
    w: &WeatherCase,
) -> PoleBody {
    let mut b = PoleBody::default();
    let mut iced = 1.0;
    if let Ok(Some(ice)) = case.structure_ice_at(w, placed) {
        let ice = ShaftIce::Layer(ice);
        b.loads = pole_ice(pole, ice).0;
        iced = iced_wind(pole, ice.widening());
    }
    let wind = case.structure_wind_at(w, placed);
    let [tx, ty] = wind.towards_xy();
    b.wind = [tx * wind.pressure * iced, ty * wind.pressure * iced];
    if !t.equipment.is_empty() {
        let (on, _) = crate::equipment::OnEquipment::of(case, Some(w), placed, false);
        (b.loads).extend(crate::equipment::on_pole(t, &on.without_weight()));
    }
    b
}

/// Said of the wind on a pole whose type gives wind bands ([`bands_note`]).
const BANDS_BESIDE: &str = "the wind is on the pole's shaft alone (pressure × drag × diameter): \
     the type's wind bands are not in this check, only in the list of structure loads, since they \
     can hold the shaft too; what stands beside the shaft (arms, equipment) has no wind here";

/// The same where the type gives the pole's equipment.
const BANDS_BESIDE_EQUIPMENT: &str = "the wind is on the pole's shaft (pressure × drag × \
     diameter) and on its equipment given ([[equipment]]): the type's wind bands are not in this \
     check, only in the list of structure loads, since they can hold the shaft and the equipment \
     too";

/// What is said of a pole check with the factored `wind` on the shaft where
/// the type `t` gives wind bands (`[[wind.band]]`; 2026-12-27: before,
/// nothing, though a model's member wind says it). None: no bands, or no
/// wind.
pub fn bands_note(t: &ohl_structures::StructureType, wind: [f64; 2]) -> Option<&'static str> {
    let bands = t.wind.as_ref().is_some_and(|w| !w.bands.is_empty());
    let said = if t.equipment.is_empty() {
        BANDS_BESIDE
    } else {
        BANDS_BESIDE_EQUIPMENT
    };
    (bands && wind != [0.0; 2]).then_some(said)
}

/// Said of snow in a case on a pole of type `t`.
pub fn no_snow_note(t: &ohl_structures::StructureType) -> &'static str {
    if t.equipment.is_empty() {
        "no snow on a pole (no horizontal surface)"
    } else {
        "no snow on the pole's shaft (no horizontal surface), only on its equipment"
    }
}

/// What the check of `pole` leaves out of its usage beside what the core
/// says itself, each with why it can be unsafe and what makes it safe:
/// said in what governs, in both applications and on the command line
/// ([`mark_pole`]). Empty: nothing.
///
/// A pole without a density (2026-12-21) has no weight of its own: the
/// check ran without it and nothing said so.
///
/// A pole without a drag where the wind standard's coefficient is missing
/// (its plugin missing or failing, 2026-12-22): the wind on the shaft
/// takes the factor 1.
pub fn pole_marks(pole: &Pole) -> Vec<String> {
    let mut out = Vec::new();
    if pole.density == 0.0 {
        out.push(
            "the pole's own weight left out (no density given): its axial force and its \
             P-Delta are too low, so its usage can be higher than shown; give its density \
             (Pole design, or the pole file)"
                .to_owned(),
        );
    }
    if let Some(why) = pole.drag.missing() {
        out.push(format!(
            "the wind on the shaft takes the drag factor 1: the pole gives none and the wind \
             standard's coefficient is missing: {why}; a standard's is larger, so its usage can \
             be higher than shown; mend what is named here, or give the pole's drag"
        ));
    }
    out
}

/// Puts [`pole_marks`] of `pole` in what `governs` its check, as every
/// part of a check not done is marked: never shown as passing.
pub fn mark_pole(pole: &Pole, governs: &mut String) {
    for m in pole_marks(pole) {
        governs.push_str(&format!(" {} {m}]", ohl_structures_fe::check::NOT_SAFE));
    }
}

/// A load case on a pole as the pole check takes it: the one check of
/// both applications (the line's **pole** check, OHL-Structure's Results).
#[derive(Debug, Clone, PartialEq)]
pub struct PoleCase {
    /// The factored loads on the pole: the wires' at their points, and the
    /// ice put on its shaft ([`PoleCase::put_ice`]).
    pub loads: Vec<PoleLoad>,
    /// The factored wind pressure on the bare pole along where it blows,
    /// Pa (structure axes x, y).
    pub wind: [f64; 2],
    /// How much wider the ice makes the shaft for the wind, m.
    pub widening: f64,
    /// The case's strength factor.
    pub strength: f64,
    /// The case's factor on the pole's own weight.
    pub self_weight: f64,
    /// The lean of a tilted base, its axis's move per metre of height
    /// (x, y; zero: upright).
    pub lean: [f64; 2],
    /// How far the pole's ground line stands above the real ground, m: on
    /// an extension its height `dz` (0: none). The shaft below the
    /// structure's feet is not in the file (a pole's outline starts at
    /// them), so it is not checked: said, not on the safe side
    /// (`PoleCase::raised_mark`).
    pub raised: f64,
}

impl PoleCase {
    /// A case with no load: strength factor and own weight's factor
    /// given.
    pub fn new(strength: f64, self_weight: f64) -> Self {
        Self {
            loads: Vec::new(),
            wind: [0.0; 2],
            widening: 0.0,
            strength,
            self_weight,
            lean: [0.0; 2],
            raised: 0.0,
        }
    }

    /// The first-order bending moments (N·m) of the case on `pole` at its
    /// ground line and at the real ground, [`PoleCase::raised`] lower: the
    /// loads and the wind on the shaft above the ground line; the wind on
    /// the extension itself is not in it (its width is not known).
    pub fn moments_down_to_the_ground(&self, pole: &Pole) -> [f64; 2] {
        const PIECES: usize = 50;
        let wind = self.wind.map(|w| w * self.iced(pole) * pole.drag_factor());
        let dz = pole.height() / PIECES as f64;
        let on_shaft: Vec<(f64, f64)> = (0..PIECES)
            .map(|k| (k as f64 + 0.5) * dz)
            .map(|z| (z, pole.diameter_at(z) * dz))
            .collect();
        [0.0, -self.raised].map(|h| {
            let mut m = [0.0; 2];
            for l in &self.loads {
                let z = l.point[2] - h;
                m[0] += l.point[1] * l.force[2] - z * l.force[1] + l.moment[0];
                m[1] += z * l.force[0] - l.point[0] * l.force[2] + l.moment[1];
            }
            for (z, area) in &on_shaft {
                m[0] -= (z - h) * wind[1] * area;
                m[1] += (z - h) * wind[0] * area;
            }
            m[0].hypot(m[1])
        })
    }

    /// What is said of a pole standing on an extension (2026-12-21; before,
    /// nothing): the bending at the real ground against that at the ground
    /// line checked, and what makes it safe. None: not on one.
    fn raised_mark(&self, pole: &Pole) -> Option<String> {
        if self.raised <= 0.0 {
            return None;
        }
        let [at_line, at_ground] = self.moments_down_to_the_ground(pole);
        let times = if at_line > 1e-6 * at_ground {
            format!(
                "{:.2} times that at the ground line checked",
                at_ground / at_line
            )
        } else {
            "none at the ground line checked".to_owned()
        };
        Some(format!(
            "it stands on an extension {:.2} m high, whose shaft is not in the file and not \
             checked: the bending moment at the real ground is {:.1} kN m, {times} (first order, \
             without the wind on the extension), so its usage can be higher than shown; check it \
             as a structure of its own with its whole height",
            self.raised,
            at_ground / 1e3
        ))
    }

    /// Puts `ice` on the shaft of `pole`: its weight times `factor` on the
    /// axis (`pole_ice`) and the shaft wider for the wind. Gives its
    /// weight, unfactored, N.
    pub fn put_ice(&mut self, pole: &Pole, ice: ShaftIce, factor: f64) -> f64 {
        let (loads, weight) = pole_ice(pole, ice);
        self.loads.extend(loads.into_iter().map(|mut l| {
            l.force[2] *= factor;
            l
        }));
        self.widening += ice.widening();
        weight
    }

    /// What the wind on `pole` is times for the ice on it
    /// (`iced_wind`; 1 without).
    pub fn iced(&self, pole: &Pole) -> f64 {
        iced_wind(pole, self.widening)
    }

    /// What the case (named `name` in messages) asks of `pole`, P-Delta on:
    /// upright, and on a tilted base leaning too. [`check_demands`] makes
    /// the check of it.
    pub fn demand(&self, name: &str, pole: &Pole, budget: &Budget) -> Result<CaseDemand, String> {
        let iced = self.iced(pole);
        let of = |lean: [f64; 2]| {
            let loading = PoleLoading {
                name,
                loads: &self.loads,
                wind: self.wind.map(|w| w * iced),
                strength: self.strength,
                self_weight: self.self_weight,
                lean,
            };
            Asked::of(pole, &loading, true, budget)
        };
        let upright = of([0.0; 2])?;
        let leaning = if self.lean == [0.0; 2] {
            None
        } else {
            Some(of(self.lean).map_err(leaning_error)?)
        };
        Ok(CaseDemand {
            upright,
            leaning,
            raised: self.raised_mark(pole),
        })
    }

    /// The check of `pole`, P-Delta on, its shaft by `code` where a design
    /// code checks it; on a tilted base the larger usage of leaning and
    /// upright (on the safe side), with both usages (leaning, upright). One
    /// case alone: [`check_demands`] asks the code once for many.
    pub fn check(
        &self,
        name: &str,
        pole: &Pole,
        code: &dyn ShaftCode,
        budget: &Budget,
    ) -> CaseCheck {
        check_demands(pole, vec![self.demand(name, pole, budget)], code)
            .pop()
            .expect("one load case")
    }
}

fn leaning_error(e: String) -> String {
    format!("leaning on its tilted base: {e}")
}

/// A check, and on a tilted base the usages (leaning, upright) it is the
/// larger of.
pub type Checked = (PoleCheck, Option<[f64; 2]>);

/// The check of one load case. Err: why it is not checked.
pub type CaseCheck = Result<Checked, String>;

/// What a loading asks of a pole, and the pole bent under it (none: its
/// torsion is not checked, it buckles, or without P-Delta).
#[derive(Debug, Clone)]
struct Asked {
    demand: PoleDemand,
    bent: Option<Result<Bent, String>>,
}

impl Asked {
    fn of(pole: &Pole, on: &PoleLoading, p_delta: bool, budget: &Budget) -> Result<Self, String> {
        let demand = pole_demand(pole, on, p_delta, budget)?;
        // (Without a design code its torsion is not checked, which the check
        // says.)
        let bent = (p_delta && pole.code_method().is_some() && !demand.buckles())
            .then(|| Bent::of(pole, on, budget))
            .flatten();
        Ok(Self { demand, bent })
    }
}

/// What `on` twists the foot of `pole` by about the vertical with the pole
/// bent under it (P-Delta), N·m. None: it has no elasticity. Err: the bent
/// pole is not solved.
pub fn ground_twist(pole: &Pole, on: &PoleLoading, budget: &Budget) -> Option<Result<f64, String>> {
    Bent::of(pole, on, budget).map(|b| Ok(b?.twist()))
}

/// The core's check of `pole` for each of `asked`, in their order, with the
/// torsion of the bent pole ([`crate::pole_torsion`]) and [`pole_marks`].
fn checks(
    pole: &Pole,
    asked: Vec<Result<Asked, String>>,
    code: &dyn ShaftCode,
) -> Vec<Result<PoleCheck, String>> {
    let (demands, bent): (Vec<_>, Vec<_>) = (asked.into_iter())
        .map(|a| match a {
            Ok(a) => (Ok(a.demand), a.bent),
            Err(e) => (Err(e), None),
        })
        .unzip();
    let mut checked = pole_torsion::checks(pole, demands, &bent, code);
    for c in checked.iter_mut().flatten() {
        mark_pole(pole, &mut c.governs);
    }
    checked
}

/// The check of `pole` under each of `cases`, upright or leaning as each
/// says, with everything its result has to say: the command line's.
pub fn check_loadings(
    pole: &Pole,
    cases: &[PoleLoading],
    p_delta: bool,
    code: &dyn ShaftCode,
    budget: &Budget,
) -> Vec<Result<PoleCheck, String>> {
    let asked = (cases.iter())
        .map(|c| Asked::of(pole, c, p_delta, budget))
        .collect();
    checks(pole, asked, code)
}

/// What a load case asks of a pole ([`PoleCase::demand`]).
#[derive(Debug, Clone)]
pub struct CaseDemand {
    upright: Asked,
    leaning: Option<Asked>,
    raised: Option<String>,
}

/// The check of `pole` for each of `demands` (its load cases'), in their
/// order, its shaft by `code` where a design code checks it: asked once,
/// with every load case. A demand that failed stays its error.
pub fn check_demands(
    pole: &Pole,
    demands: Vec<Result<CaseDemand, String>>,
    code: &dyn ShaftCode,
) -> Vec<CaseCheck> {
    // Upright, then leaning, of each load case: one after the other.
    let mut asked = Vec::new();
    let cases: Vec<Result<(bool, Option<String>), String>> = demands
        .into_iter()
        .map(|d| {
            let d = d?;
            asked.push(Ok(d.upright));
            let leans = d.leaning.is_some();
            asked.extend(d.leaning.map(Ok));
            Ok((leans, d.raised))
        })
        .collect();
    let mut checked = checks(pole, asked, code).into_iter();
    let mut next = |raised: &Option<String>| {
        checked.next().expect("a check per demand").map(|mut c| {
            if let Some(m) = raised {
                let mark = ohl_structures_fe::check::NOT_SAFE;
                c.governs.push_str(&format!(" {mark} {m}]"));
            }
            c
        })
    };
    cases
        .into_iter()
        .map(|case| {
            let (leans, raised) = case?;
            let upright = next(&raised);
            let leaning = leans.then(|| next(&raised));
            let upright = upright?;
            let Some(leaning) = leaning else {
                return Ok((upright, None));
            };
            let leaning = leaning.map_err(leaning_error)?;
            let both = [leaning.usage, upright.usage];
            let larger =
                if ohl_structures_fe::check::usage_order(leaning.usage, upright.usage).is_ge() {
                    leaning
                } else {
                    upright
                };
            Ok((larger, Some(both)))
        })
        .collect()
}
