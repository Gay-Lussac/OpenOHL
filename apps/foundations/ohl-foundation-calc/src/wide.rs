// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Beams that are the footing: where feet are tied by beams as deep and high
//! as the corners under the legs and wider than the chimneys, no pad spreads
//! the load. The beam does it, across its width.
//!
//! The frame ([`crate::frame`]) has each beam as a line. What its width does is
//! added here from what the frame finds, each on the safe side:
//!
//! - **It tilts** with its corners about its own axis, and the ground under it
//!   presses more on one side: [`Tilted`].
//! - **It is twisted** by that, and by the moments that tip its corners:
//!   [`ends`].
//! - **Its ends turn, lift and press the corners**, and those bend about the
//!   chimneys, along the beam and across it: [`across`], used by
//!   `sections/pad.rs`.

use ohl_foundation_model::foundation::FoundationType;

use crate::frame::{Beam, Forces, Solved};
use crate::result::BeamEnd;

/// Whether the beams of `f` are its footings: on the ground, as deep and as
/// high as the corners, and wider than the chimneys.
pub fn is_footing(f: &FoundationType) -> bool {
    let (Some(beam), Some(foot)) = (&f.frame, &f.footing) else {
        return false;
    };
    let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let chimney = foot.chimney_width.or(foot.chimney_diameter);
    beam.on_ground
        && same(beam.underside.si(), foot.depth.si())
        && same(beam.height.si(), foot.pad_height.si())
        && chimney.is_some_and(|c| beam.width.si() > c.si() + 1e-6)
}

/// A metre of a beam that tilts about its axis on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tilted {
    /// How far off its middle the ground presses, m.
    pub off: f64,
    /// The moment that is, N·m per metre.
    pub moment: f64,
}

impl Tilted {
    /// `width` wide, pressed with `down` N/m on `springs` N/m² per metre and
    /// tilted by `turn`: the ground presses in proportion to how far each
    /// point goes down, and pulls nowhere.
    pub fn new(width: f64, down: f64, springs: f64, turn: f64) -> Self {
        // What the pressure grows by across the width, N/m³.
        let steep = springs / width * turn.abs();
        if down <= 0.0 || steep <= 0.0 {
            return Self {
                off: 0.0,
                moment: 0.0,
            };
        }
        let moment = steep * width.powi(3) / 12.0;
        let off = if steep * width * width / 2.0 <= down {
            moment / down
        } else {
            // (One side is off the ground: a triangle this wide.)
            width / 2.0 - (2.0 * down / steep).sqrt() / 3.0
        };
        Self {
            off,
            moment: down * off,
        }
    }

    /// How many times more of what its ground carries it takes than without
    /// the tilt: the same push on the width that has it in its middle, b' = b −
    /// 2 e, and there the ground carries no less than b'/b of its pressure
    /// under b (what comes from its own weight goes with the width, the rest
    /// stays).
    pub fn times(&self, width: f64) -> f64 {
        (width / (width - 2.0 * self.off)).powi(2)
    }
}

/// The ground under each station of `beam`, `width` wide, in `solved`: it
/// tilts in between as straight as if twisted evenly from corner to corner.
pub(crate) fn tilted(beam: &Beam, of: &Forces, solved: &Solved, width: f64) -> Vec<Tilted> {
    let axis = if beam.ahead { 4 } else { 3 };
    let [from, to] = beam.ends.map(|c| solved.corners[c].movement[axis]);
    let long = beam.length();
    (of.stations.iter())
        .map(|s| {
            let turn = from + (to - from) * s.at / long;
            let bed = beam.beds.iter().find(|b| s.at <= b.to + 1e-9);
            let springs = bed.map_or(0.0, |b| b.springs);
            Tilted::new(width, s.presses, springs, turn)
        })
        .collect()
}

/// The largest twist of `beam`, N·m: all that tips either of its corners about
/// its axis, as if the ground under that took none of it, and half of what
/// the ground turns the beam itself with.
pub(crate) fn most_twist(beam: &Beam, of: &Forces, solved: &Solved, tilted: &[Tilted]) -> f64 {
    let axis = usize::from(beam.ahead);
    let base = (beam.ends.iter())
        .map(|c| solved.corners[*c].load.moment[axis].abs())
        .fold(0.0, f64::max);
    of.twist.abs() + base + by_ground(beam, tilted)
}

/// What the ground under a beam that tilts twists its ends with: held at both,
/// half of it each at the most.
fn by_ground(beam: &Beam, tilted: &[Tilted]) -> f64 {
    let most = tilted.iter().map(|t| t.moment).fold(0.0, f64::max);
    most * beam.length() / 2.0
}

