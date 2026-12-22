// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Faces, solidity and shielding on an invented square tower, against
//! values worked out by hand. Every wind factor here is invented.
//!
//! The tower: legs at (0,0), (2,0), (2,2), (0,2), m; levels z = 0, 4, 8;
//! horizontals at z = 4 and 8 on all four faces; an X in each face's two
//! panels; one plan diagonal at z = 4 from (0,0) to (2,2). Every member a
//! round bar of d = 50 mm (its width the same from every side).
//!
//! A face (say y = 0): 4 leg pieces of 4 m, 2 horizontals of 2 m, 4
//! diagonals of √20 m → Σ L = 20 + 4√20 = 37.8885 m; the members' area
//! d Σ L = 1.894427 m² over the 2 × 8 = 16 m² outline: φ = 0.1184017.
//!
//! Wind along +y, q = 1000 Pa, drag c, the members' force normal to them
//! q c d L k(β) (the round bars' inclination factor, SIA 261 Tab. 74,
//! 2026-11-15), its part along y × sin θ (sin θ = 1 for the faces y = 0
//! and 2):
//! - face y = 0 (in front): q c d (16 + 4 + 4√20) = c × 1894.427 N;
//! - face y = 2 (behind): the same × η;
//! - the 8 diagonals of the faces x = 0 and 2 (sin θ = 2/√5, β = 26.57°):
//!   each q c d √20 k sin θ ([`side`]: c × 180.48 N; before, with sin²θ,
//!   c × 160 N);
//! - the plan diagonal (sin θ = 1/√2, β = 45°, k = 0.85/1.2): q c d 2√2 k
//!   sin θ = c × 70.83 N ([`plan`]; before c × 50 N);
//! - the horizontals along y: none (along the wind).
//!
//! Without a drag factor given anywhere the round bars take SIA 261 Tab.
//! 72's 1.2 (on their diameter).

use ohl_sections::SectionLibrary;

use crate::model::Model;
use crate::test_values::standard;
use crate::wind::{DragFrom, MemberWindSetup, faces};
use crate::wind_law::beta_degrees;

/// The round bars' inclination factor of the tests' standard.
fn round_factor(beta: f64) -> f64 {
    standard().unwrap().round.at(beta)
}

const LIBRARY: &str = r#"
[[material]]
id = "steel"
elasticity = "210 GPa"
density = "7850 kg/m3"

[[section]]
id = "B50"
shape = "round_bar"
material = "steel"
d = "50 mm"
"#;

const SQRT20: f64 = 4.47213595499958;

/// The 8 side diagonals' force along y, drag 1: 8 q d √20 k sin θ.
fn side() -> f64 {
    let sin = 2.0 / 5f64.sqrt();
    8.0 * 1000.0 * 0.05 * SQRT20 * round_factor(beta_degrees(sin)) * sin
}

/// The plan diagonal's force along y, drag 1: q d 2√2 k sin θ.
fn plan() -> f64 {
    let sin = 0.5f64.sqrt();
    1000.0 * 0.05 * 2.0 * 2f64.sqrt() * round_factor(beta_degrees(sin)) * sin
}

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1e-12)
}

/// The invented tower as a model file.
fn tower() -> String {
    let corners = [(0, 0), (2, 0), (2, 2), (0, 2)];
    let mut t = String::from("[analysis]\nnonlinear = false\nself_weight = false\n");
    for (c, (x, y)) in corners.iter().enumerate() {
        for (l, z) in [0, 4, 8].iter().enumerate() {
            t.push_str(&format!(
                "[[node]]\nid = \"N{c}{l}\"\npoint = [{x}, {y}, {z}]\n{}",
                if l == 0 { "support = \"pinned\"\n" } else { "" }
            ));
        }
    }
    let mut member = |id: String, a: String, b: String| {
        t.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"B50\"\n"
        ));
    };
    for c in 0..4 {
        let d = (c + 1) % 4;
        for l in 0..2 {
            member(
                format!("leg{c}{l}"),
                format!("N{c}{l}"),
                format!("N{c}{}", l + 1),
            );
            member(
                format!("h{c}{}", l + 1),
                format!("N{c}{}", l + 1),
                format!("N{d}{}", l + 1),
            );
            member(
                format!("x{c}{l}a"),
                format!("N{c}{l}"),
                format!("N{d}{}", l + 1),
            );
            member(
                format!("x{c}{l}b"),
                format!("N{d}{l}"),
                format!("N{c}{}", l + 1),
            );
        }
    }
    member("plan".into(), "N01".into(), "N21".into());
    t
}

