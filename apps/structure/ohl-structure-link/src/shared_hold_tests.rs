// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One row of holding bolts through two plates and the flange between
//! them (O44 L34, the decision on open question 49): tests on an invented
//! joint.

use std::collections::BTreeMap;

use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};

use crate::joints_tests::{TOWER, library};
use crate::{ClashPart, PlatePart, PlateUsage, joint_details, plate_plans, plate_usage_cases};

/// A second diagonal D2 from the other side into N2 (D1 mirrored), its
/// angle turned `o`.
fn d2(o: &str) -> String {
    format!(
        "\n[[node]]\nid = \"N5\"\npoint = [\"-4 m\", \"1 m\", \"0 m\"]\nsupport = \"fixed\"\n\
         \n[[member]]\nid = \"D2\"\nnodes = [\"N5\", \"N2\"]\nsection = \"UA-83x52x6\"\n\
         orientation = \"{o}\"\n\
         design = {{ class = \"bracing\", bolts = {{ diameter = \"16 mm\", count = 1 }} }}\n"
    )
}

/// The leg running on through N2 (L1 into L2).
const LEG: &str = "\n[[connection]]\nmember = \"L1\"\njoint = \"N2\"\nkind = \"continuous\"\n\
     onto = \"L2\"\n";

/// Member `m` bolted onto plate `g` by two M16.
fn onto(m: &str, g: &str) -> String {
    format!(
        "\n[[connection]]\nmember = \"{m}\"\njoint = \"N2\"\nonto = \"{g}\"\nleg = \"short\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\", grade = \"8.8\" }}\n\
         gauges = [\"28 mm\"]\ngauge_lines = 1\npitch = \"50 mm\"\nend_distance = \"30 mm\"\n"
    )
}

/// Plate `id` (`t` mm thick) held by two M16 of its own onto L1, `at` mm
/// from the work point along it, 30 mm from the heel.
fn plate(id: &str, t: f64, at: [f64; 2]) -> String {
    format!(
        "\n[[plate]]\nid = \"{id}\"\njoint = \"N2\"\nthickness = \"{t} mm\"\n\
         \n[plate.leg_bolts]\nmember = \"L1\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\", grade = \"8.8\" }}\n\
         bolt_points = [[\"{} mm\", \"30 mm\"], [\"{} mm\", \"30 mm\"]]\n",
        at[0], at[1]
    )
}

/// D2's orientation that lays it on the flange's outer face.
const D2_OUT: &str = "x-y-";

/// The invented joint: D1 lies on the inner face of the leg's flange, on
/// plate G1 (10 mm) there; D2, turned the other way, on the outer face of
/// the same flange, on plate G2 (8 mm); each plate held by two bolts of
/// its own onto L1, G1's 60 mm either side of the work point, G2's at
/// `at2`.
fn two_plates(at2: [f64; 2]) -> String {
    two_plates_turned(at2, D2_OUT)
}

fn two_plates_turned(at2: [f64; 2], o: &str) -> String {
    format!(
        "{TOWER}{}{LEG}{}{}{}{}",
        d2(o),
        onto("D1", "G1"),
        plate("G1", 10.0, [-60.0, 60.0]),
        onto("D2", "G2"),
        plate("G2", 8.0, at2)
    )
}

fn built(name: &str) -> bool {
    let wasm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../plugins/codes/{name}/target/wasm32-wasip2/release/{name}.wasm"
    ));
    if wasm.is_file() {
        return true;
    }
    assert!(
        std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugins/codes/{name} not built"
    );
    eprintln!("skipping: plugins/codes/{name} not built");
    false
}

fn rows(text: &str, d1: f64, d2: f64) -> Vec<PlateUsage> {
    let forces: BTreeMap<String, f64> = [("D1", d1), ("D2", d2), ("L1", -100e3), ("L2", -90e3)]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
    let plans = plate_plans(text, &library(), &Default::default()).unwrap();
    plate_usage_cases(&plans, &[("one", 1.0, &forces)]).remove(0)
}

fn holding<'a>(r: &'a [PlateUsage], plate: &str) -> &'a PlateUsage {
    r.iter()
        .find(|x| x.plate == plate && matches!(&x.part, PlatePart::Holding(_)))
        .unwrap_or_else(|| panic!("{plate}: {r:?}"))
}

