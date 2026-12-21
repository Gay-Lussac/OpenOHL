// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a load case puts on a pole's own shaft besides the wires' loads:
//! its ice and its wind (theory: Structure wind, Ice on the structure).
//! One place for the line's pole check, its coupled solves at calculation
//! levels 3 and 4, and OHL-Structure's pole check
//! (`ohl_structure_link::run`), so that the same case gives the same
//! usage in both applications (2026-12-21).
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
use ohl_structures_fe::{Pole, PoleCheck, PoleLoad};
use ohl_weather::WeatherCase;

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
    fn weight_per_metre(self, p: f64) -> f64 {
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

/// A pole's own wind and ice of a case at a placed structure, unfactored,
/// as the pole check takes them: for the line's coupled solves
/// (calculation levels 3 and 4) and the deflected pole drawn.
pub(crate) fn pole_body(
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
    b
}

/// What the check of `pole` leaves out of its usage beside what the core
/// says itself, each with why it can be unsafe and what makes it safe:
/// said in what governs, in both applications and on the command line
/// ([`mark_pole`]). Empty: nothing.
///
/// A pole without a density (2026-12-21) has no weight of its own: the
/// check ran without it and nothing said so.
pub fn pole_marks(pole: &Pole) -> Vec<&'static str> {
    let mut out = Vec::new();
    if pole.density == 0.0 {
        out.push(
            "the pole's own weight left out (no density given): its axial force and its \
             P-Delta are too low, so its usage can be higher than shown; give its density \
             (Pole design, or the pole file)",
        );
    } else if pole.by_timber_code() {
        // Until the core takes a solid shaft's weight (item 5's change).
        out.push(
            "the pole's own weight is in its P-Delta but not in its axial force (nor in the \
             moment of a lean), so its usage can be higher than shown; until it is, give the \
             pole's weight as a vertical load at its top too",
        );
    }
    // The one moment capacity at the ground line counts at every height
    // (2026-12-21: said; before, no word). Until the core lowers it with
    // the taper.
    if pole.capacity.is_empty()
        && pole.fibre_stress.is_none()
        && pole.moment_capacity.is_some()
        && pole.top_diameter < pole.ground_diameter
    {
        out.push(
            "the moment capacity given at the ground line is taken at every height, though the \
             shaft is thinner and weaker higher up: a section above the ground can be used more \
             than shown; give the capacity by height (its table)",
        );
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
    /// ([`PoleCase::raised_mark`]).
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
    /// axis ([`pole_ice`]) and the shaft wider for the wind. Gives its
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
    /// ([`iced_wind`]; 1 without).
    pub fn iced(&self, pole: &Pole) -> f64 {
        iced_wind(pole, self.widening)
    }

    /// The check of `pole`, P-Delta on; on a tilted base the larger usage
    /// of leaning and upright (on the safe side), with both usages
    /// (leaning, upright).
    pub fn check(
        &self,
        pole: &Pole,
        budget: &Budget,
    ) -> Result<(PoleCheck, Option<[f64; 2]>), String> {
        let iced = self.iced(pole);
        let wind = self.wind.map(|w| w * iced);
        let raised = self.raised_mark(pole);
        let run = |lean: [f64; 2]| {
            ohl_structures_fe::check_pole_leaning(
                pole,
                &self.loads,
                wind,
                self.strength,
                self.self_weight,
                lean,
                true,
                budget,
            )
            .map(|mut c| {
                mark_pole(pole, &mut c.governs);
                if let Some(m) = &raised {
                    let mark = ohl_structures_fe::check::NOT_SAFE;
                    c.governs.push_str(&format!(" {mark} {m}]"));
                }
                c
            })
        };
        let upright = run([0.0; 2])?;
        if self.lean == [0.0; 2] {
            return Ok((upright, None));
        }
        let leaning = run(self.lean).map_err(|e| format!("leaning on its tilted base: {e}"))?;
        let both = [leaning.usage, upright.usage];
        let larger = if ohl_structures_fe::check::usage_order(leaning.usage, upright.usage).is_ge()
        {
            leaning
        } else {
            upright
        };
        Ok((larger, Some(both)))
    }
}