fn model() -> Model {
    let lib = SectionLibrary::parse(LIBRARY).unwrap();
    Model::parse_with(&tower(), &lib).unwrap()
}

fn factors(text: &str) -> ohl_sections::StructureWind {
    SectionLibrary::parse(text).unwrap().wind.unwrap()
}

fn total_y(w: &crate::wind::MemberWind) -> f64 {
    w.total()[1]
}

/// Face c (0: y = 0, 1: x = 2, 2: y = 2, 3: x = 0): its members' ids.
fn face_ids(m: &Model, c: usize) -> Vec<String> {
    let d = (c + 1) % 4;
    let mut ids: Vec<String> = Vec::new();
    for l in 0..2 {
        ids.push(format!("leg{c}{l}"));
        ids.push(format!("leg{d}{l}"));
        ids.push(format!("h{c}{}", l + 1));
        ids.push(format!("x{c}{l}a"));
        ids.push(format!("x{c}{l}b"));
    }
    ids.sort();
    assert!(ids.iter().all(|id| m.members.iter().any(|x| &x.id == id)));
    ids
}

/// The lower bound of the solidity of the face y = 0 (the faces across
/// the wind both have it), checked a little below the members' sum.
fn front_low(faces: &[crate::wind::Face], phi: f64) -> f64 {
    let front = faces
        .iter()
        .find(|f| f.normal[1].abs() > 0.5 && f.offset.abs() < 1e-9)
        .unwrap();
    assert!(close(front.solidity, phi, 1e-12));
    let low = front.solidity_low();
    assert!(low < phi && low > 0.95 * phi, "{low} vs {phi}");
    low
}

/// A square frame of four round bars (d = 50 mm, 2 m sides) in the x–z
/// plane: each corner's two strips share d²/4; the bound takes, of each
/// strip after the first, its width × the length of its axis shared: d/2
/// at a corner (d²/2), the last bar at both its ends — 4 × d²/2 = 2 d²
/// in all (twice the true d², on the safe side for the shielding).
#[test]
fn overlaps_at_the_corners_are_bounded_by_hand() {
    let lib = SectionLibrary::parse(LIBRARY).unwrap();
    let mut t = String::from("[analysis]\nnonlinear = false\nself_weight = false\n");
    for (id, x, z) in [("A", 0, 0), ("B", 2, 0), ("C", 2, 2), ("D", 0, 2)] {
        t.push_str(&format!(
            "[[node]]\nid = \"{id}\"\npoint = [{x}, 0, {z}]\nsupport = \"fixed\"\n"
        ));
    }
    for (id, a, b) in [
        ("ab", "A", "B"),
        ("bc", "B", "C"),
        ("cd", "C", "D"),
        ("da", "D", "A"),
    ] {
        t.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"B50\"\n"
        ));
    }
    let m = Model::parse_with(&t, &lib).unwrap();
    let f = faces(&m);
    assert_eq!(f.len(), 1);
    let d: f64 = 0.05;
    assert!(close(f[0].overlap, 2.0 * d * d, 1e-9), "{}", f[0].overlap);
    assert!(close(f[0].solidity, 4.0 * 2.0 * d / 4.0, 1e-12));
    assert!(close(
        f[0].solidity_low(),
        (8.0 * d - 2.0 * d * d) / 4.0,
        1e-9
    ));
    // Plates given raise the upper bound only.
    let setup = MemberWindSetup::with_faces(&m, None, standard(), f).with_plates(vec![
        crate::wind::WindPlate {
            id: "A/p".into(),
            node: 0,
            area: 0.04,
            normal: [0.0, 1.0, 0.0],
            members: vec![0, 3],
        },
    ]);
    let face = &setup.faces()[0];
    assert!(close(face.solidity_high(), face.solidity + 0.01, 1e-12));
}