fn bearing(r: &[PlateUsage]) -> &PlateUsage {
    r.iter()
        .find(|x| x.part == PlatePart::Bearing && x.plate == "L1/L2")
        .unwrap_or_else(|| panic!("{r:?}"))
}

/// The two plates' own bolts at the same places: one row. The outer
/// plate (G2) draws it, its grip through the inner plate too (the flange
/// 7 mm and G1's 10 mm on the heads' side, its own 8 mm on the nuts');
/// the inner plate keeps its places and draws none; no clash of a holding
/// bolt with either plate.
#[test]
fn two_plates_on_the_two_faces_of_a_flange_share_one_row() {
    let d = joint_details(&two_plates([-60.0, 60.0]), &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let (g1, g2) = (
        j.plates.iter().find(|p| p.id == "G1").unwrap(),
        j.plates.iter().find(|p| p.id == "G2").unwrap(),
    );
    let (l1, l2) = (
        g1.leg_bolts.as_deref().unwrap(),
        g2.leg_bolts.as_deref().unwrap(),
    );
    let (s1, s2) = (l1.shares.as_ref().unwrap(), l2.shares.as_ref().unwrap());
    assert!(!s1.draws && s1.with == "G2" && !s1.stacked, "{s1:?}");
    assert!(s2.draws && s2.with == "G1" && !s2.stacked, "{s2:?}");
    assert!((l2.grip[0] - 0.017).abs() < 1e-9, "{:?}", l2.grip);
    assert!((l2.grip[1] - 0.008).abs() < 1e-9, "{:?}", l2.grip);
    assert!((l1.grip[0] - 0.007).abs() < 1e-9, "{:?}", l1.grip);
    assert_eq!(l2.bolts_with_axes().count(), 2);
    assert_eq!(l1.bolts_with_axes().count(), 0);
    assert_eq!(l1.bolt_points.len(), 2);
    for c in &j.clashes {
        let bolt = |p: &ClashPart| matches!(p, ClashPart::PlateBolt { .. });
        let plate = |p: &ClashPart| matches!(p, ClashPart::Plate(_));
        assert!(
            !(bolt(&c.a) && plate(&c.b) || bolt(&c.b) && plate(&c.a)),
            "{}",
            c.words()
        );
    }
    assert_eq!(crate::shared_hold::partner(&j.plates, "G1"), Some("G2"));
    assert_eq!(crate::shared_hold::partner(&j.plates, "G2"), Some("G1"));
}

/// Not at the same places (G2's 20 mm farther along the leg): two rows,
/// each plate its own.
#[test]
fn bolts_at_other_places_stay_two_rows() {
    let d = joint_details(&two_plates([-40.0, 80.0]), &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    for p in &j.plates {
        let l = p.leg_bolts.as_deref().unwrap();
        assert!(l.shares.is_none(), "{:?}", l.shares);
        assert_eq!(l.bolts_with_axes().count(), 2);
    }
}

/// The checks by hand. Each plate's holding bolts keep their own check —
/// one shear plane, the plate's own member's force: the rows are those of
/// the joint with that member loaded alone. The flange between them
/// bears both at the one hole: with D1 loaded alone the bearing row has
/// the force of G1's holding row, with D2 alone that of G2's; with both,
/// each bolt bears the **vector sum** of what it carries for each plate —
/// by hand, each plate's member's force shared equally by its two bolts
/// plus the moment of that force about the bolts' middle shared by their
/// lever arms (the group's elastic rule), added for the two plates.
#[test]
fn the_flange_bears_both_plates_forces_at_the_shared_row() {
    if !built("asce10") {
        return;
    }
    let text = two_plates([-60.0, 60.0]);
    let (f1, f2) = (40e3, 25e3);
    let both = rows(&text, f1, f2);
    let (only1, only2) = (rows(&text, f1, 0.0), rows(&text, 0.0, f2));
    // Each plate's own check, as alone.
    for (g, alone) in [("G1", &only1), ("G2", &only2)] {
        let (a, b) = (holding(&both, g), holding(alone, g));
        assert!((a.force - b.force).abs() < 1e-6, "{g}: {a:?} {b:?}");
        assert_eq!(a.usage, b.usage, "{g}");
    }
    assert!((bearing(&only1).force - holding(&only1, "G1").force).abs() < 1e-6);
    assert!((bearing(&only2).force - holding(&only2, "G2").force).abs() < 1e-6);
    let b = bearing(&both);
    assert!(
        b.notes
            .iter()
            .any(|n| n.contains("plates G1 and G2 share their holding bolts")),
        "{:?}",
        b.notes
    );
    // By hand, from the joint's geometry.
    let d = joint_details(&text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let l = j.plates[0].leg_bolts.as_deref().unwrap();
    let (p, n) = (&l.bolt_points, l.bolt_axis);
    let mid = scale(add(p[0], p[1]), 0.5);
    let r2: f64 = p.iter().map(|q| dot(sub(*q, mid), sub(*q, mid))).sum();
    let on_bolt = |m: &str, f: f64, q: [f64; 3]| {
        let a = j.arrivals.iter().find(|a| a.member == m).unwrap();
        let c = scale(
            a.bolt_points.iter().fold([0.0; 3], |s, x| add(s, *x)),
            1.0 / a.bolt_points.len() as f64,
        );
        // Tension pulls the plate along the member, away from the joint.
        let force = scale(a.direction, f);
        let moment = dot(cross(sub(c, mid), force), n);
        add(scale(force, 0.5), scale(cross(n, sub(q, mid)), moment / r2))
    };
    let alone1 = p
        .iter()
        .map(|q| norm(on_bolt("D1", f1, *q)))
        .fold(0.0, f64::max);
    assert!(
        (alone1 - holding(&only1, "G1").force).abs() < 1.0,
        "by hand {alone1}, the row {}",
        holding(&only1, "G1").force
    );
    let sum = p
        .iter()
        .map(|q| norm(add(on_bolt("D1", f1, *q), on_bolt("D2", f2, *q))))
        .fold(0.0, f64::max);
    assert!(
        (sum - b.force).abs() < 1.0,
        "by hand {sum}, the row {}",
        b.force
    );
    // Not the same as two bolts side by side each with its own plate's
    // force (what two rows in one place would have read).
    assert!(b.force > holding(&both, "G1").force.max(holding(&both, "G2").force) + 1.0);
}

/// (2026-12-04) The own bolts of a plate on the flange's **inner** face
/// are drawn where the plate lies. By hand, with G2's row (outer face,
/// 20 mm farther along the leg) as the reference: G1's bolts lie on the
/// inner face — one flange thickness (7 mm) on from the outer face —,
/// their axis out through the flange; each bolt's steel reaches from its
/// head on the outer face (0.65 × 16 = 10.4 mm beyond it) to the end of
/// its shank over the plate (7 + 10 mm of flange and plate, then nut and
/// shank end (0.8 + 0.3) × 16 = 17.6 mm: 34.6 mm from the outer face);
/// its hole in the flange is compared on the outer face. The plate's
/// outline lies on its face away from the flange (10 mm on from the
/// bolts' plane, where its member lies), its solid from there back to
/// the flange.
#[test]
fn the_own_bolts_of_a_plate_on_the_inner_face_are_drawn_where_it_lies() {
    let d = joint_details(&two_plates([-40.0, 80.0]), &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let (g1, g2) = (
        j.plates.iter().find(|p| p.id == "G1").unwrap(),
        j.plates.iter().find(|p| p.id == "G2").unwrap(),
    );
    let (l1, l2) = (
        g1.leg_bolts.as_deref().unwrap(),
        g2.leg_bolts.as_deref().unwrap(),
    );
    assert!(crate::joints::held_inner(l1) && !crate::joints::held_inner(l2));
    // Into the flange from its outer face: G2's bolts' axis.
    let into = l2.bolt_axis;
    assert!((dot(l1.bolt_axis, into) + 1.0).abs() < 1e-9);
    assert!((l1.grip[0] - 0.007).abs() < 1e-9 && (l1.grip[1] - 0.010).abs() < 1e-9);
    assert!((l2.grip[0] - 0.007).abs() < 1e-9 && (l2.grip[1] - 0.008).abs() < 1e-9);
    for (a, b) in l1.bolt_points.iter().zip(&l2.bolt_points) {
        let v = sub(*a, *b);
        assert!((dot(v, into) - 0.007).abs() < 1e-9, "{v:?}");
        // 20 mm apart along the leg, nothing across it.
        let in_plane = sub(v, scale(into, dot(v, into)));
        assert!((norm(in_plane) - 0.020).abs() < 1e-9, "{v:?}");
        let hole = crate::joints::held_hole(l1, *a);
        assert!(dot(sub(hole, *b), into).abs() < 1e-9);
        assert_eq!(crate::joints::held_hole(l2, *b), *b);
    }
    // G1 between the bolts' plane (the inner face) and its outline.
    let q = g1.outline[0];
    assert!((dot(sub(q, l1.bolt_points[0]), into) - 0.010).abs() < 1e-9);
    assert!(dot(g1.through.unwrap(), into) < -0.999);
    // Each bolt's steel, measured from the outer face inwards.
    let outer = crate::joints::held_hole(l1, l1.bolt_points[0]);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (at, axis, grip) in l1.bolts_with_axes() {
        for (face, _) in crate::bolt_faces(at, axis, 0.016, grip, [None; 3]) {
            for v in face {
                let h = dot(sub(v, outer), into);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
    }
    assert!((lo + 0.0104).abs() < 1e-9, "{lo}");
    assert!((hi - 0.0346).abs() < 1e-9, "{hi}");
}

/// (2026-12-04) The plate on the inner face alone: none of its own bolts
/// clashes with its plate, with the leg they pass through or with the
/// diagonal on the plate.
#[test]
fn the_own_bolts_of_a_plate_on_the_inner_face_clash_with_nothing() {
    let text = format!(
        "{TOWER}{LEG}{}{}",
        onto("D1", "G1"),
        plate("G1", 10.0, [-60.0, 60.0])
    );
    let d = joint_details(&text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let l = j.plates[0].leg_bolts.as_deref().unwrap();
    assert!(crate::joints::held_inner(l));
    assert_eq!(l.bolts_with_axes().count(), 2);
    for c in &j.clashes {
        let bolt = |p: &ClashPart| matches!(p, ClashPart::PlateBolt { .. });
        assert!(!bolt(&c.a) && !bolt(&c.b), "{}", c.words());
    }
}

/// (2026-12-04) A plate on the inner face with **no member's bolts on
/// it** (its members on plates bent from it or welded to it): its steel
/// lies from its outline back to the flange, as with a member on it —
/// its own bolts' axis points out through the flange, the plate's
/// thickness the other way. By hand: the plate of the test above with
/// its outline given as drawn there and the diagonal taken off it is
/// the same solid, its bolts the same.
#[test]
fn a_plate_on_the_inner_face_with_only_its_own_bolts_lies_as_with_a_member_on_it() {
    let with = format!(
        "{TOWER}{LEG}{}{}",
        onto("D1", "G1"),
        plate("G1", 10.0, [-60.0, 60.0])
    );
    let d = joint_details(&with, &library(), &Default::default()).unwrap();
    let g = &d.joint("N2").unwrap().plates[0];
    let l = g.leg_bolts.as_deref().unwrap();
    let outline: Vec<String> = g
        .outline
        .iter()
        .map(|q| format!("[\"{} m\", \"{} m\", \"{} m\"]", q[0], q[1], q[2]))
        .collect();
    let alone = format!(
        "{TOWER}{LEG}{}",
        plate("G1", 10.0, [-60.0, 60.0]).replace(
            "thickness = \"10 mm\"\n",
            &format!(
                "thickness = \"10 mm\"\noutline = [{}]\n",
                outline.join(", ")
            )
        )
    );
    let d2 = joint_details(&alone, &library(), &Default::default()).unwrap();
    let g2 = &d2.joint("N2").unwrap().plates[0];
    let l2 = g2.leg_bolts.as_deref().unwrap();
    // (Only the leg its own bolts name is on it.)
    assert_eq!(g2.members, ["L1"]);
    assert!(crate::joints::held_inner(l2));
    assert_eq!(l2.bolt_points, l.bolt_points);
    assert_eq!(l2.bolt_axis, l.bolt_axis);
    let (t, t2) = (g.through.unwrap(), g2.through.unwrap());
    assert!(dot(t, t2) > 0.999, "{t:?} {t2:?}");
    // Back to the flange: against the way from the bolts' plane to the
    // outline.
    assert!(dot(sub(g2.outline[0], l2.bolt_points[0]), t2) < -0.009);
}
