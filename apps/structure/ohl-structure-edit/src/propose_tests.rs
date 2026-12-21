// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The body proposed from an invented structure's attachment points.

use ohl_structures::{LibraryItem, StructureType};

use crate::Bracing;
use crate::body::set_generator;
use crate::propose::{build, propose, usual_angle};

/// Three arm levels, both sides, an earth wire on the axis; standing at 0.
fn two_circuits() -> String {
    let mut s = String::from(
        "id = \"T\"\nname = \"t\"\nkind = \"lattice\"\nheight = \"42 m\"\nfoot = \"0 m\"\n",
    );
    for (k, (x, z)) in [(6.0, 22.0), (8.0, 29.0), (5.5, 36.0)].iter().enumerate() {
        for (side, sign) in [("L", -1.0), ("R", 1.0)] {
            s += &format!(
                "\n[[point]]\nlabel = \"{side}{k}\"\npoint = [\"{} m\", \"0 m\", \"{z} m\"]\n",
                sign * x
            );
        }
    }
    s + "\n[[point]]\nlabel = \"E\"\npoint = [\"0 m\", \"0 m\", \"42 m\"]\n"
}

fn read(s: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("t.ohls"), s).unwrap()
}

/// The proposal lies within what was measured, and builds at once: every
/// point on a joint of the body, the feet held, no joint left loose.
#[test]
fn a_body_is_proposed_and_built_in_one_go() {
    let text = two_circuits();
    let t = read(&text);
    let plan = propose(&t).unwrap();
    assert_eq!(plan.arms.len(), 3);
    assert_eq!(plan.peak, ["E"]);
    // Width at the lowest arm over the longest arm: measured 0.31 to 0.41
    // for three arm levels; the base over the height 0.09 to 0.18.
    assert!((0.31..0.41).contains(&(plan.waist / 8.0)), "{plan:?}");
    assert!((0.09..0.18).contains(&(plan.base / 42.0)), "{plan:?}");
    assert!(plan.top < plan.waist && plan.waist < plan.base);
    let mut doc = text.parse().unwrap();
    build(&mut doc, &t, &plan).unwrap();
    let t = read(&doc.to_string());
    assert!(
        t.points.iter().all(|p| p.node.is_some()),
        "every point held"
    );
    assert_eq!(t.nodes.iter().filter(|n| n.support.is_some()).count(), 4);
    // The arms' upper chords start at the height given, not at the next arm.
    let a = &plan.arms[0];
    assert!(
        t.nodes
            .iter()
            .any(|n| (n.point[2].si() - (a.level + a.depth)).abs() < 1e-3)
    );
    // Proposed again on what it built: the same body, nothing doubled.
    let (joints, members) = (t.nodes.len(), t.members.len());
    let again = propose(&t).unwrap();
    assert_eq!(again, plan);
    build(&mut doc, &t, &again).unwrap();
    let t = read(&doc.to_string());
    assert_eq!((t.nodes.len(), t.members.len()), (joints, members));
}

/// A generator made by hand under another name is taken over, not built
/// into.
#[test]
fn another_generator_makes_room() {
    let text = two_circuits();
    let t = read(&text);
    let plan = propose(&t).unwrap();
    let mut doc = text.parse().unwrap();
    build(&mut doc, &t, &plan).unwrap();
    let mut g = plan.generators(&t).remove(0);
    g.id = "old".into();
    set_generator(&mut doc, &g);
    let t = read(&doc.to_string());
    assert!(plan.replaced(&t).contains(&"old".to_owned()));
    build(&mut doc, &t, &plan).unwrap();
    let t = read(&doc.to_string());
    assert_eq!(plan.replaced(&t).len(), 3);
}

/// The panels follow the bracing's slope: higher where the body is wide,
/// and more of them with a flatter slope.
#[test]
fn panels_follow_the_slope() {
    let t = read(&two_circuits());
    let mut plan = propose(&t).unwrap();
    let tops = plan.tops();
    let below: Vec<f64> = std::iter::once(plan.foot)
        .chain(
            tops.iter()
                .copied()
                .filter(|z| *z <= plan.arms[0].level + 1e-6),
        )
        .collect();
    let heights: Vec<f64> = below.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(heights.len() >= 3, "{heights:?}");
    assert!(heights.windows(2).all(|w| w[0] > w[1]), "{heights:?}");
    let n = tops.len();
    plan.angle = usual_angle(Bracing::Single);
    assert!(plan.tops().len() > n);
}

/// What cannot be built is said: arms as high as the way to the next, a
/// body as wide as the arms; no point yet, no proposal.
#[test]
fn what_cannot_stand_is_refused_with_why() {
    let t = read(&two_circuits());
    let mut plan = propose(&t).unwrap();
    plan.arms[0].depth = 8.0;
    assert!(plan.check().unwrap_err().contains("less high"));
    let mut plan = propose(&t).unwrap();
    plan.waist = 14.0;
    assert!(plan.check().unwrap_err().contains("narrower"));
    let empty = read("id = \"T\"\nname = \"t\"\nkind = \"lattice\"\nheight = \"42 m\"\n");
    assert!(propose(&empty).unwrap_err().contains("attachment point"));
}

/// A middle phase on the axis at the arms' level hangs from a joint in the
/// middle of the body, not in the air.
#[test]
fn a_middle_phase_has_a_joint_inside_the_body() {
    let text = "id = \"T\"\nname = \"t\"\nkind = \"lattice\"\nversion = 2\n\
                [[point]]\nlabel = \"L\"\npoint = [\"-7 m\", \"0 m\", \"24 m\"]\n\
                [[point]]\nlabel = \"M\"\npoint = [\"0 m\", \"0 m\", \"24 m\"]\n\
                [[point]]\nlabel = \"R\"\npoint = [\"7 m\", \"0 m\", \"24 m\"]\n";
    let t = read(text);
    let plan = propose(&t).unwrap();
    assert_eq!(plan.inside, ["M"]);
    let mut doc = text.parse().unwrap();
    build(&mut doc, &t, &plan).unwrap();
    let t = read(&doc.to_string());
    let middle = t
        .nodes
        .iter()
        .find(|n| {
            let [x, y, z] = n.point.map(|v| v.si());
            x.hypot(y) < 1e-3 && (z - 24.0).abs() < 1e-3
        })
        .expect("a joint in the middle");
    let held = t
        .members
        .iter()
        .filter(|m| m.nodes.contains(&middle.id))
        .count();
    assert!(held >= 4, "{held}");
}