/// A gusset plate takes q · c · A · |n · w| along the wind at its joint,
/// c the largest drag of the members bolted onto it; without plates the
/// notes say their wind area is missing, not on the safe side.
#[test]
fn a_gusset_plate_takes_wind_at_its_joint() {
    let m = model();
    let plain = MemberWindSetup::new(&m, None, standard()).wind(1000.0, [0.0, 1.0, 0.0]);
    assert!(
        plain
            .notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: gusset plates")),
        "{:?}",
        plain.notes
    );
    let leg = m.members.iter().position(|x| x.id == "leg00").unwrap();
    let node = m.members[leg].j;
    // A plate of 0.1 m² in the face y = 0, wind at 30° to its normal.
    let plate = crate::wind::WindPlate {
        id: "N01/p".into(),
        node,
        area: 0.1,
        normal: [0.0, 1.0, 0.0],
        members: vec![leg],
    };
    let w = MemberWindSetup::new(&m, None, standard())
        .with_plates(vec![plate])
        .wind(1000.0, [0.5, 3f64.sqrt() / 2.0, 0.0]);
    assert_eq!(w.plates.len(), 1);
    // The member takes the built-in 1.2; the plate at least Tab. 71's flat
    // plate, 2.0.
    let f = 1000.0 * 2.0 * 0.1 * 3f64.sqrt() / 2.0;
    assert!(close(w.plates[0].force, f, 1e-12));
    let l = w.loads.last().unwrap();
    assert_eq!(l.node, node);
    assert!(close(l.force[0], 0.5 * f, 1e-12) && close(l.force[1], 3f64.sqrt() / 2.0 * f, 1e-12));
    assert!(
        w.notes
            .iter()
            .any(|n| n.starts_with("gusset plates: 1 plate(s)")),
        "{:?}",
        w.notes
    );
    assert!(
        !w.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: gusset"))
    );
    // No drag factor given: every member with a wind row (33) takes its
    // shape's built-in coefficient, said with its source; none the
    // generic 1 (2026-11-15). With [analysis] drag given, that one, the
    // plate the members' 1.0.
    assert!(
        w.notes.iter().any(|n| n
            .starts_with("member wind: 33 member(s) with no drag factor given")
            && n.contains("round_bar (33): 1.2 — Tab. 72 (p. 110)")),
        "{:?}",
        w.notes
    );
    assert!(
        !w.notes.iter().any(|n| n.contains("take the drag factor 1")),
        "{:?}",
        w.notes
    );
    let lib = SectionLibrary::parse(LIBRARY).unwrap();
    let given = Model::parse_with(
        &tower().replace("[analysis]\n", "[analysis]\ndrag = 1.0\n"),
        &lib,
    )
    .unwrap();
    let plate = crate::wind::WindPlate {
        id: "N01/p".into(),
        node,
        area: 0.1,
        normal: [0.0, 1.0, 0.0],
        members: vec![leg],
    };
    let w = MemberWindSetup::new(&given, None, standard())
        .with_plates(vec![plate])
        .wind(1000.0, [0.5, 3f64.sqrt() / 2.0, 0.0]);
    assert!(close(w.plates[0].force, 0.5 * f, 1e-12));
    assert!(
        !w.notes.iter().any(
            |n| n.contains("take the drag factor 1") || n.contains("with no drag factor given")
        ),
        "{:?}",
        w.notes
    );
    // The members' own forces are as without the plate.
    assert_eq!(w.member_forces().len(), w.members.len());
}

