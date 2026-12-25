// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! ASCE 10-97's buckling lengths from the bracing, by hand, on invented
//! members: a leg braced on its two faces staggered (Figure 3.2), a
//! crossing diagonal with its partner pulling more or less than 20 % of
//! its compression (Appendix B, Example 7), a diagonal held by a
//! redundant member strong enough or not (C3.7.4), a member nothing
//! holds.

use std::collections::HashMap;

use super::*;
use crate::asce10::{Capacity, capacity_worked, effective_slenderness};
use crate::bracing::{Piece, Point, Restraint};
use crate::model::{Condition, EndConditions, MemberDesign, MemberKind, Section, Source};

/// Both ends concentric (`false`) or eccentric, not restrained, given.
fn ends(eccentric: bool) -> EndConditions {
    let c = |v: bool| Condition {
        value: Some(v),
        source: Source::Member,
        why: None,
    };
    EndConditions {
        eccentric: [c(eccentric), c(eccentric)],
        restrained: [c(false), c(false)],
        connected: [false; 2],
    }
}

/// An angle section, f_y 355 MPa.
fn angle(shape: ohl_sections::Shape) -> Section {
    let p = ohl_sections::Section {
        id: "p".into(),
        name: String::new(),
        description: String::new(),
        shape,
        material: None,
        given: ohl_sections::Given::default(),
    };
    let q = p.properties();
    Section {
        area: q.area,
        iy: q.iy,
        iz: q.iz,
        j: q.it.unwrap_or(0.0),
        i_min: q.iv,
        wy: None,
        wz: None,
        e: 210e9,
        g: 81e9,
        yield_strength: Some(355e6),
        ultimate: None,
        tension: None,
        compression: None,
        moment_y: None,
        moment_z: None,
        profile: Some(p),
        properties: Some(q),
    }
}

fn equal() -> Section {
    angle(ohl_sections::Shape::EqualAngle {
        h: 0.1,
        t: 0.01,
        r: 0.012,
    })
}

fn member(id: &str, s: Section, length: f64, class: MemberClass, eccentric: bool) -> Member {
    Member {
        id: id.into(),
        kind: MemberKind::Truss,
        frame: false,
        design: MemberDesign {
            class: Some(class),
            ..MemberDesign::default()
        },
        section: s,
        length,
        k: 1.0,
        lk: None,
        lk_from_cut: false,
        capacity_tension: None,
        capacity_compression: None,
        joints: ["a".into(), "b".into()],
        conditions: ends(eccentric),
        onto: [None, None],
    }
}

fn r(member: &str, d: [f64; 2], through: bool) -> Restraint {
    Restraint {
        member: member.into(),
        direction: d,
        through,
    }
}

fn point(at: f64, joint: &str, support: bool, restraints: Vec<Restraint>) -> Point {
    Point {
        at,
        joint: joint.into(),
        support,
        restraints,
    }
}

fn piece(member: &str, start: f64, end: f64) -> Piece {
    Piece {
        member: member.into(),
        start,
        end,
        forward: true,
    }
}

fn radius(s: &Section, i: f64) -> f64 {
    (i / s.area).sqrt()
}

