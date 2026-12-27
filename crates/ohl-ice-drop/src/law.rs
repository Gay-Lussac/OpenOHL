// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a bar pulls at a given stretch: a table of straight pieces, so that
//! its energy is the exact integral of its pull (a condition of the energy
//! check of every run).

use ohl_cables::mechanics::{MaterialState, Mechanics};
use ohl_core::units::Temperature;

/// Pieces of a wire's table between its first and last strain.
const PIECES: usize = 4096;

/// The pull of a bar, N, against its strain (stretched over unstretched
/// length, less 1): straight between the points of an even grid, straight on
/// beyond its ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Law {
    /// Strain of the first point.
    from: f64,
    /// Strain between points.
    step: f64,
    /// The pull at each point, N.
    pull: Vec<f64>,
    /// The energy per metre of unstretched length at each point, J/m, from
    /// strain 0.
    energy: Vec<f64>,
    /// The steepest slope, N: for the time step.
    stiffest: f64,
    /// No push: the pull is never below 0.
    slack: bool,
}

impl Law {
    /// A straight law through the origin, `stiffness` in N; `both_ways`: it
    /// pushes too, else it goes slack.
    pub fn straight(stiffness: f64, both_ways: bool) -> Self {
        Self::of(
            -1e-2,
            1e-2,
            vec![-1e-2 * stiffness, 0.0, 1e-2 * stiffness],
            !both_ways,
        )
    }

    /// The law of a wire at `temperature` in the material state `state`:
    /// its strands' curves where it has some, its modulus where it has none,
    /// and what its outer strands carry when pushed. Tabulated from its slack
    /// to `up_to` (N); straight on above. An error names what is wrong.
    pub fn of_wire(
        wire: &Mechanics,
        temperature: Temperature,
        state: &MaterialState,
        up_to: f64,
    ) -> Result<Self, String> {
        let at = |pull: f64| {
            wire.strain(ohl_core::units::Force::from_si(pull), temperature, state)
                .map_err(|e| e.to_string())
        };
        let (low, high) = (at(0.0)?, at(up_to)?);
        if high <= low || high.is_nan() || low.is_nan() {
            return Err(format!(
                "the wire's stress-strain curve does not rise up to {:.1} kN",
                up_to / 1000.0
            ));
        }
        // A little below its slack, so that the pull 0 is in the table.
        let step = (high - low) / (PIECES - 8) as f64;
        let from = low - 8.0 * step;
        let pull = (0..=PIECES)
            .map(|k| {
                wire.tension(from + step * k as f64, temperature, state)
                    .si()
                    .max(0.0)
            })
            .collect();
        Ok(Self::of(from, step, pull, true))
    }

    fn of(from: f64, step: f64, mut pull: Vec<f64>, slack: bool) -> Self {
        if slack {
            for p in &mut pull {
                *p = p.max(0.0);
            }
        }
        let mut energy = vec![0.0; pull.len()];
        for k in 1..pull.len() {
            energy[k] = energy[k - 1] + 0.5 * step * (pull[k - 1] + pull[k]);
        }
        let stiffest = pull
            .windows(2)
            .map(|w| (w[1] - w[0]) / step)
            .fold(0.0, f64::max);
        let mut law = Self {
            from,
            step,
            pull,
            energy,
            stiffest,
            slack,
        };
        let zero = law.energy(0.0);
        for e in &mut law.energy {
            *e -= zero;
        }
        law
    }

    /// Its steepest slope, N per unit strain.
    pub fn stiffest(&self) -> f64 {
        self.stiffest
    }

    /// The piece `strain` is on, and how far into it (in pieces; beyond the
    /// ends below 0 or above 1).
    #[inline]
    fn place(&self, strain: f64) -> (usize, f64) {
        let x = (strain - self.from) / self.step;
        let k = (x.max(0.0) as usize).min(self.pull.len() - 2);
        (k, x - k as f64)
    }

    /// Its pull at `strain`, N.
    #[inline]
    pub fn pull(&self, strain: f64) -> f64 {
        let (k, x) = self.place(strain);
        let p = self.pull[k] + (self.pull[k + 1] - self.pull[k]) * x;
        if self.slack && p < 0.0 { 0.0 } else { p }
    }

    /// Its slope at `strain`, N per unit strain (0 when slack).
    pub fn slope(&self, strain: f64) -> f64 {
        let (k, x) = self.place(strain);
        let rise = self.pull[k + 1] - self.pull[k];
        if self.slack && self.pull[k] + rise * x < 0.0 {
            0.0
        } else {
            rise / self.step
        }
    }

    /// The energy stored per metre of unstretched length at `strain`, J/m
    /// (0 at strain 0).
    pub fn energy(&self, strain: f64) -> f64 {
        let (k, x) = self.place(strain);
        let (a, rise) = (self.pull[k], self.pull[k + 1] - self.pull[k]);
        // Where it goes slack nothing more is given back.
        let x = if self.slack && a + rise * x < 0.0 {
            if rise > 0.0 { -a / rise } else { x }
        } else {
            x
        };
        self.energy[k] + self.step * x * (a + 0.5 * rise * x)
    }

    /// The strain at which it pulls `pull` N (the smallest above its slack).
    pub fn strain(&self, pull: f64) -> Option<f64> {
        let last = self.pull.len() - 1;
        let k = self.pull[1..last]
            .iter()
            .position(|&p| p >= pull)
            .unwrap_or(last - 1);
        let rise = self.pull[k + 1] - self.pull[k];
        (rise > 0.0).then(|| self.from + self.step * (k as f64 + (pull - self.pull[k]) / rise))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_law_pulls_and_stores_as_by_hand() {
        let law = Law::straight(30e6, false);
        for e in [0.0, 3e-4, 1e-3, 0.02] {
            assert!((law.pull(e) - 30e6 * e).abs() < 1e-6, "{e}");
            assert!((law.energy(e) - 0.5 * 30e6 * e * e).abs() < 1e-6, "{e}");
        }
        assert_eq!(law.pull(-1e-3), 0.0);
        assert_eq!(law.pull(-0.5), 0.0);
        assert!(law.energy(-1e-3).abs() < 1e-12);
        assert!(law.energy(-0.5).abs() < 1e-12);
        assert!((law.strain(45e3).unwrap() - 1.5e-3).abs() < 1e-15);
        assert!((law.strain(900e3).unwrap() - 0.03).abs() < 1e-12);
        let both = Law::straight(30e6, true);
        assert!((both.pull(-1e-3) + 30e3).abs() < 1e-6);
        assert!((both.energy(-1e-3) - 15.0).abs() < 1e-9);
    }
}