#[test]
fn the_tower_has_four_side_faces_and_a_top() {
    let m = model();
    let f = faces(&m);
    // The four sides and the top; not the levels at z = 4 (legs above
    // and below), not the plane of the plan diagonal (through the body).
    assert_eq!(
        f.len(),
        5,
        "{:?}",
        f.iter().map(|f| f.normal).collect::<Vec<_>>()
    );
    let phi = 0.05 * (20.0 + 4.0 * SQRT20) / 16.0;
    let sides: Vec<_> = f.iter().filter(|f| f.normal[2].abs() < 1e-9).collect();
    assert_eq!(sides.len(), 4);
    for s in &sides {
        assert!(close(s.area, 16.0, 1e-12), "{}", s.area);
        assert!(close(s.height, 8.0, 1e-12));
        assert!(close(s.breadth(), 2.0, 1e-12));
        assert!(close(s.solidity, phi, 1e-12), "{} vs {phi}", s.solidity);
        assert_eq!(s.members.len(), 10);
    }
    let front = sides
        .iter()
        .find(|s| s.normal[1].abs() > 0.5 && s.offset.abs() < 1e-9)
        .unwrap();
    let mut ids: Vec<String> = front
        .members
        .iter()
        .map(|k| m.members[*k].id.clone())
        .collect();
    ids.sort();
    assert_eq!(ids, face_ids(&m, 0));
    // The top: the four horizontals at z = 8, 2 × 2 m.
    let top = f.iter().find(|f| f.normal[2].abs() > 0.5).unwrap();
    assert_eq!(top.members.len(), 4);
    assert!(close(top.area, 4.0, 1e-12));
}

/// Without factors: the round bars' built-in coefficient 1.2 (SIA 261
/// Tab. 72), nothing shielded; with `[analysis] drag` that drag.
#[test]
fn without_factors_the_built_in_coefficient() {
    let m = model();
    let plain = m.member_wind(1000.0, [0.0, 1.0, 0.0], standard());
    let with = m.member_wind_with(1000.0, [0.0, 1.0, 0.0], None, standard());
    assert_eq!(plain, with.loads);
    assert!(
        MemberWindSetup::new(&m, None, standard())
            .faces()
            .is_empty(),
        "no faces needed"
    );
    // 1.2 × (2 × 1894.427 + side + plan) N.
    let expected = 1.2 * (2.0 * 1000.0 * 0.05 * (20.0 + 4.0 * SQRT20) + side() + plan());
    assert!(close(total_y(&with), expected, 1e-12), "{}", total_y(&with));
    assert!(with.members.iter().all(|r| r.drag_from == DragFrom::Code));
    assert!(
        with.notes[0].contains("built-in force coefficient")
            && with.notes[0].contains("no shielding"),
        "{:?}",
        with.notes
    );
    let lib = SectionLibrary::parse(LIBRARY).unwrap();
    let given = Model::parse_with(
        &tower().replace("[analysis]\n", "[analysis]\ndrag = 1.0\n"),
        &lib,
    )
    .unwrap();
    let w = given.member_wind_with(1000.0, [0.0, 1.0, 0.0], None, standard());
    assert!(close(total_y(&w), expected / 1.2, 1e-12));
    assert!(w.members.iter().all(|r| r.drag_from == DragFrom::Generic));
    assert!(
        w.notes[0].contains("[analysis] drag") && w.notes[0].contains("no shielding"),
        "{:?}",
        w.notes
    );
}

