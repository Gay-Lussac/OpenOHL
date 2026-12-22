// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin's pole methods (`pole-check`, 2026-12-22, O4 stage 3): steel
//! shafts by SIA 263:2013 ([`shaft`]) and solid wood poles by SIA 265:2012
//! ([`sia265`]).

use crate::pole::{Case, Pole, PoleResult};
use crate::{params, shaft, sia263, sia265};

/// The governing section of `pole` in each load case by method `method`,
/// with the text of the parameter file for the plugin ("" none): its γ_M1
/// for the steel shafts; SIA 265's design values hold their own factor
/// (Table 6), so no value of the file changes them. Err: no such method, a
/// parameter file that does not read, or data the method needs missing or
/// not its own.
pub fn check_pole(
    method: &str,
    pole: &Pole,
    cases: &[Case],
    parameters: &str,
) -> Result<Vec<PoleResult>, String> {
    let check = match method {
        sia263::NAME => shaft::check_pole,
        sia265::NAME => sia265::check_pole,
        _ => {
            return Err(format!(
                "no pole method \"{method}\" (this plugin gives {}, {})",
                sia263::NAME,
                sia265::NAME
            ));
        }
    };
    params::set(params::parse(parameters)?);
    check(pole, cases)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pole::{Forces, Section, Shaft};

    /// A wood pole C24, 300 mm, 10 m above the ground.
    fn wood() -> Pole {
        Pole {
            id: "W".into(),
            height: 10.0,
            mid_diameter: 0.3,
            strength_class: Some("C24".into()),
            sections: [0.0, 5.0, 10.0]
                .map(|height| Section {
                    height,
                    diameter: 0.3,
                    wall: None,
                })
                .to_vec(),
            ..Pole::default()
        }
    }

    /// A steel tube 400 × 10 mm, S 355, 10 m above the ground.
    fn steel() -> Pole {
        Pole {
            id: "S".into(),
            mid_diameter: 0.4,
            yield_strength: Some(355e6),
            strength_class: None,
            sections: [0.0, 5.0, 10.0]
                .map(|height| Section {
                    height,
                    diameter: 0.4,
                    wall: Some(0.010),
                })
                .to_vec(),
            ..wood()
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
                    shear: 5e3,
                    torsion: 0.0,
                })
                .to_vec(),
        }
    }

    /// The core's test of a wood pole by hand: at the ground line (37) with
    /// k_c of the cantilever (L_K = 2H, the radius at mid-height), η_w 0.6
    /// when no moisture class is given, said; the capacity f_m,d η_w W.
    #[test]
    fn wood_by_sia265() {
        let cases = [case([50e3, 25e3, 0.0], 1.0)];
        let r = check_pole("sia265-2012", &wood(), &cases, "").unwrap();
        let r = &r[0];
        let c24 = sia265::class("C24").unwrap();
        let d = 0.3f64;
        let kc = sia265::kc(sia265::lambda_rel(2.0 * 10.0 / (d / 4.0), &c24));
        let a = std::f64::consts::PI * d * d / 4.0;
        let w = std::f64::consts::PI * d.powi(3) / 32.0;
        let want = 20e3 / a / (kc * 12e6 * 0.6) + 50e3 / w / (14e6 * 0.6);
        assert_eq!(r.section, 0);
        assert!((r.usage - want).abs() < 1e-9, "{} {want}", r.usage);
        assert!((r.capacity / (14e6 * 0.6 * w) - 1.0).abs() < 1e-12);
        assert!(r.check.contains("(37)"), "{}", r.check);
        assert_eq!(r.basis, "C24 η_w 0.6 (moisture class 3 assumed)");
        assert_eq!(r.not_safe, None);
        let mut dry = wood();
        dry.strength_class = Some(" c24".into());
        dry.moisture_class = Some(1);
        let r = check_pole("sia265-2012", &dry, &cases, "").unwrap();
        assert_eq!(r[0].basis, "C24 η_w 1");
        assert!((r[0].usage / want - 0.6).abs() < 1e-9);
    }

    /// A pole in net uplift: the tension counted by (21); of C16, not
    /// admitted in tension, said as not on the safe side in that case only.
    #[test]
    fn a_wood_pole_in_net_uplift() {
        let mut up = case([50e3, 25e3, 0.0], 1.0);
        for f in &mut up.forces {
            f.axial = -f.axial;
        }
        let cases = [case([50e3, 25e3, 0.0], 1.0), up];
        let r = check_pole("sia265-2012", &wood(), &cases, "").unwrap();
        let a = std::f64::consts::PI * 0.3f64.powi(2) / 4.0;
        let w = std::f64::consts::PI * 0.3f64.powi(3) / 32.0;
        let want = 20e3 / a / (8e6 * 0.6) + 50e3 / w / (14e6 * 0.6);
        assert!((r[1].usage - want).abs() < 1e-9, "{} {want}", r[1].usage);
        assert!(r[1].check.contains("(21)"), "{}", r[1].check);
        assert_eq!(r[1].not_safe, None);
        let mut soft = wood();
        soft.strength_class = Some("C16".into());
        let r = check_pole("sia265-2012", &soft, &cases, "").unwrap();
        assert_eq!(r[0].not_safe, None);
        let said = r[1].not_safe.as_deref().unwrap();
        assert!(
            said.contains("C16") && said.contains("C24 or higher"),
            "{said}"
        );
    }

    /// The largest usage over the sections, the lowest of equal ones, per
    /// case with its strength factor; bit for bit the usage's own.
    #[test]
    fn the_governing_section_of_each_case() {
        let cases = [case([10e3, 30e3, 0.0], 1.0), case([20e3, 20e3, 20e3], 0.8)];
        for (method, pole) in [("sia265-2012", wood()), ("sia263-2013", steel())] {
            let r = check_pole(method, &pole, &cases, "").unwrap();
            assert_eq!((r[0].section, r[1].section), (1, 0), "{method}");
            assert_eq!(r[0].capacity, r[1].capacity);
        }
        let r = check_pole("sia263-2013", &steel(), &cases, "").unwrap();
        let s = Shaft {
            sides: None,
            d: 0.4,
            t: 0.010,
            bend_radius: None,
        };
        let (u, words) = shaft::shaft_usage(&s, 20e3, 20e3, 5e3, 0.0, 355e6, 0.8);
        assert_eq!((r[1].usage, &r[1].check), (u, &words));
    }

    /// A steel shaft by SIA 263: its buckling as a member said as not
    /// checked; γ_M1 of the parameter file taken and said, the standard's
    /// value in a file the same as no file.
    #[test]
    fn steel_by_sia263_with_its_gamma_m1() {
        let cases = [case([50e3, 25e3, 0.0], 1.0)];
        let check =
            |file: &str| check_pole("sia263-2013", &steel(), &cases, file).map(|mut r| r.remove(0));
        let plain = check("").unwrap();
        assert_eq!(plain.basis, "");
        assert_eq!(
            plain.not_safe.as_deref(),
            Some("the pole's buckling as a member not checked (SIA 263 4.5.1)")
        );
        assert_eq!(check(params::TEMPLATE), Ok(plain.clone()));
        let r = check("[resistance]\ngamma_m1 = 1.1\n").unwrap();
        assert!((r.usage / plain.usage - 1.1 / 1.05).abs() < 1e-12);
        assert_eq!(r.capacity, plain.capacity);
        assert_eq!(
            r.basis,
            "γ_M1 1.1 (from the parameter file; the standard's 1.05)"
        );
        // A wood pole's design values hold their own factor.
        let w = |file: &str| check_pole("sia265-2012", &wood(), &cases, file);
        assert_eq!(w("[resistance]\ngamma_m1 = 1.1\n"), w(""));
        assert!(w("[resistance]\ngama_m1 = 1.1\n").is_err());
        // The next call's parameters are its own.
        assert_eq!(check(""), Ok(plain));
    }

    /// Data missing or not the method's: an error that says which.
    #[test]
    fn errors_never_a_guess() {
        let cases = [case([10e3, 5e3, 0.0], 1.0)];
        let refused = |method: &str, mut pole: Pole, change: &dyn Fn(&mut Pole)| {
            change(&mut pole);
            check_pole(method, &pole, &cases, "").unwrap_err()
        };
        let e = refused("sia265-2012", wood(), &|p| {
            p.strength_class = Some("C99".into());
        });
        assert!(
            e.contains("\"C99\"") && e.contains("C16, C24, C30, D30"),
            "{e}"
        );
        let e = refused("sia265-2012", wood(), &|p| p.strength_class = None);
        assert!(e.contains("no strength class"), "{e}");
        let e = refused("sia265-2012", wood(), &|p| p.moisture_class = Some(4));
        assert!(e.contains("moisture class 4"), "{e}");
        let e = refused("sia265-2012", wood(), &|p| p.sections[1].wall = Some(0.05));
        assert!(e.contains("hollow at 5.0 m"), "{e}");
        let e = refused("sia263-2013", steel(), &|p| p.yield_strength = None);
        assert!(e.contains("no yield strength"), "{e}");
        let e = refused("sia263-2013", steel(), &|p| p.sections[0].wall = None);
        assert!(e.contains("solid at 0.0 m"), "{e}");
        let e = refused("sia261-2014", steel(), &|_| ());
        assert!(e.contains("sia263-2013, sia265-2012"), "{e}");
    }
}
