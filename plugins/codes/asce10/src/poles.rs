// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin's pole method (`pole-check`, 2026-12-22, O4 stage 3): steel
//! shafts by ASCE/SEI 48-19 ([`asce48`]).

use crate::pole::{Case, Pole, PoleResult};
use crate::{asce48, params};

/// The governing section of `pole` in each load case by method `method`,
/// with the text of the parameter file for the plugin ("" none). Err: no
/// such method, a parameter file with values, or data the method needs
/// missing or not its own.
pub fn check_pole(
    method: &str,
    pole: &Pole,
    cases: &[Case],
    parameters: &str,
) -> Result<Vec<PoleResult>, String> {
    if method != asce48::NAME {
        return Err(format!(
            "no pole method \"{method}\" (this plugin gives {})",
            asce48::NAME
        ));
    }
    params::parse(parameters)?;
    asce48::check_pole(pole, cases)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pole::{Forces, Section, Shaft};

    fn pole() -> Pole {
        Pole {
            id: "P".into(),
            height: 10.0,
            mid_diameter: 0.4,
            yield_strength: Some(345e6),
            sections: [0.0, 5.0, 10.0]
                .map(|height| Section {
                    height,
                    diameter: 0.4,
                    wall: Some(0.008),
                })
                .to_vec(),
            ..Pole::default()
        }
    }

    fn case(moments: [f64; 3], strength: f64) -> Case {
        Case {
            name: "wind".into(),
            strength,
            forces: moments
                .map(|moment| Forces {
                    axial: 20e3,
                    moment,
                    shear: 10e3,
                    torsion: 0.0,
                })
                .to_vec(),
        }
    }

    fn check(pole: &Pole, cases: &[Case]) -> Result<Vec<PoleResult>, String> {
        check_pole("asce48-19", pole, cases, "")
    }

    /// The core's test of a round steel shaft by hand (400 × 8 mm, F_y 345
    /// MPa, 20 kN down and 10 kN across at 10 m): the ground line governs,
    /// the compression side's combined stress on F_y; the capacity is
    /// F_y I/c; nothing left out said, nothing else taken.
    #[test]
    fn a_steel_shaft_by_asce48() {
        let r = check(&pole(), &[case([100e3, 50e3, 0.0], 1.0)]).unwrap();
        let (d, t) = (0.4f64, 0.008f64);
        let a = std::f64::consts::PI / 4.0 * (d * d - (d - 2.0 * t).powi(2));
        let i = std::f64::consts::PI / 64.0 * (d.powi(4) - (d - 2.0 * t).powi(4));
        let sigma = 20e3 / a + 100e3 * 0.2 / i;
        let tau = 2.0 * 10e3 / a;
        let want = (sigma * sigma + 3.0 * tau * tau).sqrt() / 345e6;
        let r = &r[0];
        assert_eq!(r.section, 0);
        assert!((r.usage - want).abs() < 1e-9, "{} {want}", r.usage);
        assert!((r.capacity / (345e6 * i / 0.2) - 1.0).abs() < 1e-12);
        assert!(r.check.starts_with("compression side"), "{}", r.check);
        assert_eq!((r.basis.as_str(), &r.not_safe), ("", &None));
    }

    /// Every result is the usage's own, bit for bit: the largest over the
    /// sections, the lowest of equal ones, each case with its strength
    /// factor (which the capacity does not have).
    #[test]
    fn the_governing_section_of_each_case() {
        let mut p = pole();
        p.sides = Some(12);
        let cases = [
            case([100e3, 120e3, 0.0], 1.0),
            case([80e3, 80e3, 80e3], 0.9),
        ];
        let r = check(&p, &cases).unwrap();
        assert_eq!((r.len(), r[0].section, r[1].section), (2, 1, 0));
        let s = Shaft {
            sides: Some(12),
            d: 0.4,
            t: 0.008,
            bend_radius: None,
        };
        let (u, words) = asce48::usage(&s, 20e3, 80e3, 10e3, 0.0, 345e6, 0.9);
        assert_eq!((r[1].usage, &r[1].check), (u, &words));
        assert_eq!(r[0].capacity, r[1].capacity);
    }

    /// Flats too slender for the standard's equations: not allowed
    /// (infinite), never an error or a pass.
    #[test]
    fn beyond_the_equations() {
        let mut p = pole();
        p.sides = Some(8);
        for s in &mut p.sections {
            s.wall = Some(0.002);
        }
        let r = check(&p, &[case([1e3, 0.0, 0.0], 1.0)]).unwrap();
        assert!(r[0].usage.is_infinite() && r[0].check.contains("only by tests"));
        assert!(r[0].capacity.is_finite());
    }

    /// Data missing or not the method's: an error that says which.
    #[test]
    fn errors_never_a_guess() {
        let c = [case([100e3, 50e3, 0.0], 1.0)];
        let mut p = pole();
        p.yield_strength = None;
        assert!(check(&p, &c).unwrap_err().contains("no yield strength"));
        let mut p = pole();
        p.sections[2].wall = None;
        assert!(check(&p, &c).unwrap_err().contains("solid at 10.0 m"));
        let e = check_pole("asce10-97", &pole(), &c, "").unwrap_err();
        assert!(e.contains("asce48-19"), "{e}");
        let e = check_pole("asce48-19", &pole(), &c, "[resistance]\nphi = 0.9\n").unwrap_err();
        assert!(e.contains("no parameters"), "{e}");
    }
}