#[test]
fn the_face_behind_is_shielded_by_the_one_in_front() {
    let m = model();
    // η = 1 − φ (an invented line through (0, 1) and (0.5, 0.5)).
    let f = factors(
        "[wind]\nsource = \"invented\"\ndrag = { round_bar = 1.2 }\n\
         [wind.shielding]\nsolidity = [0, 0.5]\nfactor = [1, 0.5]\n",
    );
    let setup = MemberWindSetup::new(&m, Some(&f), standard());
    let w = setup.wind(1000.0, [0.0, 1.0, 0.0]);
    // The front face's solidity is known within bounds (its members'
    // overlaps at the joints at most once less); η falls with it, so the
    // lower bound governs (on the safe side).
    let phi = 0.05 * (20.0 + 4.0 * SQRT20) / 16.0;
    let phi = front_low(setup.faces(), phi);
    let eta = 1.0 - phi;
    let face = 1000.0 * 0.05 * (20.0 + 4.0 * SQRT20);
    let expected = 1.2 * (face * (1.0 + eta) + side() + plan());
    assert!(
        close(total_y(&w), expected, 1e-12),
        "{} vs {expected}",
        total_y(&w)
    );
    // Exactly the face y = 2 is shielded, 2 m behind the face of 2 m
    // breadth: spacing ratio 1.
    let mut shielded: Vec<String> = w
        .members
        .iter()
        .filter(|r| r.shielded_by.is_some())
        .map(|r| m.members[r.member].id.clone())
        .collect();
    shielded.sort();
    assert_eq!(shielded, face_ids(&m, 2));
    for r in w.members.iter().filter(|r| r.shielded_by.is_some()) {
        assert!(close(r.shielding, eta, 1e-12));
        assert!(close(r.shielded_by.unwrap().1, 1.0, 1e-12));
        assert_eq!(r.drag_from, DragFrom::Shape);
    }
    assert!(w.notes[0].contains("invented"), "{:?}", w.notes);
    assert!(w.notes[1].contains("10 member(s)"), "{:?}", w.notes);
    // The same with the spacing ratio: rows 1 − 1.2 φ at spacing 0.5 and
    // 1 − 0.8 φ at 1.5; halfway, at 1: 1 − φ again.
    let f = factors(
        "[wind]\ndrag = { round_bar = 1.2 }\n[wind.shielding]\nsolidity = [0, 0.5]\n\
         spacing = [0.5, 1.5]\nfactor = [[1, 0.4], [1, 0.6]]\n",
    );
    let w2 = MemberWindSetup::new(&m, Some(&f), standard()).wind(1000.0, [0.0, 1.0, 0.0]);
    assert!(close(total_y(&w2), expected, 1e-12));
    // Spacing outside the table: not shielded, and said.
    let f = factors(
        "[wind]\ndrag = { round_bar = 1.2 }\n[wind.shielding]\nsolidity = [0, 0.5]\n\
         spacing = [2, 3]\nfactor = [[0.9, 0.4], [1, 0.6]]\n",
    );
    let w3 = MemberWindSetup::new(&m, Some(&f), standard()).wind(1000.0, [0.0, 1.0, 0.0]);
    let unshielded = 1.2 * (2.0 * face + side() + plan());
    assert!(close(total_y(&w3), unshielded, 1e-12));
    assert!(
        w3.notes[1].contains("outside the shielding table"),
        "{:?}",
        w3.notes
    );
}

#[test]
fn a_face_drag_by_solidity_takes_over_on_the_faces() {
    let m = model();
    // Invented: 3.0 at φ = 0.1, 2.0 at 0.2 → 3 − 10 (φ − 0.1).
    let f = factors(
        "[wind]\ndrag = { round_bar = 1.2 }\n[wind.face_drag]\nsolidity = [0.1, 0.2]\n\
         factor = [3.0, 2.0]\n",
    );
    let w = m.member_wind_with(1000.0, [0.0, 1.0, 0.0], Some(&f), standard());
    // The face drag falls with the solidity: its lower bound governs.
    let phi = 0.05 * (20.0 + 4.0 * SQRT20) / 16.0;
    let phi = front_low(&faces(&m), phi);
    let c = 3.0 - 10.0 * (phi - 0.1);
    let face = 1000.0 * 0.05 * (20.0 + 4.0 * SQRT20);
    // Faces y = 0 and 2 (facing the wind) by their solidity; the side
    // diagonals (edge-on faces) and the plan diagonal by their shape.
    let expected = c * 2.0 * face + 1.2 * (side() + plan());
    assert!(
        close(total_y(&w), expected, 1e-12),
        "{} vs {expected}",
        total_y(&w)
    );
    assert_eq!(
        w.members
            .iter()
            .filter(|r| r.drag_from == DragFrom::Face)
            .count(),
        20,
        "the members of the two faces across the wind, the horizontals included"
    );
    assert!(w.notes[1].contains("no shielding"), "{:?}", w.notes);
    // The faces' solidity outside the table (it starts at 0.5): the
    // table's largest face drag, 3.5, not the shape's 1.2 (on the safe
    // side, 2026-11-08).
    let f = factors(
        "[wind]\ndrag = { round_bar = 1.2 }\n[wind.face_drag]\nsolidity = [0.5, 0.6]\n\
         factor = [3.5, 3.0]\n",
    );
    let w = m.member_wind_with(1000.0, [0.0, 1.0, 0.0], Some(&f), standard());
    let on_faces: Vec<f64> = w
        .members
        .iter()
        .filter(|r| r.drag_from == DragFrom::Face)
        .map(|r| r.drag)
        .collect();
    assert_eq!(on_faces.len(), 20);
    assert!(
        on_faces.iter().all(|d| (*d - 3.5).abs() < 1e-12),
        "{on_faces:?}"
    );
    assert!(w.notes[0].contains("table's largest"), "{:?}", w.notes);
    // A shape without a factor: its built-in coefficient (2026-11-15);
    // with [analysis] drag given, that one, the shape named.
    let f = factors("[wind]\ndrag = { equal_angle = 2.0 }\n");
    let w = m.member_wind_with(1000.0, [0.0, 1.0, 0.0], Some(&f), standard());
    assert!(w.members.iter().all(|r| r.drag_from == DragFrom::Code));
    assert!(
        w.notes[0].contains("29 by their shape's built-in force coefficient"),
        "{:?}",
        w.notes
    );
    let lib = SectionLibrary::parse(LIBRARY).unwrap();
    let given = Model::parse_with(
        &tower().replace("[analysis]\n", "[analysis]\ndrag = 1.0\n"),
        &lib,
    )
    .unwrap();
    let w = given.member_wind_with(1000.0, [0.0, 1.0, 0.0], Some(&f), standard());
    assert!(w.members.iter().all(|r| r.drag_from == DragFrom::Generic));
    assert!(
        w.notes[0].contains("no drag factor given for round_bar"),
        "{:?}",
        w.notes
    );
}