/// A leg of four 1 m pieces, held at its foot and top in both faces and
/// on its faces staggered: along y at 1 m and 3 m, along z at 2 m. Its
/// second piece: v over 1 m (every point holds an angle's v, Figure 3.2
/// (a)); its geometric axes over 2 m each (y held at 2 m, z at 1 m and 3
/// m), × 1.2 (staggered, Figure 3.2 (b), (c)): KL/r = 2.4 m / r_x
/// (concentric, Eq. 3.7-4), larger than 1 m / r_v. Held in both faces 4 m
/// apart, two panels of 2 m: Figure 3.2's condition (every four panels)
/// met; a leg held in both faces only 10 m apart, five panels: v between
/// them (10 m, the longer length), said.
#[test]
fn a_leg_with_staggered_redundants() {
    let s = equal();
    let ids = ["L1", "L2", "L3", "L4"];
    let legs: Vec<Member> = ids
        .iter()
        .map(|id| member(id, s.clone(), 1.0, MemberClass::Leg, false))
        .collect();
    let b = Bracing {
        run: (0..4)
            .map(|k| piece(ids[k], k as f64, k as f64 + 1.0))
            .collect(),
        length: 4.0,
        points: vec![
            point(0.0, "N0", true, vec![]),
            point(1.0, "N1", false, vec![r("R1", [1.0, 0.0], false)]),
            point(2.0, "N2", false, vec![r("R2", [0.0, 1.0], false)]),
            point(3.0, "N3", false, vec![r("R3", [1.0, 0.0], false)]),
            point(
                4.0,
                "N4",
                false,
                vec![r("T1", [1.0, 0.0], false), r("T2", [0.0, 1.0], false)],
            ),
        ],
    };
    let by: HashMap<String, &Member> = legs.iter().map(|m| (m.id.clone(), m)).collect();
    let cx = Context {
        members: &by,
        adequate: None,
        axial: None,
    };
    let w = worked(&legs[1], &b, &cx);
    assert_eq!(w.axes[2].span.length, 1.0);
    assert_eq!(w.axes[0].span.length, 2.0);
    assert_eq!(w.axes[1].span.length, 2.0);
    assert_eq!(w.axes[0].factor, STAGGER);
    assert!(w.notes.iter().any(|n| n.contains("staggered")), "{w:?}");
    let c = capacity_worked(&legs[1], None, Some(&w));
    let geometric = 2.4 / radius(&s, s.iy);
    assert!(geometric > 1.0 / radius(&s, s.i_min));
    assert!((c.kl_r.unwrap() - geometric).abs() < 1e-9, "{c:?}");
    assert!(c.compression.unwrap().1.contains("from the bracing"));
    // Held in both faces only at the foot and at 10 m, the faces
    // alternating every metre (panels of 2 m): more than four panels,
    // v between the points held in both faces.
    let mut b6 = b.clone();
    b6.length = 10.0;
    b6.run = (0..10)
        .map(|k| piece(&format!("L{}", k + 1), k as f64, k as f64 + 1.0))
        .collect();
    b6.points = (0..=10)
        .map(|k| match k {
            0 | 10 => point(k as f64, &format!("N{k}"), true, vec![]),
            _ => point(
                k as f64,
                &format!("N{k}"),
                false,
                vec![r(
                    "R",
                    if k % 2 == 1 { [1.0, 0.0] } else { [0.0, 1.0] },
                    false,
                )],
            ),
        })
        .collect();
    let w6 = worked(&legs[1], &b6, &cx);
    assert_eq!(w6.axes[2].span.length, 10.0);
    assert_eq!(w6.axes[0].factor, 1.0);
    assert!(
        w6.notes.iter().any(|n| n.contains("within 4 panels")),
        "{w6:?}"
    );
}

