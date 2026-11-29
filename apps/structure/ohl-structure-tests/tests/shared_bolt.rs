// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **One bolt through two light ends and the flange, checked by hand**
//! (O44 L34, the owner's answer 2), end to end through the link as
//! OHL-Structure runs it, on an invented joint.
//!
//! The joint: a 100 × 10 leg angle (root radius 12 mm) running on through
//! N2, vertical, its flange in the plane y = 0 (x across it); a 45 × 5
//! horizontal H1 along +x on the flange's outer face and a 45 × 5 diagonal
//! D1 on its inner face, leaving the joint along (0.6, 0, −0.8) — 36.87°
//! from the leg, 53.13° from H1; each with one M16 bolt (the layout's
//! defaults: end distance 1.5 d = 24 mm, the bolt on its leg's gauge
//! line).
//!
//! By hand (mm; z along the leg from the work point, x across the flange
//! from the leg's centroid line, where the work point lies):
//!
//! - **the common bolt** at G = (x, z). H1's line through G is moved
//!   sideways (along the leg) by s_H = |z|; D1's line through G, its
//!   direction u = (0.6, −0.8), by the distance of G from its line through
//!   the work point, s_D = |x · (−0.8) − z · 0.6| = |0.8 x + 0.6 z|. Both
//!   are the ends' `shift`s; with G below the work point (z < 0) on the
//!   toe's side (x > 0) the larger of the two is least where they are
//!   equal, s = x / 2 — the nearer G lies to the leg's centroid line, the
//!   smaller; how near is bounded by the flange's band (the nut clear of
//!   the root fillet: x ≥ 10 + 12 + 1.5 · 16 / √3 − 28.43 = 7.43) and by
//!   D1's steel on the inner face staying clear of the root fillet (its
//!   square end's corners), which is what decides here. The layout tries
//!   points on a 2 mm grid: the two shifts differ by less than 2 mm and
//!   neither passes the shift limit (30 mm);
//! - **the plies**: H1's leg 5, the flange 10, D1's leg 5 — a grip of
//!   20 mm, one bolt instead of two bolts and a 6 mm plate with two
//!   holding bolts;
//! - **the shear planes**: the bolt is sheared at H1's face of the flange
//!   by H1's force and at D1's face by D1's force — one plane for each
//!   end's own force (not two planes for either: the two planes carry
//!   different forces);
//! - **the flange's bearing** at the one hole: the vector sum of the two
//!   forces. With, say, H1 in tension 10 kN (along +x) and D1 in
//!   compression 10 kN (pushing along −u = (−0.6, +0.8)) the resultant is
//!   (10 − 6, 8) = (4, 8), 8.94 kN — less than either end's bearing would
//!   suggest added up (20 kN), more than one alone could hide: the joint
//!   checks' group of the bolts onto the leg sums the forces of one hole
//!   case by case (here it is checked that the group has one bolt
//!   carrying both ends);
//! - **the eccentricity**: each end's force passes the work point by its
//!   shift; 10 kN × 16 mm = 160 N m in the leg and in the member — read
//!   by the analysis as a rigid end offset at level 4 and with the
//!   estimated eccentricities at level 3, else NOT ON THE SAFE SIDE, said
//!   in each end's note.

use std::collections::BTreeMap;
use std::path::Path;

use ohl_structure_link::{BoltArea, LayoutSettings, Onto, RunAsk, joint_details, lay_out};
use ohl_structures::{LibraryItem, StructureType};

/// Added to the example section library (its materials).
const SECTIONS: &str = r#"
[[section]]
id = "EA-100x10"
name = "Equal angle 100 × 10 (invented)"
shape = "equal_angle"
h = "100 mm"
t = "10 mm"
r = "12 mm"

[[section]]
id = "EA-45x5"
name = "Equal angle 45 × 5 (invented)"
shape = "equal_angle"
h = "45 mm"
t = "5 mm"
r = "7 mm"
"#;

const JOINT: &str = r#"format = "ohl-structure"
version = 31
id = "SHARED"
name = "one bolt through two light ends"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "0 m", "3 m"]

