// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What both codes' pole checks share (the interface `pole-check`,
//! 2026-12-22, O4 stage 3): the records OpenOHL sends, a hollow shaft's
//! section ([`Shaft`], moved from the core's `ohl_structures_fe::asce48`
//! with the same order of operations) and the governing section of each
//! load case ([`check_cases`], the core's `check_pole_first`).

use crate::check::usage_order;

/// The shaft at one height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    /// Height above the ground line, m.
    pub height: f64,
    /// Outside diameter there, m (a polygon's: across flats).
    pub diameter: f64,
    /// Wall thickness, m (none: solid).
    pub wall: Option<f64>,
}

/// A pole to check.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pole {
    /// Its id, for messages.
    pub id: String,
    /// Height above the ground line, m.
    pub height: f64,
    /// Outside diameter at half that height, m.
    pub mid_diameter: f64,
    /// Sides of a polygonal shaft (none: round).
    pub sides: Option<u32>,
    /// A polygon's inside bend radius, m (none: not given).
    pub bend_radius: Option<f64>,
    /// Yield strength, Pa (steel).
    pub yield_strength: Option<f64>,
    /// Strength class as the file writes it (wood).
    pub strength_class: Option<String>,
    /// Moisture class (none: not given).
    pub moisture_class: Option<u8>,
    /// The sections checked, from the ground line up.
    pub sections: Vec<Section>,
}

/// The factored forces at one section.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Forces {
    /// Axial force, compression positive, N.
    pub axial: f64,
    /// Bending moment, amplified, N·m.
    pub moment: f64,
    /// Shear, N.
    pub shear: f64,
    /// Torsion, N·m.
    pub torsion: f64,
}

/// One load case.
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    /// Its name, for messages.
    pub name: String,
    /// The strength factor the capacities are multiplied by.
    pub strength: f64,
    /// The forces, one entry per section of the pole, in its order.
    pub forces: Vec<Forces>,
}

/// The governing section of one load case.
#[derive(Debug, Clone, PartialEq)]
pub struct PoleResult {
    /// Its index in the pole's sections.
    pub section: usize,
    /// Share of the capacity used (1 = 100 %; infinite: not allowed).
    pub usage: f64,
    /// The bending moment capacity there, before the strength factor, N·m.
    pub capacity: f64,
    /// What governs, in words with the clause.
    pub check: String,
    /// What else was taken for the pole, in words ("" nothing).
    pub basis: String,
    /// What the code asks that is not checked, so that the usage can be too
    /// low (none: nothing).
    pub not_safe: Option<String>,
}

/// A cross-section of a hollow shaft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shaft {
    /// Sides of a regular polygon (none: round).
    pub sides: Option<u32>,
    /// Outside diameter (across flats for a polygon), m.
    pub d: f64,
    /// Wall, m.
    pub t: f64,
    /// Inside bend radius, m (none: not known — sharp corners, the flats
    /// at their widest, on the safe side; above 4t taken as 4t).
    pub bend_radius: Option<f64>,
}

impl Shaft {
    fn solid(&self, d: f64) -> (f64, f64) {
        match self.sides {
            Some(n) => {
                let (r, tan) = (d / 2.0, (std::f64::consts::PI / f64::from(n)).tan());
                let a = f64::from(n) * r * r * tan;
                (a, a * r * r * (3.0 + tan * tan) / 12.0)
            }
            None => (
                std::f64::consts::PI / 4.0 * d * d,
                std::f64::consts::PI / 64.0 * d.powi(4),
            ),
        }
    }

    /// Area, m², and second moment, m⁴ (a regular polygon's is the same
    /// about every axis).
    pub fn area_inertia(&self) -> (f64, f64) {
        let (ao, io) = self.solid(self.d);
        let (ai, ii) = self.solid(self.d - 2.0 * self.t);
        (ao - ai, io - ii)
    }

    /// The farthest fibre from the axis, m (a polygon's corner).
    pub fn reach(&self) -> f64 {
        match self.sides {
            Some(n) => self.d / 2.0 / (std::f64::consts::PI / f64::from(n)).cos(),
            None => self.d / 2.0,
        }
    }

    /// The area inside the wall's midline, m² (Bredt's torsion).
    pub fn enclosed(&self) -> f64 {
        let dm = self.d - self.t;
        match self.sides {
            Some(n) => {
                f64::from(n) * (dm / 2.0).powi(2) * (std::f64::consts::PI / f64::from(n)).tan()
            }
            None => std::f64::consts::PI / 4.0 * dm * dm,
        }
    }

    /// The bending moment at first yield `fy` (Pa), N·m: the capacity a
    /// steel pole's result shows, before the strength factor.
    pub fn yield_moment(&self, fy: f64) -> f64 {
        let (_, i) = self.area_inertia();
        fy * i / self.reach()
    }
}