/// A crossing diagonal (5 m, eccentric at both ends) crossed at its
/// middle by its partner away from a joint, held there along the plane
/// (local y). The partner pulling 30 % of its compression: held every
/// way, every axis over 2.5 m. Pulling 10 % (or pushed): v over 2.5 m
/// with one end eccentric and the crossover concentric (Eq. 3.7-6), the
/// axis out of the plane over 5 m with both ends eccentric (Eq. 3.7-7) —
/// Appendix B, Example 7. An unequal angle bolted by its long leg: not
/// held out of the plane at the crossing even pulled (Example 7's note).
#[test]
fn a_crossing_diagonal_pair() {
    let s = equal();
    let d = member("D1", s.clone(), 5.0, MemberClass::Crossing, true);
    let b = Bracing {
        run: vec![piece("D1", 0.0, 5.0)],
        length: 5.0,
        points: vec![
            point(0.0, "A", true, vec![]),
            point(2.5, "", false, vec![r("D2", [1.0, 0.0], true)]),
            point(5.0, "D", true, vec![]),
        ],
    };
    let by: HashMap<String, &Member> = HashMap::from([("D1".to_owned(), &d)]);
    let axial =
        |partner: f64| HashMap::from([("D1".to_owned(), -100e3), ("D2".to_owned(), partner)]);
    let pulled = axial(30e3);
    let held = worked(
        &d,
        &b,
        &Context {
            members: &by,
            adequate: None,
            axial: Some(&pulled),
        },
    );
    assert!(held.axes.iter().all(|a| a.span.length == 2.5), "{held:?}");
    for partner in [10e3, -20e3] {
        let a = axial(partner);
        let w = worked(
            &d,
            &b,
            &Context {
                members: &by,
                adequate: None,
                axial: Some(&a),
            },
        );
        // y: the displacement along z, out of the plane.
        assert_eq!(w.axes[0].span.length, 5.0);
        assert_eq!(w.axes[1].span.length, 2.5);
        assert_eq!(w.axes[2].span.length, 2.5);
        assert_eq!(w.axes[2].span.between[1], "the crossing");
        let c = capacity_worked(&d, None, Some(&w));
        let v = effective_slenderness(2.5 / radius(&s, s.i_min), Ends::OneEnd, Ends::None);
        let out = effective_slenderness(5.0 / radius(&s, s.iy), Ends::BothEnds, Ends::None);
        assert!((c.kl_r.unwrap() - v.max(out)).abs() < 1e-9, "{c:?}");
    }
    // An unequal angle bolted by its long leg.
    let mut u = member(
        "D1",
        angle(ohl_sections::Shape::UnequalAngle {
            h: 0.1,
            b: 0.065,
            t: 0.008,
            r: 0.01,
        }),
        5.0,
        MemberClass::Crossing,
        true,
    );
    u.design.connected_leg = Some(ConnectedLeg::Long);
    let w = worked(
        &u,
        &b,
        &Context {
            members: &by,
            adequate: None,
            axial: Some(&pulled),
        },
    );
    assert_eq!(w.axes[0].span.length, 5.0);
    assert!(w.notes.iter().any(|n| n.contains("long leg")));
}

/// A diagonal of two 1.5 m pieces held at its middle joint by a redundant
/// member along the plane: v over 1.5 m. The redundant's own KL/r above
/// 250: it does not count (C3.7.4), v over the whole 3 m, said.
#[test]
fn a_diagonal_held_by_a_redundant_member() {
    let s = equal();
    let mut pieces = vec![
        member("D1a", s.clone(), 1.5, MemberClass::Bracing, true),
        member("D1b", s.clone(), 1.5, MemberClass::Bracing, true),
    ];
    let b = Bracing {
        run: vec![piece("D1a", 0.0, 1.5), piece("D1b", 1.5, 3.0)],
        length: 3.0,
        points: vec![
            point(0.0, "A", true, vec![]),
            point(1.5, "M", false, vec![r("R", [1.0, 0.0], false)]),
            point(3.0, "D", true, vec![]),
        ],
    };
    let bracing: HashMap<String, Bracing> =
        HashMap::from([("D1a".to_owned(), b.clone()), ("D1b".to_owned(), b)]);
    for (thin, v) in [(false, 1.5), (true, 3.0)] {
        // The redundant gives its own lengths: a stocky or a slender one.
        let mut red = member(
            "R",
            angle(ohl_sections::Shape::EqualAngle {
                h: if thin { 0.02 } else { 0.06 },
                t: 0.003,
                r: 0.0,
            }),
            if thin { 3.0 } else { 1.0 },
            MemberClass::Redundant,
            true,
        );
        red.design.length_ratios = Some([1.0; 3]);
        pieces.truncate(2);
        pieces.push(red);
        let l = Lengths::new(&pieces, &bracing);
        let w = l.worked(&pieces[0], None).unwrap();
        assert_eq!(w.axes[2].span.length, v, "thin {thin}: {w:?}");
        assert_eq!(
            w.notes.iter().any(|n| n.contains("not counted as bracing")),
            thin
        );
    }
}

