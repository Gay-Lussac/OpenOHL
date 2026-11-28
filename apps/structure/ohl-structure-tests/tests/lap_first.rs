// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A lapped one-bolt end checked by hand** (O44 L34, lap first), end to
//! end through the link as OHL-Structure runs it, on an invented joint.
//!
//! The joint: a 100 × 10 leg angle (root radius 12 mm) running on through
//! N2, vertical; a 45 × 5 bracing angle D1 with one M16 bolt (its member's
//! design data: no end, edge distance or gauge given, so the layout's
//! defaults: end distance 1.5 d = 24 mm, the bolt on the middle of its
//! leg) arriving in the leg's face from 4 m to the side and 5 m below, on
//! the side of the flange's heel.
//!
//! By hand (mm; across the flange from its heel):
//!
//! - the angle between D1 and the leg: tan θ = 4 / 5, sin θ = 4 / √41 =
//!   0.6247;
//! - the leg's centroid line (where the work point lies): c = 28.43 from
//!   the heel (a 100 × 10 angle with a 12 mm root fillet and square toes,
//!   as the section library works it out; read below, not typed);
//! - the band a bolt may lie in: from t + r + r_nut = 10 + 12 +
//!   1.5 · 16 / √3 = 35.86 (the nut's corners clear of the root fillet) to
//!   b − e_edge, e_edge the edge distance the layout takes in the leg's
//!   flange: the default 1.5 d = 24.0 where no capacity method answers
//!   (the band to 76.0, its middle 55.93), or the method's own without
//!   forces where its plugin is built (ASCE 10-97 4.5.3 with the bolt's
//!   capacity: 26.07 here — the band to 73.93, its middle 54.89);
//! - with its steel stopped at the work point D1's bolt would lie at
//!   c − 24 · sin θ = 28.43 − 14.99 = 13.44: on the fillet, not on the
//!   flange (before L34: a plate);
//! - lapped, its steel runs past the work point by x along its own line,
//!   the bolt then at c + (x − 24) · sin θ; the middle of the band asks
//!   x = 24 + (55.93 − 28.43) / 0.6247 = 68.0 (edge 24.0) or
//!   x = 24 + (54.89 − 28.43) / 0.6247 = 66.4 (edge 26.07), to the
//!   millimetre the layout steps in: 68 or 66;
//! - the steel's end then lies at most c + x · sin θ + 32.1 · cos θ =
//!   28.43 + 42.5 + 25.1 = 96.0 from the heel (32.1: the leg's edge
//!   farthest across from D1's gauge line): on the flange, short of its
//!   toe (100);
//! - **eccentricity**: the end is slid along its own line, which still
//!   passes through the work point — its sideways shift is 0; its bolt
//!   lies (x − 24) = 44 (or 42) from the work point along that line,
//!   27.5 (or 26.2) across the flange from the leg's centroid line;
//! - **shear planes**: one bolt through two plies (D1's 5 mm leg and the
//!   leg's 10 mm flange): one shear plane, a grip of 15 mm.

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
id = "LAP"
name = "a lapped one-bolt end"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "1 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "1 m", "5 m"]