#[test]
fn at_45_degrees_the_two_back_faces_are_shielded() {
    let m = model();
    let f = factors("[wind.shielding]\nsolidity = [0, 0.5]\nfactor = [1, 0.5]\n");
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let w = m.member_wind_with(1000.0, [s, s, 0.0], Some(&f), standard());
    let shielded: Vec<&str> = w
        .members
        .iter()
        .filter(|r| r.shielded_by.is_some())
        .map(|r| m.members[r.member].id.as_str())
        .collect();
    // The far leg (2,2) is behind both near faces; the legs (2,0) and
    // (0,2) stand in a near face; the near leg (0,0) in both.
    for l in 0..2 {
        assert!(
            shielded.contains(&format!("leg2{l}").as_str()),
            "{shielded:?}"
        );
        for c in [0, 1, 3] {
            assert!(
                !shielded.contains(&format!("leg{c}{l}").as_str()),
                "{shielded:?}"
            );
        }
    }
    // The bracing of the far faces (x = 2: face 1, y = 2: face 2) is
    // behind; the near faces' is not.
    for c in [1, 2] {
        for id in ["x{c}0a", "x{c}1b", "h{c}1"] {
            let id = id.replace("{c}", &c.to_string());
            assert!(shielded.contains(&id.as_str()), "{id}: {shielded:?}");
        }
    }
    for c in [0, 3] {
        assert!(
            !shielded.contains(&format!("x{c}0a").as_str()),
            "{shielded:?}"
        );
    }
    // The plan diagonal is in no face: never shielded.
    assert!(!shielded.contains(&"plan"));
}

/// A tapered square tower of `panels` panels 2 m high, its half width
/// 1 m at the top and `batter` m more per metre down; horizontals at
/// every level above the feet, an X in each face's panels.
fn tapered(panels: usize, batter: f64) -> Model {
    let h = 2.0 * panels as f64;
    let mut t = String::from("[analysis]\nnonlinear = false\nself_weight = false\n");
    let signs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for (c, (sx, sy)) in signs.iter().enumerate() {
        for l in 0..=panels {
            let z = 2.0 * l as f64;
            let w = 1.0 + batter * (h - z);
            t.push_str(&format!(
                "[[node]]\nid = \"N{c}_{l}\"\npoint = [{}, {}, {z}]\n{}",
                sx * w,
                sy * w,
                if l == 0 { "support = \"pinned\"\n" } else { "" }
            ));
        }
    }
    let mut member = |id: String, a: String, b: String| {
        t.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"B50\"\n"
        ));
    };
    for c in 0..4 {
        let d = (c + 1) % 4;
        for l in 0..panels {
            let u = l + 1;
            member(
                format!("leg{c}_{l}"),
                format!("N{c}_{l}"),
                format!("N{c}_{u}"),
            );
            member(
                format!("h{c}_{u}"),
                format!("N{c}_{u}"),
                format!("N{d}_{u}"),
            );
            member(
                format!("x{c}_{l}a"),
                format!("N{c}_{l}"),
                format!("N{d}_{u}"),
            );
            member(
                format!("x{c}_{l}b"),
                format!("N{d}_{l}"),
                format!("N{c}_{u}"),
            );
        }
    }
    let lib = SectionLibrary::parse(LIBRARY).unwrap();
    Model::parse_with(&t, &lib).unwrap()
}