/// A member nothing holds (no member at either end, no support): twice
/// its length, said not checked (a mechanism unless the joints' bending
/// holds it). Held every way at one end only: a cantilever, twice. A
/// member giving its own lengths: none worked out.
#[test]
fn nothing_holds_it_and_given_lengths() {
    let s = equal();
    let m = member("M", s.clone(), 2.0, MemberClass::Bracing, false);
    let by: HashMap<String, &Member> = HashMap::from([("M".to_owned(), &m)]);
    let cx = Context {
        members: &by,
        adequate: None,
        axial: None,
    };
    let free = Bracing {
        run: vec![piece("M", 0.0, 2.0)],
        length: 2.0,
        points: vec![
            point(0.0, "A", false, vec![]),
            point(2.0, "B", false, vec![]),
        ],
    };
    let w = worked(&m, &free, &cx);
    assert!(w.axes.iter().all(|a| a.span.length == 4.0 && a.span.unheld));
    assert!(w.notes.iter().any(|n| n.contains("not checked")));
    let mut one = free.clone();
    one.points[0].support = true;
    let w = worked(&m, &one, &cx);
    assert!(
        w.axes
            .iter()
            .all(|a| a.span.length == 4.0 && a.span.free && !a.span.unheld)
    );
    let mut g = m.clone();
    g.design.length_ratios = Some([0.5; 3]);
    let set: HashMap<String, Bracing> = HashMap::from([("M".to_owned(), free)]);
    let list = [g];
    assert!(Lengths::new(&list, &set).worked(&list[0], None).is_none());
}

/// A section of the given values without a profile (y and z alike), f_y
/// 355 MPa.
fn plain(area: f64, i: f64) -> Section {
    Section {
        area,
        iy: i,
        iz: i,
        i_min: i,
        profile: None,
        properties: None,
        ..equal()
    }
}

/// An I section of 200 × 100 mm (web 6 mm, flanges 10 mm), S 355.
fn i_section() -> Section {
    angle(ohl_sections::Shape::ISection {
        h: 0.2,
        b: 0.1,
        tw: 0.006,
        tf: 0.01,
        r: 0.0,
    })
}

/// Member `id` of `l` m: a bracing member, its ends concentric.
fn bar(s: &Section, id: &str, l: f64) -> Member {
    member(id, s.clone(), l, MemberClass::Bracing, false)
}

/// A member of 6 m whose ends are held in its plane, sideways only at
/// joints 12 m apart (two such members in line, 0–6–12 m), and an
/// attachment point put on it at its middle, P: cut in two there, each
/// piece's `lk` the whole 6 m. `at_p`: what holds P; `cut`: the first
/// member in two pieces (else as drawn), `from_cut`: said to be so.
fn with_a_point(s: &Section, at_p: Vec<Restraint>, cut: bool, from_cut: bool) -> Capacity {
    let at = |id: &str, l: f64| bar(s, id, l);
    let plane = || vec![r("B", [1.0, 0.0], false)];
    let mut points = vec![
        point(0.0, "N0", true, vec![]),
        point(6.0, "N1", false, plane()),
        point(12.0, "N2", true, vec![]),
    ];
    let mut run = vec![piece("M2", 6.0, 12.0)];
    // What holds the points is short and stout.
    let mut list: Vec<Member> = [("M2", 6.0), ("B", 1.0), ("B2", 1.0)]
        .map(|(i, l)| at(i, l))
        .into();
    if cut {
        points.insert(1, point(3.0, "P", false, at_p));
        run.splice(0..0, [piece("M", 0.0, 3.0), piece("M-2", 3.0, 6.0)]);
        list.extend(["M", "M-2"].map(|id| {
            let mut m = at(id, 3.0);
            if from_cut {
                (m.lk, m.lk_from_cut) = (Some(6.0), true);
            }
            m
        }));
    } else {
        run.insert(0, piece("M", 0.0, 6.0));
        list.push(at("M", 6.0));
    }
    let b = Bracing {
        run,
        length: 12.0,
        points,
    };
    let set: HashMap<String, Bracing> = list.iter().map(|m| (m.id.clone(), b.clone())).collect();
    let lengths = Lengths::new(&list, &set);
    let of = |id: &str| {
        let m = list.iter().find(|m| m.id == id).unwrap();
        let w = lengths.worked(m, None);
        capacity_worked(m, None, w.as_ref())
    };
    let c = of("M");
    if cut {
        // Both pieces alike.
        assert_eq!(
            of("M-2").compression.unwrap().0,
            c.compression.as_ref().unwrap().0
        );
    }
    c
}