/// The yield strength and the hollow sections of a steel pole for the
/// method `title`. Err: the yield strength is missing, a section is solid
/// or its wall or diameter is not one of a tube — never a value taken in
/// their place.
pub fn shafts(pole: &Pole, title: &str) -> Result<(f64, Vec<Shaft>), String> {
    let id = &pole.id;
    let fy = pole.yield_strength.ok_or_else(|| {
        format!("pole {id}: no yield strength: {title} checks a steel shaft with one")
    })?;
    if !(fy.is_finite() && fy > 0.0) {
        return Err(format!(
            "pole {id}: yield strength {fy} Pa: a finite number above 0 needed"
        ));
    }
    if let Some(n) = pole.sides.filter(|n| *n < 3) {
        return Err(format!("pole {id}: a polygon of {n} sides: 3 or more"));
    }
    if let Some(r) = pole.bend_radius.filter(|r| r.is_nan() || *r < 0.0) {
        return Err(format!("pole {id}: a bend radius of {r} m: 0 or more"));
    }
    let shafts = pole
        .sections
        .iter()
        .map(|s| {
            let t = s.wall.ok_or_else(|| {
                format!(
                    "pole {id}: solid at {:.1} m: {title} checks hollow steel shafts",
                    s.height
                )
            })?;
            if !(t > 0.0 && 2.0 * t < s.diameter && s.diameter.is_finite()) {
                return Err(format!(
                    "pole {id}: at {:.1} m a wall of {t} m in a diameter of {} m: above 0 and \
                     below half the diameter",
                    s.height, s.diameter
                ));
            }
            Ok(Shaft {
                sides: pole.sides,
                d: s.diameter,
                t,
                bend_radius: pole.bend_radius,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok((fy, shafts))
}

/// The governing section of each case: `usage` gives, for a section's
/// index, its forces and the case's strength factor, the usage, the
/// bending moment capacity before the strength factor and what governs.
/// The largest usage by [`usage_order`] (one that is not a number is the
/// worst), the first of equal ones from the ground line up; `basis` and
/// `not_safe` go with every result. Err: no sections, a case without one
/// entry of forces per section, a strength factor not above 0, an axial
/// force that is not a finite number (it is split by its sign, which would
/// drop it; any other force that is not one gives a usage that is not one,
/// the worst).
pub fn check_cases(
    pole: &Pole,
    cases: &[Case],
    basis: &str,
    not_safe: Option<&str>,
    usage: impl Fn(usize, &Forces, f64) -> (f64, f64, String),
) -> Result<Vec<PoleResult>, String> {
    let id = &pole.id;
    if pole.sections.is_empty() {
        return Err(format!("pole {id}: no sections to check"));
    }
    cases
        .iter()
        .map(|case| {
            let name = &case.name;
            if case.forces.len() != pole.sections.len() {
                return Err(format!(
                    "pole {id}, case {name}: forces at {} sections of {}",
                    case.forces.len(),
                    pole.sections.len()
                ));
            }
            if !(case.strength.is_finite() && case.strength > 0.0) {
                return Err(format!(
                    "pole {id}, case {name}: strength factor {}: a finite number above 0 needed",
                    case.strength
                ));
            }
            let mut worst: Option<PoleResult> = None;
            for (section, (f, s)) in case.forces.iter().zip(&pole.sections).enumerate() {
                if !f.axial.is_finite() {
                    return Err(format!(
                        "pole {id}, case {name}: the axial force at {:.1} m is not a finite number",
                        s.height
                    ));
                }
                let (u, capacity, check) = usage(section, f, case.strength);
                if worst
                    .as_ref()
                    .is_none_or(|w| usage_order(u, w.usage).is_gt())
                {
                    worst = Some(PoleResult {
                        section,
                        usage: u,
                        capacity,
                        check,
                        basis: basis.to_owned(),
                        not_safe: not_safe.map(str::to_owned),
                    });
                }
            }
            worst.ok_or_else(|| format!("pole {id}, case {name}: no section checked"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pole(sections: usize) -> Pole {
        Pole {
            id: "P".into(),
            height: 10.0,
            mid_diameter: 0.4,
            yield_strength: Some(355e6),
            sections: (0..sections)
                .map(|k| Section {
                    height: k as f64,
                    diameter: 0.4,
                    wall: Some(0.01),
                })
                .collect(),
            ..Pole::default()
        }
    }

    fn case(moments: &[f64]) -> Case {
        Case {
            name: "wind".into(),
            strength: 1.0,
            forces: moments
                .iter()
                .map(|m| Forces {
                    moment: *m,
                    ..Forces::default()
                })
                .collect(),
        }
    }

    /// The largest usage governs, the lowest of equal ones, a usage that
    /// is not a number (whatever its sign) before an infinite one.
    #[test]
    fn the_governing_section() {
        let at = |moments: &[f64]| {
            check_cases(
                &pole(moments.len()),
                &[case(moments)],
                "basis",
                Some("left out"),
                |k, f, _| (f.moment, k as f64, format!("section {k}")),
            )
            .unwrap()
            .remove(0)
        };
        let r = at(&[0.2, 0.7, 0.3]);
        assert_eq!((r.section, r.usage, r.capacity), (1, 0.7, 1.0));
        assert_eq!(r.check, "section 1");
        assert_eq!(r.basis, "basis");
        assert_eq!(r.not_safe.as_deref(), Some("left out"));
        assert_eq!(at(&[0.5, 0.7, 0.7]).section, 1);
        assert_eq!(at(&[0.0, 0.0]).section, 0);
        assert_eq!(at(&[0.5, f64::INFINITY, f64::INFINITY]).section, 1);
        let r = at(&[0.5, f64::INFINITY, -f64::NAN, f64::NAN]);
        assert!(r.section == 2 && r.usage.is_nan());
    }

    /// One result per case, in order; what is sent wrong is an error.
    #[test]
    fn cases_and_their_errors() {
        let check = |p: &Pole, c: &[Case]| {
            check_cases(p, c, "", None, |_, f, s| (f.moment / s, 1.0, String::new()))
        };
        let mut half = case(&[1.0, 0.5]);
        half.strength = 0.5;
        let r = check(&pole(2), &[case(&[0.1, 0.2]), half.clone()]).unwrap();
        assert_eq!((r[0].section, r[0].usage), (1, 0.2));
        assert_eq!((r[1].section, r[1].usage), (0, 2.0));
        assert_eq!(check(&pole(2), &[]), Ok(Vec::new()));
        assert!(check(&pole(0), &[case(&[])]).is_err());
        let e = check(&pole(3), &[case(&[0.1, 0.2])]).unwrap_err();
        assert!(e.contains("pole P, case wind"), "{e}");
        half.strength = 0.0;
        assert!(check(&pole(2), &[half]).is_err());
        let mut bad = case(&[0.1, 0.2]);
        bad.forces[1].axial = f64::NAN;
        let e = check(&pole(2), &[bad]).unwrap_err();
        assert!(e.contains("axial force at 1.0 m"), "{e}");
    }

    /// A steel pole's data missing or not a tube's: an error, never a
    /// value in its place.
    #[test]
    fn shafts_or_an_error() {
        let p = pole(2);
        let (fy, s) = shafts(&p, "CODE").unwrap();
        assert_eq!((fy, s.len(), s[0].d, s[0].t), (355e6, 2, 0.4, 0.01));
        let refused = |change: &dyn Fn(&mut Pole)| {
            let mut p = p.clone();
            change(&mut p);
            shafts(&p, "CODE").unwrap_err()
        };
        assert!(refused(&|p| p.yield_strength = None).contains("no yield strength"));
        assert!(refused(&|p| p.yield_strength = Some(0.0)).contains("above 0"));
        assert!(refused(&|p| p.sections[1].wall = None).contains("solid at 1.0 m"));
        assert!(refused(&|p| p.sections[0].wall = Some(0.2)).contains("half the diameter"));
        assert!(refused(&|p| p.sides = Some(2)).contains("2 sides"));
        // (Taken as the largest one, the flats at their shortest, before
        // 2026-12-26.)
        assert!(refused(&|p| p.bend_radius = Some(f64::NAN)).contains("bend radius"));
    }

    /// A round tube's area, second moment, enclosed area and yield moment
    /// by hand; a polygon's reach is its corner.
    #[test]
    fn a_tube_by_hand() {
        let pi = std::f64::consts::PI;
        let s = Shaft {
            sides: None,
            d: 0.4,
            t: 0.01,
            bend_radius: None,
        };
        let (a, i) = s.area_inertia();
        assert!((a - pi * 0.39 * 0.01).abs() < 1e-12);
        assert!((i - pi / 64.0 * (0.4f64.powi(4) - 0.38f64.powi(4))).abs() < 1e-15);
        assert!((s.enclosed() - pi / 4.0 * 0.39 * 0.39).abs() < 1e-12);
        assert!((s.yield_moment(355e6) - 355e6 * i / 0.2).abs() < 1e-6);
        let square = Shaft {
            sides: Some(4),
            ..s
        };
        assert!((square.reach() - 0.2 * 2f64.sqrt()).abs() < 1e-12);
        assert!((square.area_inertia().0 - (0.16 - 0.38 * 0.38)).abs() < 1e-12);
    }
}