/// A tapered tower of 960 members: its four sides are one face each (the
/// panels in one plane), leaning, so the far face is not parallel to the
/// near one; still behind it, every member of it shielded. Expected
/// cost: well under a second (a few milliseconds in a release build).
#[test]
fn a_tapered_tower_of_960_members() {
    let m = tapered(60, 0.02);
    assert_eq!(m.members.len(), 960);
    let f = factors("[wind.shielding]\nsolidity = [0, 0.5]\nfactor = [1, 0.5]\n");
    let started = std::time::Instant::now();
    let setup = MemberWindSetup::new(&m, Some(&f), standard());
    let w = setup.wind(1000.0, [0.0, 1.0, 0.0]);
    let took = started.elapsed();
    assert!(took.as_secs_f64() < 5.0, "{took:?}");
    let sides = setup
        .faces()
        .iter()
        .filter(|f| f.members.len() == 300)
        .count();
    assert_eq!(sides, 4, "one face per side: {}", setup.faces().len());
    // The far side (corners 2 and 3, face 2) is shielded, all of it.
    let shielded: Vec<&str> = w
        .members
        .iter()
        .filter(|r| r.shielded_by.is_some())
        .map(|r| m.members[r.member].id.as_str())
        .collect();
    assert_eq!(shielded.len(), 300, "{}", shielded.len());
    assert!(shielded.iter().all(|id| {
        ["x2_", "h2_", "leg2_", "leg3_"]
            .iter()
            .any(|p| id.starts_with(p))
    }));
}

/// Iced members (2026-10-25): every member 2·t wider makes each member's
/// force grow by (d + 2t)/d; no extra width is the plain wind, bit for
/// bit; a member's force is its two joint loads.
#[test]
fn iced_members_are_wider_for_the_wind() {
    let m = model();
    let setup = MemberWindSetup::new(&m, None, standard());
    let plain = setup.wind(1000.0, [0.0, 1.0, 0.0]);
    assert_eq!(setup.wind_iced(1000.0, [0.0, 1.0, 0.0], &[]), plain);
    let zeros = vec![0.0; m.members.len()];
    assert_eq!(setup.wind_iced(1000.0, [0.0, 1.0, 0.0], &zeros), plain);
    // t = 10 mm: 50 mm → 70 mm, every force × 1.4.
    let wider = vec![0.02; m.members.len()];
    let iced = setup.wind_iced(1000.0, [0.0, 1.0, 0.0], &wider);
    assert!(close(total_y(&iced), 1.4 * total_y(&plain), 1e-12));
    // A member's force is its two joint loads' (normal to the member, its
    // size the row's force).
    for (k, r) in iced.members.iter().enumerate() {
        let f = iced.member_force(k);
        let size = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
        assert!(close(size, r.force, 1e-12), "{k}");
    }
    // Only the first member wider: the rest as they were.
    let mut one = vec![0.0; m.members.len()];
    one[0] = 0.02;
    let w = setup.wind_iced(1000.0, [0.0, 1.0, 0.0], &one);
    for (a, b) in w.members.iter().zip(&plain.members) {
        if a.member == 0 {
            assert!(close(a.force, 1.4 * b.force, 1e-12));
        } else {
            assert_eq!(a.force, b.force);
        }
    }
}