/// By hand, a member of 20 cm² and I 1000 cm⁴ about both axes (i =
/// √(1e-5/2e-3) = 70.7 mm): P held by nothing, 6 m in the plane and 12 m
/// sideways: λ = 12/0.0707 = 169.7, above C_c (105.4): π² · 200 GPa / λ² · 20 cm² = 137.1 kN —
/// the uncut member's; before, the 6 m kept (λ = 84.9) gave (1 − ½ (λ/C_c)²) f_y A = 480 kN. P held in the
/// plane too: 3 m and 12 m, the same as drawn in two there. An `lk` given
/// still wins: 6 m on every axis.
#[test]
fn a_member_cut_at_an_attachment_point_buckles_as_every_other() {
    let s = plain(20e-4, 1000e-8);
    let n = |c: Capacity| c.compression.unwrap().0;
    let uncut = n(with_a_point(&s, vec![], false, false));
    let cut = n(with_a_point(&s, vec![], true, true));
    assert!((cut - 137.08e3).abs() < 1e-3 * cut, "{cut}");
    assert_eq!(cut, uncut);
    let in_plane = || vec![r("B2", [1.0, 0.0], false)];
    let held = n(with_a_point(&s, in_plane(), true, true));
    assert_eq!(held, n(with_a_point(&s, in_plane(), true, false)));
    // The lengths themselves, about each axis, and free to twist.
    let lengths_at = |at_p: Vec<Restraint>| {
        let m = Member {
            lk: Some(6.0),
            lk_from_cut: true,
            ..bar(&s, "M", 3.0)
        };
        let b = Bracing {
            run: vec![
                piece("M", 0.0, 3.0),
                piece("M-2", 3.0, 6.0),
                piece("M2", 6.0, 12.0),
            ],
            length: 12.0,
            points: vec![
                point(0.0, "N0", true, vec![]),
                point(3.0, "P", false, at_p),
                point(6.0, "N1", false, vec![r("B", [1.0, 0.0], false)]),
                point(12.0, "N2", true, vec![]),
            ],
        };
        let set = HashMap::from([("M".to_owned(), b)]);
        let list = [m, bar(&s, "B", 1.0), bar(&s, "B2", 1.0), bar(&s, "B3", 1.0)];
        let w = Lengths::new(&list, &set).worked(&list[0], None).unwrap();
        [w.axes[0].span.length, w.axes[1].span.length, w.twist]
    };
    assert_eq!(lengths_at(vec![]), [12.0, 6.0, 6.0]);
    assert_eq!(lengths_at(in_plane()), [12.0, 3.0, 3.0]);
    // Held every way at P: the piece's own 3 m about every axis.
    let both = vec![r("B2", [1.0, 0.0], false), r("B3", [0.0, 1.0], false)];
    assert_eq!(lengths_at(both), [3.0, 3.0, 3.0]);
    // Given by hand: kept.
    let mut m = bar(&s, "M", 3.0);
    m.lk = Some(6.0);
    let given_ = n(capacity_worked(&m, None, None));
    assert!((given_ - 480.1e3).abs() < 1e-3 * given_, "{given_}");
    m.lk_from_cut = true;
    m.design.length_ratios = Some([0.5; 3]);
    assert!(given(&m));
    m.design.length_ratios = None;
    m.k = 0.8;
    assert!(given(&m));
}

