// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The stakes of the typed example line: hubs, reference stakes along
//! the bisector at the angle structure, the feet of the lattice towers,
//! the alignment's points; a guyed pole's anchors with their lead.

use ohl_line::Line;
use ohl_line::staking::staking;
use ohl_structures::StructureLibrary;

use super::*;
use crate::legs::{LegOptions, legs};

fn typed() -> (Line, StructureLibrary) {
    let root = crate::tests::root().join("examples/synthetic-line");
    let line = Line::load(&root.join("synthetic-line-typed.ohl.json")).unwrap();
    let types = StructureLibrary::load_dir(&root.join("Structures")).unwrap();
    (line, types)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Every structure row gets its structure hub, its centreline hub (the
/// same point: every structure stands on the alignment) and the two
/// reference stakes 10 m left and right, at its station, offset ∓10 m on
/// a straight run. At the angle structure T3 (10° left on the main
/// alignment) they lie on the bisector: square to the sum of the two
/// spans' directions, as far from one span's line as from the other's.
/// The lattice towers' four feet each; the alignment's three points in
/// station order among the structures.
#[test]
fn hubs_and_reference_stakes() {
    let (line, types) = typed();
    let flat = |_: f64, _: f64| Some(400.0);
    let table = staking(&line, Some(&types), &flat);
    let s = stakes(&line, &table, None, StakeOptions::default(), &flat);
    let main: Vec<&Stake> = s
        .stakes
        .iter()
        .filter(|x| x.alignment == "Main route")
        .collect();
    let of = |id: &str, kind: StakeKind| {
        main.iter()
            .find(|x| x.structure == id && x.kind == kind)
            .copied()
            .unwrap()
    };
    let row = table
        .rows
        .iter()
        .find(|r| r.structure == "T2" && r.alignment == "Main route")
        .unwrap();
    let hub = of("T2", StakeKind::StructureHub);
    assert_eq!(hub.station, row.station);
    assert_eq!(hub.distance, 0.0);
    assert_eq!(hub.bearing_deg, None);
    let cl = of("T2", StakeKind::CentrelineHub);
    assert!(near(cl.distance, 0.0));
    let left = of("T2", StakeKind::Left);
    let right = of("T2", StakeKind::Right);
    assert!(near(left.offset.unwrap(), -10.0), "{left:?}");
    assert!(near(right.offset.unwrap(), 10.0));
    assert!(near(left.station.unwrap(), row.station.unwrap()));
    assert!(near(left.distance, 10.0));
    // The line runs east here: right is south, left north.
    assert!(near(right.bearing_deg.unwrap(), 180.0));
    assert!(near(left.from_ahead_deg.unwrap(), 270.0));
    assert_eq!(left.ground, Some(400.0));
    // The angle structure: on the bisector.
    let t3 = line.structure("T3").unwrap().position;
    let (t2, t4) = (
        line.structure("T2").unwrap().position,
        line.structure("T4").unwrap().position,
    );
    let r = of("T3", StakeKind::Right);
    let d = [
        (r.position[0] - t3[0]) / 10.0,
        (r.position[1] - t3[1]) / 10.0,
    ];
    let u1 = unit([t3[0] - t2[0], t3[1] - t2[1]]).unwrap();
    let u2 = unit([t4[0] - t3[0], t4[1] - t3[1]]).unwrap();
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    assert!(near(dot(d, u1), -dot(d, u2)), "{d:?}");
    assert!(dot(d, u1).abs() > 0.05, "turned by half the angle");
    // The structure stands on the bisector (as placed): turned by 0.
    let axes = s
        .axes
        .iter()
        .find(|a| a.structure == "T3" && a.alignment == "Main route")
        .unwrap();
    assert!(axes.from_line);
    assert!(axes.turned_deg.abs() < 1e-3, "{axes:?}");
    // The feet of the lattice towers.
    let feet: Vec<&&Stake> = main
        .iter()
        .filter(|x| x.structure == "T2" && x.kind == StakeKind::Foot)
        .collect();
    assert_eq!(feet.len(), 4);
    for f in feet {
        assert!(near(f.distance, 2.5 * 2f64.sqrt()), "{f:?}");
        assert!(f.label.starts_with("leg "), "{f:?}");
    }
    // The alignment's points, in station order with the structures.
    let points: Vec<&&Stake> = main
        .iter()
        .filter(|x| x.kind == StakeKind::AlignmentPoint)
        .collect();
    assert_eq!(points.len(), 3);
    assert!(near(points[1].line_angle_deg, -10.0), "{:?}", points[1]);
    assert_eq!(points[1].structure, "T3");
    let stations: Vec<f64> = main.iter().filter_map(|x| x.station).collect();
    let hubs: Vec<f64> = main
        .iter()
        .filter(|x| x.kind == StakeKind::StructureHub)
        .map(|x| x.station.unwrap())
        .collect();
    assert!(hubs.windows(2).all(|w| w[0] <= w[1]), "{stations:?}");
    // The structure on two alignments is staked on both.
    assert!(
        s.stakes
            .iter()
            .any(|x| x.structure == "T3" && x.alignment.starts_with("Branch"))
    );
}

/// Ahead and back stakes asked, from the centreline hub, no left: the
/// two along the line, at 0° and 180° from ahead; the feet left out.
#[test]
fn ahead_and_back_stakes() {
    let (line, types) = typed();
    let flat = |_: f64, _: f64| Some(400.0);
    let table = staking(&line, Some(&types), &flat);
    let o = StakeOptions {
        left: 0.0,
        ahead: 5.0,
        back: 7.0,
        reference: Reference::CentrelineHub,
        feet: false,
        ..StakeOptions::default()
    };
    let s = stakes(&line, &table, None, o, &flat);
    let at = |kind: StakeKind| {
        s.stakes
            .iter()
            .find(|x| x.structure == "T2" && x.kind == kind)
            .unwrap()
    };
    assert!(near(at(StakeKind::Ahead).from_ahead_deg.unwrap(), 0.0));
    assert!(near(at(StakeKind::Ahead).distance, 5.0));
    assert!(near(at(StakeKind::Back).from_ahead_deg.unwrap(), 180.0));
    assert!(near(at(StakeKind::Back).offset.unwrap(), 0.0));
    assert!(!s.stakes.iter().any(|x| x.kind == StakeKind::Left));
    assert!(!s.stakes.iter().any(|x| x.kind == StakeKind::Foot));
    assert!(s.notes.iter().any(|n| n.contains("centreline hub")));
    assert!(
        StakeOptions {
            back: -1.0,
            ..StakeOptions::default()
        }
        .check()
        .is_err()
    );
}

/// A guyed pole alone (on no alignment): its two anchors staked with
/// their lead from its centre, its own axes taken (said).
#[test]
fn guy_anchors_with_their_lead() {
    let lib = crate::legs::tests::library();
    let line = crate::legs::tests::line_with("G2", 0.0, 0.0);
    let flat = |_: f64, _: f64| Some(50.0);
    let table = staking(&line, Some(&lib), &flat);
    let l = legs(&line, &lib, &flat, LegOptions::default(), 1, &|_| {});
    let s = stakes(&line, &table, Some(&l), StakeOptions::default(), &flat);
    let anchors: Vec<&Stake> = s
        .stakes
        .iter()
        .filter(|x| x.kind == StakeKind::Anchor)
        .collect();
    assert_eq!(anchors.len(), 2);
    for a in anchors {
        assert!(near(a.distance, 6.0), "{a:?}");
        assert_eq!(a.station, None);
    }
    assert!(
        s.notes.iter().any(|n| n.contains("own axes")),
        "{:?}",
        s.notes
    );
    // Its left stake: across the structure's axes (its x to the east).
    let left = s.stakes.iter().find(|x| x.kind == StakeKind::Left).unwrap();
    assert!(near(left.bearing_deg.unwrap(), 270.0), "{left:?}");
}