[[node]]
id = "N3"
point = ["0 m", "0 m", "6 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["1.5 m", "0 m", "1 m"]
support = "fixed"

[[node]]
id = "N6"
point = ["1.5 m", "0 m", "3 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-100x10"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "EA-100x10"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-45x5"
orientation = "y+z-"
design = { class = "redundant", bolts = { diameter = "16 mm", count = 1 } }

[[member]]
id = "H1"
nodes = ["N2", "N6"]
section = "EA-45x5"
orientation = "y-z-"
design = { class = "redundant", bolts = { diameter = "16 mm", count = 1 } }

[[connection]]
member = "L1"
joint = "N2"
kind = "continuous"
onto = "L2"
"#;

#[test]
fn a_shared_bolt_lies_where_the_hand_calculation_puts_it() {
    let lib = ohl_structure_link::SectionLibrary::parse(&format!(
        "{}{SECTIONS}",
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../libraries/sections/example-sections.ohlsec"),
        )
        .unwrap()
    ))
    .unwrap();
    let bolts = Default::default();
    let settings = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        exact_plan: true,
        clash_tries: true,
        ..Default::default()
    };
    let r = lay_out(
        JOINT,
        &RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &settings,
            preset_fields: BTreeMap::new(),
            joints: Some(["N2".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap();
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(
        o.written && o.whole() && o.plates.is_empty(),
        "{:?}",
        o.hand
    );
    for e in &o.plan.ends {
        assert_eq!(e.onto, Onto::Member("L2".into()));
        assert!(e.shared.is_some(), "{e:?}");
    }
    let t = StructureType::parse(Path::new("s.ohls"), &r.text).unwrap();
    let shift = |m: &str| t.connection(m, "N2").unwrap().shift.unwrap().si().abs() * 1e3;
    let d = joint_details(&r.text, &lib, &bolts).unwrap();
    let j = d.joint("N2").unwrap();
    let a = |m: &str| j.arrivals.iter().find(|a| a.member == m).unwrap();
    let (h1, d1) = (a("H1"), a("D1"));
    // One place for the two bolts (across their axis), the flange between.
    let (ph, pd) = (h1.bolt_points[0], d1.bolt_points[0]);
    assert!((ph[0] - pd[0]).abs() < 2e-4 && (ph[2] - pd[2]).abs() < 2e-4);
    assert!(((ph[1] - pd[1]).abs() - 0.010).abs() < 1e-6, "the flange");
    // The common point G = (x, z) from the work point, mm.
    let (x, z) = (ph[0] * 1e3, (ph[2] - 3.0) * 1e3);
    assert!(x > 7.43 - 0.1 && z < 0.0, "on the band, below: {x} {z}");
    // The shifts by hand.
    let s_h = z.abs();
    let s_d = (0.8 * x + 0.6 * z).abs();
    assert!((shift("H1") - s_h).abs() < 0.15, "{} {s_h}", shift("H1"));
    assert!((shift("D1") - s_d).abs() < 0.15, "{} {s_d}", shift("D1"));
    // The larger of the two is least where they are alike (a 2 mm grid),
    // within the shift limit.
    assert!((s_h - s_d).abs() < 2.1, "{s_h} {s_d}");
    assert!(s_h.max(s_d) <= settings.shift_limit * 1e3 + 1e-6);
    // The plies: 5 + 10 + 5; one bolt drawn; one shear plane for each end.
    for e in [h1, d1] {
        assert!((e.grip[0] + e.grip[1] - 0.020).abs() < 1e-9, "{:?}", e.grip);
        assert_eq!(e.planes.0.value, Some(1), "{:?}", e.planes);
    }
    assert_eq!(
        h1.bolts_with_axes().count() + d1.bolts_with_axes().count(),
        1
    );
    assert!(j.clashes.is_empty());
    // The bearing's resultant of the example forces by hand (kN).
    let (fh, fd) = ([10.0, 0.0], [-6.0, 8.0]);
    let (fh, fd): ([f64; 2], [f64; 2]) = (fh, fd);
    let res = ((fh[0] + fd[0]).powi(2) + (fh[1] + fd[1]).powi(2)).sqrt();
    assert!((res - 8.944).abs() < 1e-3);
}