[[node]]
id = "N3"
point = ["0 m", "1 m", "10 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["-4 m", "1 m", "0 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-100x10"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "EA-100x10"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-45x5"
design = { class = "bracing", bolts = { diameter = "16 mm", count = 1 } }

[[connection]]
member = "L1"
joint = "N2"
kind = "continuous"
onto = "L2"
"#;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[test]
fn a_lapped_one_bolt_end_lies_where_the_hand_calculation_puts_it() {
    let example = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../libraries/sections/example-sections.ohlsec"),
    )
    .unwrap();
    let lib = ohl_structure_link::SectionLibrary::parse(&format!("{example}{SECTIONS}")).unwrap();
    let bolts = Default::default();
    let s = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    let ask = RunAsk {
        library: &lib,
        bolts: &bolts,
        settings: &s,
        preset_fields: BTreeMap::new(),
        joints: None,
        replace_hand: false,
    };
    let r = lay_out(JOINT, &ask).unwrap();
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(o.whole(), "{:?}", o.hand);
    let e = o.plan.ends.iter().find(|e| e.member == "D1").unwrap();
    assert!(e.lapped && matches!(e.onto, Onto::Member(_)), "{e:?}");
    assert_eq!(e.shift, Some(0.0), "slid along its own line only");
    assert!(o.plan.plates.is_empty());

    // By hand.
    let sin = 4.0 / 41f64.sqrt();
    let cos = 5.0 / 41f64.sqrt();
    let d = 0.016;
    let (b, t, root) = (0.100, 0.010, 0.012);
    let lo = t + root + 1.5 * d / 3f64.sqrt();
    assert!((lo - 0.03586).abs() < 1e-5);

    // As written.
    let t1 = StructureType::parse(Path::new("lap.ohls"), &r.text).unwrap();
    assert!(r.text.contains("version = 32"));
    let cut = t1.connection("D1", "N2").unwrap().cut.unwrap().si();
    let details = joint_details(&r.text, &lib, &bolts).unwrap();
    let j = details.joint("N2").unwrap();
    assert!(j.clashes.is_empty(), "{:?}", j.clashes);
    let a = j.arrivals.iter().find(|a| a.member == "D1").unwrap();
    let host = match &e.onto {
        Onto::Member(h) => j.arrivals.iter().find(|x| &x.member == h).unwrap(),
        Onto::Plate(_) => unreachable!(),
    };
    assert_eq!(a.bolt_points.len(), 1);
    let q = sub(a.bolt_points[0], j.position);
    // Across the flange from the leg's centroid line (the work point lies
    // on it): the leg is vertical, so across is the horizontal in the face
    // (x), towards the side D1 does not come from.
    let across = [1.0, 0.0, 0.0];
    let from_centroid = dot(q, across);
    // Along D1's own line from the work point (D1 leaves towards N4).
    let along = dot(q, a.direction);
    // Slid along its own line: the bolt lies on the line through the work
    // point — no sideways offset in the face.
    let side = [a.direction[2], 0.0, -a.direction[0]];
    assert!(
        dot(q, side).abs() < 1e-6,
        "off its line by {}",
        dot(q, side)
    );
    // The steel past the work point by x = −cut; the bolt 24 mm (1.5 d)
    // from the steel's end, so (x − 24) past the work point.
    let x = -cut;
    assert!(x > 0.0);
    assert!((along + (x - 1.5 * d)).abs() < 1e-6, "{along} {x}");
    // Across the flange: (x − 24) · sin θ from the centroid line.
    assert!((from_centroid - (x - 1.5 * d) * sin).abs() < 1e-6);
    // The leg's centroid line from its heel: the section's own value.
    let centroid = host
        .profile
        .as_ref()
        .and_then(|p| p.angle)
        .map(|g| g.heel[0].abs())
        .unwrap();
    assert!((centroid - 0.02843).abs() < 1e-5, "{centroid}");
    // The hand calculation's x for the middle of the band, with the edge
    // distance the layout took: the default, or the capacity method's.
    let by_hand = |edge: f64| {
        let mid = (lo + b - edge) / 2.0;
        (1.5 * d + (mid - centroid) / sin, mid)
    };
    let (x_default, mid_default) = by_hand(1.5 * d);
    let (x_method, mid_method) = by_hand(0.0260675);
    assert!((x_default - 0.0680).abs() < 1e-4 && (mid_default - 0.05593).abs() < 1e-5);
    assert!((x_method - 0.0664).abs() < 1e-4 && (mid_method - 0.05489).abs() < 1e-5);
    assert!(
        (x - 0.068).abs() < 1e-9 || (x - 0.066).abs() < 1e-9,
        "{x}: neither hand value to the millimetre"
    );
    let (x_hand, mid) = if (x - 0.068).abs() < 1e-9 {
        (x_default, mid_default)
    } else {
        (x_method, mid_method)
    };
    // The bolt at the middle of the band, to the cut's millimetre (a
    // millimetre along is sin θ across).
    assert!((x - x_hand).abs() <= 0.5e-3 + 1e-9, "{x} {x_hand}");
    assert!((centroid + from_centroid - mid).abs() <= 0.5e-3 * sin + 1e-9);
    assert!(centroid + from_centroid >= lo && centroid + from_centroid <= b - 1.5 * d);
    // The steel's end short of the flange's toe.
    assert!(centroid + x * sin + 0.0321 * cos < b);
    // One bolt through two plies: one shear plane, the grip its leg and
    // the flange.
    assert_eq!(a.planes.0.value, Some(1), "{:?}", a.planes);
    assert!(
        (a.grip[0] - 0.005).abs() < 1e-9 && (a.grip[1] - 0.010).abs() < 1e-9,
        "{:?}",
        a.grip
    );
}
