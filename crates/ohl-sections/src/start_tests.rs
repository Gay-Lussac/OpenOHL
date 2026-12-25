// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The cross-section libraries to start with (`libraries/start/sections`):
//! they load, the values given agree with an own calculation from the
//! dimensions, no steel is used thicker than it is given for.

use std::path::{Path, PathBuf};

use super::*;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/start/sections")
}

/// An angle's area and second moments (about the horizontal, the vertical,
/// the major and the minor axis, through the centroid) from its outline
/// with the root radius `r` and the toe radius `e` at both legs' ends: the
/// arcs as many short lines, the integrals by Green's theorem.
fn angle(h: f64, b: f64, t: f64, r: f64, e: f64) -> [f64; 5] {
    const STEPS: usize = 2000;
    let mut p: Vec<[f64; 2]> = vec![[0.0, 0.0], [b, 0.0]];
    let mut arc = |centre: [f64; 2], radius: f64, from: f64, to: f64| {
        for k in 0..=STEPS {
            let a = (from + (to - from) * k as f64 / STEPS as f64).to_radians();
            p.push([centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]);
        }
    };
    arc([b - e, t - e], e, 0.0, 90.0);
    arc([t + r, t + r], r, 270.0, 180.0);
    arc([t - e, h - e], e, 0.0, 90.0);
    p.push([0.0, h]);
    let (mut a, mut sy, mut sz, mut iy, mut iz, mut iyz) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (k, p0) in p.iter().enumerate() {
        let ([y0, z0], [y1, z1]) = (*p0, p[(k + 1) % p.len()]);
        let c = y0 * z1 - y1 * z0;
        a += c / 2.0;
        sy += c * (y0 + y1) / 6.0;
        sz += c * (z0 + z1) / 6.0;
        iy += c * (z0 * z0 + z0 * z1 + z1 * z1) / 12.0;
        iz += c * (y0 * y0 + y0 * y1 + y1 * y1) / 12.0;
        iyz += c * (y0 * z1 + 2.0 * y0 * z0 + 2.0 * y1 * z1 + y1 * z0) / 24.0;
    }
    let (y, z) = (sy / a, sz / a);
    let (iy, iz, iyz) = (iy - a * z * z, iz - a * y * y, iyz - a * y * z);
    let (mean, half) = ((iy + iz) / 2.0, ((iy - iz) / 2.0).hypot(iyz));
    [a, iy, iz, mean + half, mean - half]
}

/// (The own calculation: a right angle of two plates without radii.)
#[test]
fn the_outline_of_sharp_plates_is_exact() {
    let [a, iy, iz, iu, iv] = angle(0.1, 0.1, 0.01, 0.0, 0.0);
    let near = |x: f64, y: f64| (x / y - 1.0).abs() < 1e-9;
    assert!(near(a, 0.0019) && near(iy, iz) && near(iu + iv, iy + iz));
    // Two squares, the smaller taken out of the larger, about their diagonal.
    assert!(near(iu, (0.1f64.powi(4) - 0.09f64.powi(4)) / 12.0));
}

/// Every file loads, all of them together, and says whose it is.
#[test]
fn the_libraries_to_start_with_load() {
    let lib = SectionLibrary::load(&folder()).unwrap();
    assert_eq!(
        (lib.sections.len(), lib.materials.len()),
        (55 + 37 + 23 + 198, 8)
    );
    assert!(lib.missing_materials().is_empty());
    let files = ohl_core::files::files_with_extension(&folder(), SECTION_FILE_EXTENSION);
    assert_eq!(files.len(), 5);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let head: String = text.lines().take_while(|l| l.starts_with('#')).collect();
        for word in [
            "Copyright",
            "licence",
            "supplier",
            "libraries/start/licences",
        ] {
            assert!(
                head.contains(word) || word == "Copyright" && head.contains('©'),
                "{}: {word}",
                f.display()
            );
        }
    }
}

/// The values given of the angles: those of their outline with the toe
/// radii, at most 0.2 % below, never above.
#[test]
fn the_angles_values_are_those_of_their_outline() {
    let lib = SectionLibrary::load(&folder()).unwrap();
    let mut angles = 0;
    for s in &lib.sections {
        let (h, b, t, r) = match s.shape {
            Shape::EqualAngle { h, t, r } => (h, h, t, r),
            Shape::UnequalAngle { h, b, t, r } => (h, b, t, r),
            _ => continue,
        };
        angles += 1;
        let toe = s.description.split("toe radius ").nth(1);
        let toe = toe
            .and_then(|w| w.strip_suffix(" mm"))
            .unwrap_or_else(|| panic!("{}", s.id));
        let toe = toe.parse::<f64>().unwrap() / 1000.0;
        assert!((toe - r / 2.0).abs() < 1e-9, "{}", s.id);
        let own = angle(h, b, t, r, toe);
        let p = s.properties();
        let given = [p.area, p.iy, p.iz, p.iu, p.iv];
        for (what, (g, o)) in ["A", "Iy", "Iz", "Iu", "Iv"]
            .iter()
            .zip(given.iter().zip(own))
        {
            let off = g / o - 1.0;
            assert!(off <= 1e-7 && off > -0.002, "{} {what}: {g} for {o}", s.id);
        }
        // The outline the program draws, without toe radii, has more.
        let mut drawn = s.clone();
        drawn.given = Default::default();
        assert!(drawn.properties().area > p.area, "{}", s.id);
    }
    assert_eq!(angles, 92);
}

/// No cross-section is given a steel for thinner material, and the steel
/// for the thicker is never the stronger.
#[test]
fn a_steel_is_not_used_thicker_than_it_is_given_for() {
    let lib = SectionLibrary::load(&folder()).unwrap();
    for s in &lib.sections {
        let t = match s.shape {
            Shape::EqualAngle { t, .. }
            | Shape::UnequalAngle { t, .. }
            | Shape::CircularHollow { t, .. } => t,
            Shape::Channel { tw, tf, .. } => tw.max(tf),
            _ => panic!("{}", s.id),
        };
        let m = lib.material_of(s).unwrap();
        let to = |id: &str| id.rsplit_once("-t").unwrap().1.parse::<f64>().unwrap() / 1000.0;
        assert!(t <= to(&m.id) + 1e-9, "{}: {}", s.id, m.id);
        assert!(m.id != "s355-t40" || t > 0.016, "{}", s.id);
    }
    for thin in lib.materials.iter().filter(|m| m.id.ends_with("-t16")) {
        let thick = lib.material(&thin.id.replace("-t16", "-t40")).unwrap();
        assert_eq!(thin.grade, thick.grade);
        assert!(thick.yield_strength < thin.yield_strength, "{}", thin.id);
        assert!(thick.ultimate <= thin.ultimate, "{}", thin.id);
        assert!(thin.description.contains("no code's factor"));
        assert!(thin.partial_factors.is_empty() && thick.partial_factors.is_empty());
    }
}
