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

use ohl_structures_fe::condense::PoleBody;
use ohl_structures_fe::{Pole, PoleLoad};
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
pub fn pole_ice(pole: &Pole, ice: ShaftIce) -> (Vec<PoleLoad>, f64) {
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
pub fn iced_wind(pole: &Pole, widening: f64) -> f64 {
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