/// What the beams bring to each corner, by its number.
pub(crate) fn ends(beams: &[Beam], solved: &Solved, width: f64) -> [Vec<BeamEnd>; 4] {
    let mut out: [Vec<BeamEnd>; 4] = Default::default();
    for (beam, of) in beams.iter().zip(&solved.beams) {
        let tilted = tilted(beam, of, solved, width);
        let most = most_twist(beam, of, solved, &tilted);
        let more = by_ground(beam, &tilted);
        let its = [of.stations.first(), of.stations.last()];
        let axis = usize::from(beam.ahead);
        for (k, (corner, at)) in beam.ends.into_iter().zip(its).enumerate() {
            let Some(at) = at else { continue };
            // (From the first to the second.)
            let out_of = [1.0, -1.0][k];
            let twist = out_of * of.twist;
            // (The ground turns the beam back, and it the corner. Not where
            // that would help.)
            let back = more.copysign(-solved.corners[corner].movement[3 + axis]);
            let back = if twist * back < 0.0 { 0.0 } else { back };
            out[corner].push(BeamEnd {
                axis,
                out: out_of,
                width,
                up: out_of * at.shear,
                moment: [at.moment, at.level],
                axial: of.axial,
                level: of.level_shear,
                twist: twist + back,
                most,
            });
        }
    }
    out
}

/// Shear force and bending moment in the section of a corner square to `axis`,
/// `s` from its middle, by the end `b` of a beam that runs beside it: its push
/// spread evenly over its width and its twist in proportion to how far from
/// its middle, as much of them as is beyond the section.
pub(crate) fn across(b: &BeamEnd, (axis, sign): (usize, f64), s: f64) -> [f64; 2] {
    let far = b.width / 2.0;
    if s >= far {
        return [0.0; 2];
    }
    let even = b.up / b.width;
    // (A moment about x lifts what is ahead, one about y what is left.)
    let turns = if axis == 1 { 1.0 } else { -1.0 };
    let steep = sign * turns * 12.0 * b.twist / b.width.powi(3);
    let [one, two, three] = [1, 2, 3].map(|n| far.powi(n) - s.powi(n));
    [
        even * one + steep * two / 2.0,
        even * one * one / 2.0 + steep * (three / 3.0 - s * two / 2.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    /// 2.4 m wide, 240 kN/m down on 24 MN/m²: 10 mm deep. Tilted by 0.002 the
    /// edges press 100 ± 24 kPa: 24·2.4²/6 = 23.04 kN·m per metre, 0.096 m off
    /// the middle. Tilted by 0.02 it is on the ground with x of its width:
    /// 200 kPa/m · x²/2 = 240 kN/m, x = 1.549 m, off by 1.2 − x/3.
    #[test]
    fn a_beam_that_tilts_presses_on_one_side() {
        let t = Tilted::new(2.4, 240e3, 24e6, 0.002);
        near(t.moment, 23.04e3);
        near(t.off, 0.096);
        near(t.times(2.4), (2.4_f64 / 2.208).powi(2));
        let t = Tilted::new(2.4, 240e3, 24e6, -0.02);
        near(t.off, 1.2 - 2.4_f64.sqrt() / 3.0);
        near(t.moment, 240e3 * t.off);
        // Just before and just after a side lifts off it is the same.
        let at = |turn: f64| Tilted::new(2.4, 240e3, 24e6, turn).off;
        assert!((at(0.0083333) - at(0.0083334)).abs() < 1e-5);
        near(Tilted::new(2.4, 0.0, 24e6, 0.002).moment, 0.0);
    }

    /// 240 kN up over 2.4 m: 100 kN/m; beyond 0.35 m from the middle 85 kN at
    /// 0.425 m. Twisted by 115.2 kN·m: 100 kN/m per metre from the middle; the
    /// whole of both sides turns with just that much.
    #[test]
    fn a_beams_end_across_its_width() {
        let end = |up: f64, twist: f64| BeamEnd {
            axis: 1,
            out: 1.0,
            width: 2.4,
            up,
            moment: [0.0; 2],
            axial: 0.0,
            level: 0.0,
            twist,
            most: 0.0,
        };
        let [v, m] = across(&end(240e3, 0.0), (0, 1.0), 0.35);
        near(v, 85e3);
        near(m, 85e3 * 0.425);
        // (About y: left of the middle it lifts.)
        let all = |sign: f64| across(&end(0.0, 115.2e3), (0, sign), 0.0)[1];
        near(all(-1.0), 57.6e3);
        near(all(1.0), -57.6e3);
        let [v, m] = across(&end(0.0, 115.2e3), (0, -1.0), 0.35);
        near(v, 100e3 * (1.44 - 0.1225) / 2.0);
        near(
            m,
            100e3 * ((1.728 - 0.042_875) / 3.0 - 0.35 * (1.44 - 0.1225) / 2.0),
        );
        near(across(&end(240e3, 0.0), (0, 1.0), 1.3)[1], 0.0);
    }
}