/// The same on an I section, whose torsional buckling counts: the piece
/// twists over the 6 m between the points anything holds, not its own 3 m.
#[test]
fn a_cut_member_twists_as_the_whole() {
    let s = i_section();
    let n = |c: Capacity| c.compression.unwrap().0;
    let uncut = n(with_a_point(&s, vec![], false, false));
    assert!((n(with_a_point(&s, vec![], true, true)) - uncut).abs() < 1e-9 * uncut);
    let in_plane = || vec![r("B2", [1.0, 0.0], false)];
    assert_eq!(
        n(with_a_point(&s, in_plane(), true, true)),
        n(with_a_point(&s, in_plane(), true, false))
    );
}

/// The member of 6 m eccentric at both its ends, cut in two at its middle:
/// the end of its stretch in the plane is its own far end, not a point it
/// runs on through, so its piece is as slender as the member not cut
/// (2026-12-25). By hand, r = 70.7 mm: 6 m in the plane, L/r 84.9, eccentric
/// at both ends, KL/r = 60 + 0.5 × 84.9 = 102.4 (Eq. 3.7-7); with a point
/// inside a member at one end it would be 30 + 0.75 × 84.9 = 93.6.
#[test]
fn a_cut_members_far_end_is_an_end() {
    use crate::bracing::{End, whole_member};
    let s = plain(20e-4, 1000e-8);
    let piece = |id: &str| Member {
        lk: Some(6.0),
        lk_from_cut: true,
        ..member(id, s.clone(), 3.0, MemberClass::Bracing, true)
    };
    let b = Bracing {
        run: vec![
            self::piece("M", 0.0, 3.0),
            self::piece("M-2", 3.0, 6.0),
            self::piece("N", 6.0, 12.0),
        ],
        length: 12.0,
        points: vec![
            point(0.0, "N0", true, vec![]),
            point(3.0, "P", false, vec![]),
            point(6.0, "N1", false, vec![r("B", [1.0, 0.0], false)]),
            point(12.0, "N2", true, vec![]),
        ],
    };
    let list = [
        piece("M"),
        piece("M-2"),
        member("N", s.clone(), 6.0, MemberClass::Bracing, true),
    ];
    let members: HashMap<String, &Member> = list.iter().map(|m| (m.id.clone(), m)).collect();
    let cx = Context {
        members: &members,
        adequate: None,
        axial: None,
    };
    let whole = |id: &str| members[id].lk.filter(|_| members[id].lk_from_cut);
    assert_eq!(whole_member(&b, "M", whole), Some((0.0, 6.0)));
    assert_eq!(whole_member(&b, "N", whole), None);
    // In the plane (displacement along y: about z).
    let w = worked(&list[0], &b, &cx);
    let z = &w.axes[1];
    assert_eq!(z.span.length, 6.0);
    assert_eq!(z.span.ends, [End::Own(0), End::Piece("M-2".into(), 1)]);
    assert_eq!(z.ends, Some([(true, false), (true, false)]));
    let kl_r = effective_slenderness(z.length() / 0.5e-2_f64.sqrt(), Ends::BothEnds, Ends::None);
    assert!((kl_r - 102.43).abs() < 0.01, "{kl_r}");
    let w = worked(&list[1], &b, &cx);
    assert_eq!(
        w.axes[1].span.ends,
        [End::Piece("M".into(), 0), End::Own(1)]
    );
}
