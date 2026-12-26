// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ASCE 10-97 check by hand: the tests of the core's code
//! (`ohl_structures_fe::asce10`, its own tests), moved with it
//! (2026-11-18) — the same data, the same values: a crossing diagonal and
//! the assumptions named, the standard's Examples 15 and 16, torsional
//! buckling by profile, the connection rules by hand, the six curves,
//! local buckling and the column curve. The plate checks' test moved with
//! them is in `joints`.

use crate::asce10::{
    capacity, column_stress, effective_slenderness, local_buckling_stress,
    torsional_flexural_radius, torsional_radius,
};
use crate::model::{
    Bolts, Condition, ConnectedLeg, EndConditions, Ends, Member, MemberClass, MemberDesign,
    MemberKind, Section, Source,
};

const E: f64 = 210e9;

/// One condition at both ends as OpenOHL works it out for a member
/// without connections: the member's flag when given (its "one end" the
/// first), else assumed (`assumed`).
fn resolve(given: Option<Ends>, assumed: bool) -> [Condition; 2] {
    let c = |value: bool, source: Source| Condition {
        value: Some(value),
        source,
        why: None,
    };
    match given {
        Some(Ends::None) => [c(false, Source::Member), c(false, Source::Member)],
        Some(Ends::BothEnds) => [c(true, Source::Member), c(true, Source::Member)],
        Some(Ends::OneEnd) => [
            Condition {
                value: None,
                source: Source::Member,
                why: None,
            },
            Condition {
                value: None,
                source: Source::Member,
                why: None,
            },
        ],
        None => [c(assumed, Source::Assumed), c(assumed, Source::Assumed)],
    }
}

/// A truss member `id` of `section`, `length` long between joints "a" and
/// "b", with `design` and the member's own end flags.
fn member(
    id: &str,
    section: Section,
    length: f64,
    design: MemberDesign,
    eccentricity: Option<Ends>,
) -> Member {
    Member {
        id: id.into(),
        kind: MemberKind::Truss,
        frame: false,
        design,
        section,
        length,
        k: 1.0,
        lk: None,
        lk_from_cut: false,
        capacity_tension: None,
        capacity_compression: None,
        joints: ["a".into(), "b".into()],
        conditions: EndConditions {
            eccentric: resolve(eccentricity, true),
            restrained: resolve(None, false),
            connected: [false; 2],
        },
        onto: [None, None],
    }
}

/// A section of the given values without a profile (the core's
/// `Section::elastic`): torsion constant `iy + iz`, minor second moment
/// the smaller.
fn elastic(area: f64, i: f64) -> Section {
    Section {
        area,
        iy: i,
        iz: i,
        j: 2.0 * i,
        i_min: i,
        wy: None,
        wz: None,
        e: E,
        g: E / 2.6,
        yield_strength: None,
        ultimate: None,
        tension: None,
        compression: None,
        moment_y: None,
        moment_z: None,
        profile: None,
        properties: None,
    }
}

/// A section of a library profile, its properties worked out.
fn profiled(shape: ohl_sections::Shape) -> (Section, ohl_sections::Properties) {
    let p = ohl_sections::Section {
        id: "p".into(),
        name: String::new(),
        description: String::new(),
        shape,
        material: None,
        given: ohl_sections::Given::default(),
    };
    let q = p.properties();
    let mut s = elastic(q.area, q.iy);
    s.iz = q.iz;
    s.i_min = q.iv;
    s.yield_strength = Some(355e6);
    s.properties = Some(q.clone());
    s.profile = Some(p);
    (s, q)
}

/// A crossing diagonal braced at mid-length (length ratios 0.5): with
/// its partner in tension its L/r is half its length over r_v; with
/// the partner compressed (or no partner) at least its whole length
/// over its smaller geometric radius, said in its assumptions. Each
/// missing datum is named; given data are not.
#[test]
fn crossing_diagonal_and_assumptions() {
    let mut s = elastic(10e-4, 50e-8);
    s.i_min = 20e-8;
    s.j = 100e-8;
    s.yield_strength = Some(355e6);
    let l = 18f64.sqrt();
    let d1 = member(
        "d1",
        s.clone(),
        l,
        MemberDesign {
            class: Some(MemberClass::Crossing),
            length_ratios: Some([0.5; 3]),
            ..MemberDesign::default()
        },
        Some(Ends::BothEnds),
    );
    let (ry, rv) = ((50e-8f64 / 10e-4).sqrt(), (20e-8f64 / 10e-4).sqrt());
    let braced = capacity(&d1, Some(true));
    let lr = 0.5 * l / rv;
    assert!(
        (braced.kl_r.unwrap() - effective_slenderness(lr, Ends::BothEnds, Ends::None)).abs() < 1e-9
    );
    assert!(
        !braced
            .compression_assumed
            .iter()
            .any(|a| a.contains("crossing"))
    );
    let free = capacity(&d1, Some(false));
    let lr = l / ry;
    assert!(
        (free.kl_r.unwrap() - effective_slenderness(lr, Ends::BothEnds, Ends::None)).abs() < 1e-9
    );
    assert!(
        free.compression_assumed
            .iter()
            .any(|a| a.contains("not in tension")),
        "{free:?}"
    );
    let whole = free.compression.unwrap().0;
    assert!(whole < braced.compression.unwrap().0);
    // Cut in two at a wire's point, each half keeps the whole's length as its
    // buckling length: as the whole, not the four times of half the length.
    let mut half = d1.clone();
    (half.length, half.lk) = (l / 2.0, Some(l));
    assert_eq!(capacity(&half, Some(false)).compression.unwrap().0, whole);
    // The partner without data: every assumption named.
    let mut d2 = member("d2", s, l, MemberDesign::default(), None);
    let bare = capacity(&d2, None);
    for a in ["length ratios 1", "both ends eccentric", "no bolts given"] {
        assert!(
            bare.compression_assumed.iter().any(|x| x.contains(a)),
            "{a}: {bare:?}"
        );
    }
    assert_eq!(bare.tension.as_ref().unwrap().1, "gross section, no holes");
    // Bolts counted 0: the holes only — the net section, no bolt check.
    d2.design.bolts = Some(Bolts {
        diameter: 0.016,
        hole: Some(0.0175),
        count: 0,
        shear_planes: 1,
        shear_capacity: Some(60e3),
        ultimate: None,
        holes: Some(1),
        grade: None,
    });
    d2.design.thickness = Some(0.006);
    d2.design.connected_leg = Some(ConnectedLeg::Both);
    let holes = capacity(&d2, None);
    // The given hole taken as punched: + 1.6 mm (3.10.1).
    let net = (10e-4 - (0.0175 + 0.0016) * 0.006) * 355e6;
    assert!(
        (holes.tension.as_ref().unwrap().0 - net).abs() < 1e-6,
        "{holes:?}"
    );
    assert!(
        holes
            .tension_assumed
            .iter()
            .any(|a| a.contains("no end bolts"))
    );
    // No yield strength: no capacity (the check falls back).
    let mut d1 = d1;
    d1.section.yield_strength = None;
    assert!(capacity(&d1, None).compression.is_none());
}

/// ASCE 10-97 Appendix B, Examples 15 and 16 (60° angles, inches and
/// ksi as printed): r_t 1.33 in, r_tf 1.21 in, KL/r_tf 88.8 and F_a
/// 26.7 ksi; with the mixed ends of Example 16 (r_t / K_t, K_t 0.5,
/// taking r_t 0.663 in as printed) K'/r_tf 0.878.
#[test]
fn standard_examples_15_and_16() {
    let rt = torsional_radius(3.68, 0.646, 172.0, 9.0 * 12.0);
    assert!((rt - 1.33).abs() < 0.005, "{rt}");
    let rps = (172.0f64 / 7.75).sqrt();
    let rtf = torsional_flexural_radius(rt, 2.40, 3.58, rps);
    assert!((rtf - 1.21).abs() < 0.01, "{rtf}");
    let kl_r = 9.0 * 12.0 / rtf;
    assert!((kl_r - 88.8).abs() < 0.2, "{kl_r}");
    let fa = column_stress(35.2, 29_000.0, kl_r);
    assert!((fa - 26.7).abs() < 0.05, "{fa}");
    let k = 1.0 / torsional_flexural_radius(0.663 / 0.5, 1.84, 2.71, 3.57);
    assert!((k - 0.878).abs() < 0.001, "{k}");
}

/// Torsional buckling by the profile: a short-legged I section braced
/// about both axes at mid-length but free to twist over its length
/// governs by L/r_t (3.9.4, said); a channel by L/r_tf (3.9.5); an
/// angle and a tube are not touched; a `general` profile is said not
/// checked.
#[test]
fn torsional_buckling_by_profile() {
    use ohl_sections::Shape;
    let with = |shape: Shape| {
        let (mut s, q) = profiled(shape);
        s.j = q.it.unwrap_or(q.iy + q.iz);
        let b = member(
            "b",
            s,
            4.0,
            MemberDesign {
                length_ratios: Some([0.25; 3]),
                ..MemberDesign::default()
            },
            Some(Ends::None),
        );
        (capacity(&b, None), q)
    };
    let i = Shape::ISection {
        h: 0.3,
        b: 0.3,
        tw: 0.006,
        tf: 0.006,
        r: 0.0,
    };
    let (c, q) = with(i.clone());
    let ips = q.iy + q.iz;
    let rt = torsional_radius(q.warping.unwrap(), q.it.unwrap(), ips, 4.0);
    assert!((c.kl_r.unwrap() - 4.0 / rt).abs() < 1e-9, "{c:?}");
    assert!(
        c.compression
            .as_ref()
            .unwrap()
            .1
            .contains("torsional, 3.9.4")
    );
    assert!(c.compression_assumed.iter().any(|a| a.contains("K_t 1")));
    let (c, _) = with(Shape::Channel {
        h: 0.3,
        b: 0.1,
        tw: 0.006,
        tf: 0.006,
        r: 0.0,
    });
    assert!(
        c.compression
            .as_ref()
            .unwrap()
            .1
            .contains("torsional-flexural, 3.9.5"),
        "{c:?}"
    );
    for shape in [
        Shape::EqualAngle {
            h: 0.1,
            t: 0.006,
            r: 0.0,
        },
        Shape::CircularHollow { d: 0.1, t: 0.003 },
    ] {
        let (c, q) = with(shape);
        assert!(!c.compression.as_ref().unwrap().1.contains("torsional"));
        assert!(
            !c.compression_assumed
                .iter()
                .any(|a| a.contains("torsional"))
        );
        let rv = (q.iv / q.area).sqrt();
        assert!((c.kl_r.unwrap() - 0.25 * 4.0 / rv).abs() < 1e-6, "{c:?}");
    }
    let (c, _) = with(Shape::General { h: 0.1, b: 0.1 });
    assert!(
        c.compression_assumed
            .iter()
            .any(|a| a.contains("torsional buckling not checked"))
    );
}

/// A crossing diagonal of two angles or of a channel that its partner does
/// not hold bends out of its plane over its whole length in the
/// torsional-flexural mode too (3.9.5). By hand, S 235, sharp corners, both
/// lengths halved by the crossing, F_a = 235 (1 − (L/r_tf)²/2C_c²) MPa, C_c =
/// π √(2 · 200 000/235) = 129.61:
/// - 2 L 80×40×6, gap 8, short legs out, 2 m: A 1 368 mm², r_t 34.442, r_z
///   16.812, u_0 25.965 mm; L/r_tf 125.53 (before 75.40, and 118.96 = L/r_z
///   governed): 170.71 kN (before 186.07);
/// - U 100×80×6, 2.5 m: A 1 488 mm², r_t 27.201, r_y 40.695, u_0 55.862 mm;
///   L/r_tf 104.81 (before 94.94; L/r_z 97.42): 235.35 kN (before 250.91).
///
/// Held by the partner, or no crossing: as before, 267.08 and 255.87 kN.
#[test]
fn an_unheld_diagonal_twists_and_bends_over_its_whole_length() {
    use ohl_sections::Shape;
    let two = Shape::DoubleAngle {
        h: 0.08,
        b: 0.04,
        t: 0.006,
        r: 0.0,
        gap: 0.008,
    };
    let channel = Shape::Channel {
        h: 0.1,
        b: 0.08,
        tw: 0.006,
        tf: 0.006,
        r: 0.0,
    };
    for (shape, length, slender, free, held) in [
        (two, 2.0, 125.527, 170.713e3, 267.078e3),
        (channel, 2.5, 104.810, 235.351e3, 255.865e3),
    ] {
        let (mut s, _) = profiled(shape);
        s.yield_strength = Some(235e6);
        let diagonal = |class| {
            let design = MemberDesign {
                class: Some(class),
                length_ratios: Some([0.5; 3]),
                ..MemberDesign::default()
            };
            member("d", s.clone(), length, design, Some(Ends::None))
        };
        let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-4, "{a} {b}");
        let d = diagonal(MemberClass::Crossing);
        for partner in [Some(false), None] {
            let c = capacity(&d, partner);
            near(c.l_r.unwrap(), slender);
            let (n, what) = c.compression.unwrap();
            near(n, free);
            assert!(what.contains("torsional-flexural, 3.9.5"), "{what}");
            let said = |a: &&String| a.contains("unbraced out of plane");
            assert_eq!(c.compression_assumed.iter().filter(said).count(), 1);
        }
        let n = |m: &Member, partner| capacity(m, partner).compression.unwrap().0;
        near(n(&d, Some(true)), held);
        let plain = n(&diagonal(MemberClass::Bracing), None);
        assert_eq!(n(&d, Some(true)).to_bits(), plain.to_bits());
        // k 0.5 in place of the ratios, whole and cut in two at a wire's
        // point (each half keeping k × the whole length).
        let mut k = d.clone();
        (k.design.length_ratios, k.k) = (None, 0.5);
        near(n(&k, Some(false)), free);
        (k.length, k.lk) = (length / 2.0, Some(length / 2.0));
        near(n(&k, Some(false)), free);
    }
}

/// The connection rules of ASCE 10-97 by hand, on an unequal angle
/// 100 × 60 × 8 mm (no root radius; f_y 355, f_u 510 MPa) bolted by
/// its short leg with three M16 bolts (pitch 50 mm, end distance 20
/// mm, 25 mm to the toe, no hole given):
/// - the hole: standard (16 + 1.6) taken as punched, + 1.6: 19.2 mm;
/// - the area: the long leg counted as 60 mm (3.10.2): A − 40 × 8 mm²;
/// - net section: (1216 − 320 − 19.2 × 8) mm² × 355 × 0.9 = 237.2 kN;
/// - block shear (Eq. 3.10-1): A_v = 8 (20 + 2 × 50 − 2.5 × 19.2) =
///   576 mm², A_t = 8 (25 − 9.6) = 123.2 mm², P = 0.6 × 576 × 510 +
///   123.2 × 355 = 219.99 kN;
/// - bearing on the bolt's f_u when lower (4.4): 3 × 1.5 × 300 × 16 ×
///   8 = 172.8 kN;
/// - bolt shear from f_ub alone on 0.6 of the gross area: 3 × 0.62 ×
///   300 × 0.6 × 201.06 = 67.31 kN;
/// - a leg of w/t above 25 said (3.7.1).
#[test]
fn connection_rules_by_hand() {
    let (mut s, q) = profiled(ohl_sections::Shape::UnequalAngle {
        h: 0.1,
        b: 0.06,
        t: 0.008,
        r: 0.0,
    });
    s.ultimate = Some(510e6);
    let mut b = member(
        "b",
        s,
        2.0,
        MemberDesign {
            connected_leg: Some(ConnectedLeg::Short),
            end_distance: Some(0.02),
            spacing: Some(0.05),
            edge_distance: Some(0.025),
            bolts: Some(Bolts {
                diameter: 0.016,
                hole: None,
                count: 3,
                shear_planes: 1,
                shear_capacity: None,
                ultimate: Some(300e6),
                holes: Some(1),
                grade: None,
            }),
            ..MemberDesign::default()
        },
        None,
    );
    let c = capacity(&b, None);
    let gross = std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
    let shear = 3.0 * 0.62 * 300e6 * 0.6 * gross;
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - shear).abs() < 1e-6, "{c:?}");
    assert_eq!(what, "bolt shear");
    // The bolts strong: bearing on the bolt's f_u, then block shear.
    b.design.bolts.as_mut().unwrap().shear_capacity = Some(1e6);
    let (t, what) = capacity(&b, None).tension.unwrap();
    assert!((t - 3.0 * 1.5 * 300e6 * 0.016 * 0.008).abs() < 1e-6, "{t}");
    assert_eq!(what, "bearing");
    b.design.bolts.as_mut().unwrap().ultimate = Some(800e6);
    let c = capacity(&b, None);
    let (t, what) = c.tension.clone().unwrap();
    let block = 0.6 * 576e-6 * 510e6 + 123.2e-6 * 355e6;
    assert!((t - block).abs() < 1e-3, "{c:?}");
    assert_eq!(what, "block shear");
    // Without the block shear's data: the net section, short leg.
    b.design.end_distance = None;
    let c = capacity(&b, None);
    let net = (q.area - 0.04 * 0.008 - 0.0192 * 0.008) * 355e6 * 0.9;
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - net).abs() < 1e-3, "{c:?}");
    assert_eq!(what, "net section");
    for n in [
        "standard hole",
        "holes punched",
        "block shear not checked (no end distance)",
    ] {
        assert!(
            c.tension_assumed.iter().any(|a| a.contains(n)),
            "{n}: {c:?}"
        );
    }
    // w/t: (100 − 8)/8 = 11.5 within 25; a 4 mm leg, 23, too; 3 mm, 31.
    assert!(c.limit.is_none());
    b.design.width_thickness = Some(31.0);
    assert!(
        capacity(&b, None)
            .limit
            .unwrap()
            .contains("w/t 31.0 above 25 (ASCE 10-97 3.7.1)")
    );
}

/// A member whose data gives no bolts or holes (O19 stage 5, the
/// decision of 2026-11-23, built 2026-11-24): a bolt hole in each leg of an
/// angle until the bolts are known — the default 20 mm bolt's standard
/// hole 21.6 mm, punched 23.2 mm; an unequal angle as bolted by its short
/// leg (its long leg counted as the short one), 0.9 for one leg bolted:
/// L100 × 60 × 8 with no root radius, A = 8 (100 + 60 − 8) = 1216 mm²,
/// counted 1216 − 40 × 8 = 896 mm², net 896 − 2 × 23.2 × 8 = 524.8 mm²,
/// × 355 MPa × 0.9 = 167.6736 kN. Another end's bolt (M16, 17.5 mm hole):
/// its hole, 896 − 2 × 19.1 × 8 = 590.4 mm², 188.6328 kN. A section that
/// is not an angle: the gross section, said.
#[test]
fn holes_in_each_leg_without_bolts() {
    let (s, q) = profiled(ohl_sections::Shape::UnequalAngle {
        h: 0.1,
        b: 0.06,
        t: 0.008,
        r: 0.0,
    });
    assert!((q.area - 1216e-6).abs() < 1e-12);
    let mut b = member("b", s, 2.0, MemberDesign::default(), None);
    let c = capacity(&b, None);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 524.8e-6 * 355e6 * 0.9).abs() < 1e-6, "{c:?}");
    assert_eq!(what, "net section");
    assert!(
        c.tension_assumed
            .iter()
            .any(|n| n.contains("21.6 mm hole in each leg (2 in the section; a 20 mm bolt")),
        "{c:?}"
    );
    assert!(
        c.tension_assumed
            .iter()
            .any(|n| n.starts_with("no bolts given: connection not checked")),
        "{c:?}"
    );
    // The other end's connection gives its bolts: their hole at this end.
    b.design.ends[1] = Some(crate::model::EndDesign {
        bolts: Some(crate::model::EndBolts {
            count: 2,
            diameter: Some(0.016),
            hole: Some(0.0175),
            ..Default::default()
        }),
        ..Default::default()
    });
    let c = capacity(&b, None);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 590.4e-6 * 355e6 * 0.9).abs() < 1e-6, "{c:?}");
    // The other end's holes in one section are not given either: two too
    // (2026-12-26; before, one, and this end was the weaker). Both alike.
    assert_eq!(what, "net section", "{c:?}");
    // Not an angle: the gross section, as before.
    let mut s = elastic(10e-4, 50e-8);
    s.yield_strength = Some(355e6);
    let c = capacity(&member("g", s, 2.0, MemberDesign::default(), None), None);
    let (t, what) = c.tension.unwrap();
    assert!((t - 355e3).abs() < 1e-6);
    assert_eq!(what, "gross section, no holes");
}

/// OpenOHL's default bolt sent with a member whose data gives no bolts
/// (2026-11-26, O19 stage 5, the decision of 2026-11-25): its hole in
/// each leg in place of the 20 mm bolt's. L 40 × 4 with no root radius, A =
/// 4 (80 − 4) = 304 mm², fy 355 MPa; a 12 mm bolt with a 13.5 mm hole sent:
/// punched 15.1 mm, net 304 − 2 × 15.1 × 4 = 183.2 mm², one leg bolted × 0.9
/// × 355 MPa = 58.5324 kN (the 20 mm bolt: 304 − 2 × 23.2 × 4 = 118.4 mm²,
/// 37.8288 kN). A default without a hole: its standard hole (4.1),
/// 12 + 1.6 + 1.6 = 15.2 mm. No diameter sent (the leg takes no library
/// bolt): the 20 mm bolt, OpenOHL's why said. The member's other end's bolt
/// still first.
#[test]
fn default_bolt_sent_for_holes_in_each_leg() {
    let (s, q) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.04,
        t: 0.004,
        r: 0.0,
    });
    assert!((q.area - 304e-6).abs() < 1e-12);
    let mut b = member("b", s, 1.5, MemberDesign::default(), None);
    let before = capacity(&b, None).tension.unwrap().0;
    assert!((before - 118.4e-6 * 355e6 * 0.9).abs() < 1e-6);
    b.design.default_bolt = Some(crate::model::DefaultBolt {
        diameter: Some(0.012),
        hole: Some(0.0135),
        why: "the largest bolt of the structure's library its 40 mm leg's usual gauge takes, M12"
            .into(),
    });
    let c = capacity(&b, None);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 183.2e-6 * 355e6 * 0.9).abs() < 1e-6, "{c:?}");
    assert_eq!(what, "net section");
    assert!(
        c.tension_assumed.iter().any(|n| n.contains(
            "13.5 mm hole in each leg (2 in the section; OpenOHL's default bolt, the largest \
             bolt of the structure's library its 40 mm leg's usual gauge takes, M12)"
        )),
        "{c:?}"
    );
    // No hole sent: the standard hole.
    b.design.default_bolt.as_mut().unwrap().hole = None;
    let c = capacity(&b, None);
    let (t, _) = c.tension.clone().unwrap();
    assert!(
        (t - (304e-6 - 2.0 * 0.0152 * 0.004) * 355e6 * 0.9).abs() < 1e-6,
        "{c:?}"
    );
    assert!(
        c.tension_assumed
            .iter()
            .any(|n| n.contains("M12, its standard hole (4.1)")),
        "{c:?}"
    );
    // No diameter: the plugin's own 20 mm bolt, OpenOHL's why said.
    b.design.default_bolt = Some(crate::model::DefaultBolt {
        diameter: None,
        hole: None,
        why: "its 40 mm leg's usual gauge takes no bolt of the structure's library".into(),
    });
    let c = capacity(&b, None);
    assert!((c.tension.clone().unwrap().0 - before).abs() < 1e-6);
    assert!(
        c.tension_assumed.iter().any(|n| n.contains(
            "a 20 mm bolt, the program's default (not the code's), and its standard hole (4.1); \
             no default bolt from OpenOHL: its 40 mm leg's usual gauge takes no bolt"
        )),
        "{c:?}"
    );
    // The other end's own bolt comes first.
    b.design.default_bolt = Some(crate::model::DefaultBolt {
        diameter: Some(0.012),
        hole: Some(0.0135),
        why: String::new(),
    });
    b.design.ends[1] = Some(crate::model::EndDesign {
        bolts: Some(crate::model::EndBolts {
            count: 2,
            diameter: Some(0.016),
            hole: Some(0.0175),
            ..Default::default()
        }),
        ..Default::default()
    });
    let c = capacity(&b, None);
    assert!(
        c.tension_assumed
            .iter()
            .any(|n| n.contains("the member's other end's 16 mm bolt")),
        "{c:?}"
    );
}

/// A built-up member's bearing at member level (O19 stage 5, the
/// decision of 2026-11-23, built 2026-11-24): two plies of 6 mm, 2 M18 in
/// double shear, f_u 370 MPa — one ply's thickness until the plate between
/// is defined, 2 × 1.5 × 370 MPa × 18 mm × 6 mm = 119.88 kN, said not on
/// the safe side; with the end bolted onto a plate of known thickness both
/// plies, 239.76 kN (the plate's own bearing in the joint checks).
#[test]
fn built_up_bearing_on_one_ply() {
    let mut s = elastic(20e-4, 50e-8);
    s.yield_strength = Some(355e6);
    s.ultimate = Some(370e6);
    let mut b = member(
        "b",
        s,
        2.0,
        MemberDesign {
            thickness: Some(0.006),
            plies: Some(2),
            connected_leg: Some(ConnectedLeg::Long),
            bolts: Some(Bolts {
                diameter: 0.018,
                hole: Some(0.020),
                count: 2,
                shear_planes: 2,
                shear_capacity: Some(1e6),
                ultimate: None,
                holes: Some(1),
                grade: None,
            }),
            ..MemberDesign::default()
        },
        None,
    );
    let c = capacity(&b, None);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 119.88e3).abs() < 1e-6, "{c:?}");
    assert_eq!(what, "bearing");
    assert!(
        c.tension_assumed
            .iter()
            .any(|n| n.starts_with("bearing on the plate between the 2 plies not checked")),
        "{c:?}"
    );
    // Both ends onto a plate of known thickness: both plies.
    let plate = crate::model::EndDesign {
        onto: Some(crate::model::Onto::Plate),
        onto_thickness: Some(0.010),
        ..Default::default()
    };
    b.design.ends = [Some(plate.clone()), Some(plate)];
    let (t, what) = capacity(&b, None).tension.unwrap();
    assert!((t - 239.76e3).abs() < 1e-6, "{t}");
    assert_eq!(what, "bearing");
}

/// The force per bolt of the minimum distances without an analysis (O44
/// L16's question 4, the decision of 2026-11-24): the smaller of the
/// bolt's design shear capacity and its bearing cap 1.5 f_u d t (4.4, f_u
/// the lower of the part's and the bolt's). M20 in a 5 mm leg, f_u 490
/// MPa, the bolt's capacity 94 kN a plane: bearing 1.5 × 490 × 20 × 5 =
/// 73.5 kN governs; end 1.2 × 73.5 kN / (490 MPa × 5 mm) = 36 mm (= 1.8
/// d; 1.3 d 26 mm), rolled edge 0.85 × 36 = 30.6 mm, sheared 32.1875 mm.
/// A 12 mm leg: bearing 176.4 kN, the shear 94 kN governs.
#[test]
fn force_without_analysis_by_hand() {
    use crate::asce10::{bearing_cap, bolt_minimums, bolt_shear, force_without_analysis};
    let shear = bolt_shear(0.020, 1, Some(94e3), None, None, None);
    let bearing = bearing_cap(0.020, 0.005, Some(490e6), Some(800e6));
    assert!((bearing.unwrap() - 73.5e3).abs() < 1e-6);
    let (p, basis) = force_without_analysis(shear, bearing);
    assert!((p.unwrap() - 73.5e3).abs() < 1e-6);
    assert!(basis.starts_with("the bolt's bearing cap in the part, ASCE 10-97 4.4"));
    let [end, _, edge] = bolt_minimums(0.020, 0.005, 490e6, p, false, false);
    assert!((end - 0.036).abs() < 1e-12, "{end}");
    assert!((edge - 0.0306).abs() < 1e-12, "{edge}");
    let [_, _, sheared] = bolt_minimums(0.020, 0.005, 490e6, p, false, true);
    assert!((sheared - (0.0306 + 0.0015875)).abs() < 1e-12);
    // The bolt's f_u lower than the part's: the bolt's.
    let low = bearing_cap(0.020, 0.005, Some(490e6), Some(400e6)).unwrap();
    assert!((low - 60e3).abs() < 1e-6);
    // A thick leg: the shear capacity governs.
    let (p, basis) = force_without_analysis(shear, bearing_cap(0.020, 0.012, Some(490e6), None));
    assert!((p.unwrap() - 94e3).abs() < 1e-6);
    assert!(basis.starts_with("the bolt's design shear capacity"));
    assert_eq!(force_without_analysis(None, None), (None, ""));
}

/// The six curves at L/r 100 and 150 (hand values).
#[test]
fn effective_slenderness_curves() {
    assert_eq!(effective_slenderness(100.0, Ends::None, Ends::None), 100.0);
    assert_eq!(
        effective_slenderness(100.0, Ends::OneEnd, Ends::None),
        105.0
    );
    assert_eq!(
        effective_slenderness(100.0, Ends::BothEnds, Ends::None),
        110.0
    );
    assert_eq!(
        effective_slenderness(150.0, Ends::BothEnds, Ends::None),
        150.0
    );
    assert!((effective_slenderness(150.0, Ends::None, Ends::OneEnd) - 142.9).abs() < 1e-9);
    assert!((effective_slenderness(150.0, Ends::None, Ends::BothEnds) - 138.45).abs() < 1e-9);
}

/// Local buckling for f_y 355 MPa: (w/t)_lim = 11.12, the linear
/// range to 20.06, then elastic.
#[test]
fn local_buckling() {
    let fy = 355e6;
    assert_eq!(local_buckling_stress(fy, E, 10.0), fy);
    let lim = 209.6 / 355f64.sqrt();
    let f = local_buckling_stress(fy, E, 14.0);
    assert!((f - (1.677 - 0.677 * 14.0 / lim) * fy).abs() < 1.0);
    let f = local_buckling_stress(fy, E, 25.0);
    assert!((f - 0.0332 * std::f64::consts::PI.powi(2) * E / 625.0).abs() < 1.0);
}

/// The column curve: C_c for f_y 355 MPa is 108.06; at KL/r 80
/// F_a = (1 − ½(80/107.4)²) f_y; at 150 the Euler stress.
#[test]
fn column_curve() {
    let fy = 355e6;
    let cc = std::f64::consts::PI * (2.0 * E / fy).sqrt();
    assert!((cc - 108.06).abs() < 0.01, "{cc}");
    let f = column_stress(fy, E, 80.0);
    assert!((f - (1.0 - 0.5 * (80.0 / cc).powi(2)) * fy).abs() < 1.0);
    let f = column_stress(fy, E, 150.0);
    assert!((f - std::f64::consts::PI.powi(2) * E / 22500.0).abs() < 1.0);
}

/// ASCE 10-97 4.5 by hand (the core's `bolt_rules` test, moved): M16
/// bolts in a 6 mm leg of f_u 510 MPa carrying P = 30 kN each: 1.2 P/(f_u
/// t) = 11.76 mm, 1.3 d = 20.8 mm, t + d/2 = 14 mm → e_min 20.8 mm; s_min =
/// 11.76 + 9.6 = 21.36 mm; sheared edge 0.85 × 20.8 + 1.5875 = 19.27 mm,
/// rolled 17.68 mm. At 60 kN the force term governs the end: 23.53 mm.
/// Redundant: the larger of 14 and 19.2 mm.
#[test]
fn asce10_minimums_by_hand() {
    use crate::asce10::bolt_minimums;
    let m = bolt_minimums(0.016, 0.006, 510e6, Some(30e3), false, true);
    assert!((m[0] - 0.0208).abs() < 1e-9, "{m:?}");
    assert!((m[1] - (1.2 * 30e3 / (510e6 * 0.006) + 0.0096)).abs() < 1e-9);
    assert!((m[2] - (0.85 * 0.0208 + 0.0015875)).abs() < 1e-9);
    let rolled = bolt_minimums(0.016, 0.006, 510e6, Some(30e3), false, false);
    assert!((rolled[2] - 0.85 * 0.0208).abs() < 1e-9);
    let heavy = bolt_minimums(0.016, 0.006, 510e6, Some(60e3), false, true);
    assert!((heavy[0] - 1.2 * 60e3 / (510e6 * 0.006)).abs() < 1e-9);
    let red = bolt_minimums(0.016, 0.006, 510e6, Some(60e3), true, true);
    assert!((red[0] - 0.0192).abs() < 1e-9);
}

/// The bolt's design shear capacity, the force basis of the minimum
/// distances without an analysis (third round, 2026-11-18; the core's
/// `bolt_shear_per_bolt` moved): 4.3.2's 0.62 f_u on 0.6 of the gross area
/// times the planes, bit for bit as the core worked it out; a given
/// capacity over it, the shank's when the threads are out; none without
/// either.
#[test]
fn asce10_bolt_shear_by_hand() {
    use crate::asce10::bolt_shear;
    let gross = std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
    let v = bolt_shear(0.016, 2, None, None, None, Some(800e6)).unwrap();
    assert_eq!(v.to_bits(), ((0.62 * 800e6 * 0.6 * gross) * 2.0).to_bits());
    assert_eq!(
        bolt_shear(0.016, 1, Some(60e3), None, None, Some(800e6)),
        Some(60e3)
    );
    assert_eq!(
        bolt_shear(0.016, 1, Some(60e3), Some(75e3), Some(false), None),
        Some(75e3)
    );
    assert_eq!(
        bolt_shear(0.016, 1, Some(60e3), Some(75e3), Some(true), None),
        Some(60e3)
    );
    assert_eq!(bolt_shear(0.016, 1, None, None, None, None), None);
}

/// A shift where only bars meet (2026-11-18), by hand: OpenOHL puts its
/// moment N·e in a truss's end forces as a uniform moment; ASCE 10-97's
/// plugin then checks the truss with it as a frame — the linear sum N /
/// N_c + M_y / M_y,c + M_z / M_z,c (the frames' rule). Invented: 1 000
/// mm², f_y 355 MPa, M_z,c = 2 kN m; 10 kN tension and 0.2 kN m about z
/// (−200 N m at its first end, +200 at its second): the moment adds
/// 0.2 / 2 = 10 % to its axial usage; without it the axial check alone.
#[test]
fn a_truss_with_the_moment_of_its_shift() {
    use crate::check::{member_usage, shifted};
    use crate::model::{Analysis, MemberForces};
    let mut s = elastic(1000e-6, 2e-6);
    s.yield_strength = Some(355e6);
    s.moment_y = Some(2e3);
    s.moment_z = Some(2e3);
    let m = member("T", s, 3.0, MemberDesign::default(), None);
    let plain = MemberForces {
        axial: 10e3,
        end_forces: [0.0; 12],
        slack: false,
        bowed: false,
        length: 3.0,
        span_load: [0.0; 3],
        lumped_load: [0.0; 3],
    };
    let mut bent = plain.clone();
    bent.end_forces[5] = -200.0;
    bent.end_forces[11] = 200.0;
    assert!(shifted(&m, &bent) && !shifted(&m, &plain));
    let a = Analysis {
        single_angle_moments: false,
        no_compression: false,
        redundant_force: None,
    };
    let u0 = member_usage(&a, &m, &plain, None, false, 1.0, None, None);
    let u1 = member_usage(&a, &m, &bent, None, false, 1.0, None, None);
    assert!(
        (u1.usage.unwrap() - u0.usage.unwrap() - 0.1).abs() < 1e-12,
        "{u0:?} {u1:?}"
    );
    assert!(u1.governs.contains("Mz 0.2 kN m of 2.0"), "{u1:?}");
    assert!(!u0.governs.contains("Mz"), "{u0:?}");
}

/// 2026-11-25 (C3.7.4: the bolt pattern's centroid beyond the connected
/// leg's centre line is not normal framing eccentricity; before, checked
/// as if it were, said NOT ON THE SAFE SIDE in the theory). An invented
/// L 80 × 8 (no root radius), 2.5 m, bolted by one leg at both ends: one
/// gauge line at 35 mm from the heel (within the 40 mm centre line) adds
/// nothing; at 55 mm, Δe = 15 mm beyond it bends the angle by P·Δe about
/// its principal axes (Δe/√2 along each for an equal angle), the stresses
/// at both axes' farthest fibres added, × 1/(1 − P/P_e) with P_e =
/// π² E A/(KL/r)², over F_y — added to the compression's usage.
#[test]
fn bolts_beyond_the_legs_centre_line_bend_the_angle() {
    use crate::check::member_usage;
    use crate::model::{Analysis, EndDesign, MemberForces};
    let (s, q) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.08,
        t: 0.008,
        r: 0.0,
    });
    let end = |g: f64| EndDesign {
        leg: Some(ConnectedLeg::Long),
        gauges: vec![g],
        ..EndDesign::default()
    };
    let with = |g: f64| {
        member(
            "D",
            s.clone(),
            2.5,
            MemberDesign {
                connected_leg: Some(ConnectedLeg::Long),
                ends: [Some(end(g)), Some(end(g))],
                ..MemberDesign::default()
            },
            Some(Ends::BothEnds),
        )
    };
    let a = Analysis {
        single_angle_moments: false,
        no_compression: false,
        redundant_force: None,
    };
    let f = MemberForces {
        axial: -40e3,
        end_forces: [0.0; 12],
        slack: false,
        bowed: false,
        length: 2.5,
        span_load: [0.0; 3],
        lumped_load: [0.0; 3],
    };
    let within = with(0.035);
    let c = capacity(&within, None);
    assert!(c.beyond_centre.is_none(), "{c:?}");
    let u_within = member_usage(&a, &within, &f, None, false, 1.0, None, None);
    let beyond = with(0.055);
    let c = capacity(&beyond, None);
    let b = c.beyond_centre.clone().expect("beyond the centre line");
    assert!((b.e - 0.015).abs() < 1e-12, "{b:?}");
    // By hand.
    let th = q.principal_angle;
    let (eu, ev) = (0.015 * th.cos(), -0.015 * th.sin());
    let per_n = ev.abs() / q.wel_u.unwrap() + eu.abs() / q.wel_v.unwrap();
    let kl_r = c.kl_r.unwrap();
    // (The standard's 200 GPa: 2026-12-24, before the steel's 210.)
    let pe = std::f64::consts::PI.powi(2) * 200e9 * q.area / (kl_r * kl_r);
    assert!((b.euler - pe).abs() < 1e-6 * pe, "{b:?} {pe}");
    let bend = 40e3 * per_n / ((1.0 - 40e3 / pe) * 355e6);
    let u = member_usage(&a, &beyond, &f, None, false, 1.0, None, None);
    let (cap, _) = c.compression.clone().unwrap();
    assert!(
        (u.usage.unwrap() - (40e3 / cap + bend)).abs() < 1e-9,
        "{u:?} {bend}"
    );
    assert!(
        (u.usage.unwrap() - u_within.usage.unwrap() - bend).abs() < 1e-9,
        "{u:?} {u_within:?}"
    );
    assert!(
        u.governs
            .contains("beyond the connected leg's centre line at a 15 mm"),
        "{u:?}"
    );
    // What it leaves out, said (never a pass).
    assert!(
        u.governs.contains("not on the safe side")
            && u.governs
                .contains("lateral-torsional buckling of the angle"),
        "{u:?}"
    );
    assert!(
        !u_within.governs.contains("lateral-torsional"),
        "{u_within:?}"
    );
    // Tension: unchanged (the curves are compression's).
    let t = MemberForces { axial: 40e3, ..f };
    assert_eq!(
        member_usage(&a, &beyond, &t, None, false, 1.0, None, None).usage,
        member_usage(&a, &within, &t, None, false, 1.0, None, None).usage
    );
}

/// The limits of `member-limits` (2026-11-26, O49) by hand on an L50×5
/// (no root radius), 2 m between its joints, every length ratio 1:
/// a leg's L/r against 150 (3.4), the same check's value; w/t (50 − 5)/5
/// = 9 against 25 (3.7.1); its thickness 5 mm against the suggested 3 mm
/// (3.3). A redundant's KL/r against 250, a member without a class
/// against 200 (other members, said), a tension-only member: the
/// thickness only.
#[test]
fn member_limits_by_hand() {
    use crate::limits::{
        ANGLE_W_T, LEG_SLENDERNESS, MEMBER_THICKNESS, OTHER_SLENDERNESS, REDUNDANT_SLENDERNESS,
        member_limits,
    };
    let (s, q) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.05,
        t: 0.005,
        r: 0.0,
    });
    let design = |class| MemberDesign {
        class,
        ..MemberDesign::default()
    };
    let mut m = member("m", s, 2.0, design(Some(MemberClass::Leg)), None);
    let c = capacity(&m, None);
    let l = member_limits(&m, &c);
    assert_eq!(l.len(), 3, "{l:?}");
    let r_v = (q.iv / q.area).sqrt();
    assert!(l[0].value >= 2.0 / r_v - 1e-9, "{l:?}");
    assert_eq!(Some(l[0].value), c.l_r);
    assert_eq!(l[0].maximum, Some(LEG_SLENDERNESS));
    assert!(l[0].compression);
    assert_eq!(l[0].clause, "ASCE 10-97 3.4 (leg members)");
    assert!((l[1].value - 9.0).abs() < 1e-12);
    assert_eq!(l[1].maximum, Some(ANGLE_W_T));
    assert_eq!(l[1].clause, "ASCE 10-97 3.7.1");
    assert!((l[2].value - 0.005).abs() < 1e-12);
    assert_eq!(l[2].minimum, Some(MEMBER_THICKNESS));
    assert!(!l[2].compression);
    m.design.class = Some(MemberClass::Redundant);
    let c = capacity(&m, None);
    let l = member_limits(&m, &c);
    assert_eq!(Some(l[0].value), c.kl_r);
    assert_eq!(l[0].maximum, Some(REDUNDANT_SLENDERNESS));
    m.design.class = None;
    let l = member_limits(&m, &capacity(&m, None));
    assert_eq!(l[0].maximum, Some(OTHER_SLENDERNESS));
    assert!(l[0].clause.contains("without a class taken so"), "{l:?}");
    m.kind = MemberKind::Tension;
    let l = member_limits(&m, &capacity(&m, None));
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].minimum, Some(MEMBER_THICKNESS));
}

/// The forces of a member carrying `axial` alone, N, `length` m long.
fn axial(axial: f64, length: f64) -> crate::model::MemberForces {
    crate::model::MemberForces {
        axial,
        end_forces: [0.0; 12],
        slack: false,
        bowed: false,
        length,
        span_load: [0.0; 3],
        lumped_load: [0.0; 3],
    }
}

/// The usage of `m` carrying `n`, N.
fn used(m: &Member, n: f64) -> crate::check::MemberUsage {
    let a = crate::model::Analysis {
        single_angle_moments: false,
        no_compression: false,
        redundant_force: None,
    };
    crate::check::member_usage(&a, m, &axial(n, m.length), None, false, 1.0, None, None)
}

/// A slenderness above the limit of 3.4 is marked (2026-12-21; before,
/// words after the usage alone): r = √(40 cm⁴ / 10 cm²) = 20 mm, 4.2 m
/// concentric at both ends, L/r = KL/r = 210 — above 200 for bracing and
/// a member without a class, above 150 for a leg, within 250 for a
/// redundant; in tension nothing is said.
#[test]
fn a_slenderness_above_the_limit_is_marked() {
    use crate::check::LIMIT_EXCEEDED;
    let mut s = elastic(10e-4, 40e-8);
    s.yield_strength = Some(355e6);
    let of = |class: Option<MemberClass>| {
        let d = MemberDesign {
            class,
            ..MemberDesign::default()
        };
        member("D", s.clone(), 4.2, d, Some(Ends::None))
    };
    for (class, words) in [
        (
            Some(MemberClass::Bracing),
            Some("KL/r 210 above 200 (bracing, ASCE 10-97 3.4)"),
        ),
        (
            None,
            Some("KL/r 210 above 200 (no class given: other members, ASCE 10-97 3.4)"),
        ),
        (
            Some(MemberClass::Leg),
            Some("L/r 210 above 150 (leg, ASCE 10-97 3.4)"),
        ),
        (Some(MemberClass::Redundant), None),
    ] {
        let u = used(&of(class), -5e3);
        assert!(u.usage.unwrap() < 1.0, "{u:?}");
        match words {
            Some(w) => assert!(
                u.governs.contains(&format!("{LIMIT_EXCEEDED} {w}")),
                "{}",
                u.governs
            ),
            None => assert!(!u.governs.contains(LIMIT_EXCEEDED), "{}", u.governs),
        }
        let pulled = used(&of(class), 5e3);
        assert!(!pulled.governs.contains(LIMIT_EXCEEDED), "{pulled:?}");
    }
}

/// A guy's design tension is at most 0.65 of its breaking strength (3.10.5,
/// 2026-12-21; before, A·f_y or the value given alone): 100 mm² of 1570
/// MPa break at 157 kN, 102.05 kN allowed; 51.025 kN use half of it. A
/// smaller value given on the member governs; without the ultimate
/// strength the limit is said not checked.
#[test]
fn a_guy_by_its_breaking_strength() {
    let mut s = elastic(100e-6, 1e-12);
    s.yield_strength = Some(1200e6);
    s.ultimate = Some(1570e6);
    let mut g = member("G", s, 20.0, MemberDesign::default(), None);
    g.kind = MemberKind::Cable;
    let u = used(&g, 51.025e3);
    assert!((u.usage.unwrap() - 0.5).abs() < 1e-12, "{u:?}");
    assert!(u.governs.contains("3.10.5"), "{}", u.governs);
    assert!(!u.governs.contains(crate::check::NOT_SAFE), "{}", u.governs);
    g.capacity_tension = Some(80e3);
    let u = used(&g, 40e3);
    assert!((u.usage.unwrap() - 0.5).abs() < 1e-12, "{u:?}");
    // The breaking strength given as the allowable: 0.65 of it governs.
    g.capacity_tension = Some(157e3);
    let u = used(&g, 51.025e3);
    assert!((u.usage.unwrap() - 0.5).abs() < 1e-12, "{u:?}");
    g.section.ultimate = None;
    let u = used(&g, 51.025e3);
    assert!((u.usage.unwrap() - 51.025 / 157.0).abs() < 1e-12, "{u:?}");
    assert!(
        u.governs.contains(crate::check::NOT_SAFE) && u.governs.contains("3.10.5"),
        "{}",
        u.governs
    );
}

/// Without a yield strength compression is checked by elastic buckling
/// alone: marked (2026-12-21; before, "simple check" in words).
#[test]
fn compression_without_a_yield_strength_is_marked() {
    let m = member(
        "D",
        elastic(10e-4, 40e-8),
        2.0,
        MemberDesign::default(),
        None,
    );
    let u = used(&m, -5e3);
    assert!(u.usage.unwrap() < 1.0);
    assert!(
        u.governs.contains(crate::check::NOT_SAFE) && u.governs.contains("column curve"),
        "{}",
        u.governs
    );
}

/// The column's modulus is ASCE 10-97's 200 GPa where the material gives
/// more (2026-12-24; before, the material's 210), by hand: L 100×10 (no
/// root radius), S 355, 3 m, concentric: A = 1 900 mm², r_v = 19.66 mm, KL/r
/// = 152.6 above C_c = π √(2 × 200 000/355) = 105.45: F_a = π² × 200 000 /
/// 152.6² = 84.8 MPa, 5 % below that of 210 GPa.
#[test]
fn the_standards_modulus_of_elasticity() {
    let (mut s, q) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.1,
        t: 0.010,
        r: 0.0,
    });
    let of = |s: &Section| {
        let m = member(
            "c",
            s.clone(),
            3.0,
            MemberDesign {
                length_ratios: Some([1.0; 3]),
                ..MemberDesign::default()
            },
            Some(Ends::None),
        );
        capacity(&m, None).compression.unwrap().0
    };
    let kl = 3.0 / (q.iv / q.area).sqrt();
    let want = std::f64::consts::PI.powi(2) * 200e9 / (kl * kl) * q.area;
    assert!((kl - 152.6).abs() < 0.1, "{kl}");
    assert!((of(&s) - want).abs() < 1e-6 * want, "{} {want}", of(&s));
    // A softer material keeps its own.
    s.e = 190e9;
    assert!((of(&s) - 0.95 * want).abs() < 1e-6 * want);
}

/// Five bolts in two gauge lines: the shear plane of the line with two
/// (which line has the third is not known; before, three), by hand: an L
/// 100×10 bolted by one leg, M16 in holes taken as 17.6 + 1.6 = 19.2 mm,
/// end distance 35, pitch 50, edge 30 mm, f_u 490, f_y 355 MPa: A_v = 10
/// (35 + 50 − 1.5 × 19.2) = 562 mm², A_t = 10 (30 − 9.6) = 204 mm²: 0.60 ×
/// 562 × 490 + 204 × 355 = 237.65 kN (with three on the line 328.2 kN).
#[test]
fn block_shear_of_an_odd_number_of_bolts() {
    let (mut s, _) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.1,
        t: 0.010,
        r: 0.0,
    });
    s.ultimate = Some(490e6);
    let m = member(
        "b",
        s,
        2.0,
        MemberDesign {
            connected_leg: Some(ConnectedLeg::Long),
            end_distance: Some(0.035),
            spacing: Some(0.050),
            edge_distance: Some(0.030),
            bolts: Some(Bolts {
                diameter: 0.016,
                hole: None,
                count: 5,
                shear_planes: 1,
                shear_capacity: Some(1e6),
                ultimate: Some(800e6),
                holes: Some(2),
                grade: None,
            }),
            ..MemberDesign::default()
        },
        None,
    );
    let (t, what) = capacity(&m, None).tension.unwrap();
    assert_eq!(what, "block shear");
    assert!((t - 237.648e3).abs() < 1.0, "{t}");
}

/// The nominal force of a redundant crossing member asks its partner for 20
/// % of that force, not of the member's own (2026-12-24): own compression
/// 1 kN, the partner in 0.5 kN of tension holds it (50 %); its nominal force
/// 2.5 % of 400 kN = 10 kN is not held (5 %).
#[test]
fn a_nominal_force_asks_its_partner_too() {
    let (s, _) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.06,
        t: 0.006,
        r: 0.0,
    });
    let m = member(
        "x",
        s,
        3.0,
        MemberDesign {
            class: Some(MemberClass::Crossing),
            length_ratios: Some([0.5; 3]),
            ..MemberDesign::default()
        },
        Some(Ends::None),
    );
    let a = crate::model::Analysis {
        single_angle_moments: false,
        no_compression: false,
        redundant_force: Some(0.025),
    };
    let u = |partner: f64| {
        crate::check::member_usage(
            &a,
            &m,
            &axial(-1e3, 3.0),
            Some(partner),
            false,
            1.0,
            Some(Ok(crate::model::Supported {
                member: "leg".into(),
                joint: "j".into(),
                force: 400e3,
                via_redundant: false,
            })),
            None,
        )
        .usage
        .unwrap()
    };
    let alone = capacity(&m, Some(false)).compression.unwrap().0;
    let held = capacity(&m, Some(true)).compression.unwrap().0;
    assert!(held > 1.1 * alone);
    assert!((u(0.5e3) - 10e3 / alone).abs() < 1e-9);
    assert!((u(2e3) - 10e3 / held).abs() < 1e-9);
}

/// Over 2 000 invented bars with bending: the usage does not jump where
/// the axial force changes its sign, and grows with it either way.
#[test]
fn nothing_jumps_where_the_axial_force_changes_sign() {
    let mut seed = 20_261_224u64;
    let mut next = |from: f64, to: f64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        from + (to - from) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let a = crate::model::Analysis {
        single_angle_moments: true,
        no_compression: false,
        redundant_force: None,
    };
    for k in 0..2000 {
        let h = next(0.05, 0.4);
        let b = h * next(0.4, 1.0);
        let t = h * next(0.045, 0.09);
        let (mut s, q) = profiled(match k % 4 {
            0 => ohl_sections::Shape::ISection {
                h,
                b,
                tw: t,
                tf: 1.5 * t,
                r: 0.0,
            },
            1 => ohl_sections::Shape::RectangularHollow { h, b, t },
            2 => ohl_sections::Shape::EqualAngle { h, t, r: 0.0 },
            _ => ohl_sections::Shape::UnequalAngle { h, b, t, r: 0.0 },
        });
        s.wy = q.wel_y;
        s.wz = q.wel_z;
        let l = next(0.5, 6.0);
        let mut m = member("f", s, l, MemberDesign::default(), None);
        m.kind = MemberKind::Frame;
        m.frame = true;
        let mut f = axial(0.0, l);
        for (i, w) in [(4, q.wel_y), (5, q.wel_z), (10, q.wel_y), (11, q.wel_z)] {
            f.end_forces[i] = next(-1.0, 1.0) * w.unwrap() * 355e6;
        }
        let at = |n: f64| {
            let mut f = f.clone();
            f.axial = n;
            crate::check::member_usage(&a, &m, &f, None, false, 1.0, None, None)
                .usage
                .unwrap()
        };
        let i = m.section.i_min;
        let small = 1e-7 * (m.section.area * 355e6).min(E * i / (l * l));
        let u0 = at(0.0);
        for n in [-small, small] {
            assert!(
                (at(n) - u0).abs() < 1e-4 * (1.0 + u0),
                "{k} {n} {} {u0}",
                at(n)
            );
            assert!(at(1e5 * n) >= at(n));
        }
    }
}

/// A frame member of given values (invented: 10 cm², S 235, 10 kN of
/// tension, 50 kN m about y) whose section gives no section modulus: the
/// moment is in no usage, so the result says it is not checked and what to
/// give (2026-12-25; before, 4.3 % and nothing said of the bending). With
/// W = 20 cm³, 50 of 4.7 kN m: counted, not said.
#[test]
fn bending_without_a_section_modulus_is_said() {
    let analysis = crate::model::Analysis {
        single_angle_moments: true,
        no_compression: false,
        redundant_force: None,
    };
    let used = |m: &Member, f: &crate::model::MemberForces| {
        crate::check::member_usage(&analysis, m, f, None, false, 1.0, None, None)
    };
    let mut s = elastic(1.0e-3, 40e-8);
    s.yield_strength = Some(235e6);
    let mut m = member("F", s, 2.0, MemberDesign::default(), None);
    m.kind = MemberKind::Frame;
    m.frame = true;
    let mut f = axial(10e3, 2.0);
    f.end_forces[4] = 50e3;
    f.end_forces[10] = -50e3;
    let said = "its bending about y (50.00 kN m) not checked (no section modulus or no yield \
                strength: give the section's)";
    let u = used(&m, &f);
    assert!((u.usage.unwrap() - 10.0 / 235.0).abs() < 1e-12, "{u:?}");
    let mark = u.governs.find("[not on the safe side:").expect("the mark");
    assert!(u.governs[mark..].contains(said), "{u:?}");
    assert!(!u.governs.contains("bending about z"), "{u:?}");
    m.section.wy = Some(20e-6);
    let u = used(&m, &f);
    assert!((u.usage.unwrap() - 10.0 / 235.0 - 50.0 / 4.7).abs() < 1e-9);
    assert!(!u.governs.contains("bending about y"), "{u:?}");
    // Without any resistance there is no usage, and still the words.
    m.section.wy = None;
    m.section.yield_strength = None;
    let u = used(&m, &f);
    assert_eq!(u.usage, None);
    assert!(u.governs.contains(said), "{u:?}");
}

/// An M16 of 20 kN 10 mm from the end and 8 mm from the edge of an 8 mm
/// part without an ultimate strength (invented): its distances against
/// the part of 4.5 that needs none, by hand 1.3 d = 20.8 mm (4.5-2; t +
/// d/2 = 16 mm, 4.5-3) and 0.85 × 20.8 + 1.5875 = 19.27 mm (4.5-7), and
/// the rest said, in a joint's bolt group and in a plate alike
/// (2026-12-25; before, no distance checked and nothing said of them).
#[test]
fn distances_without_an_ultimate_strength() {
    use crate::{groups, joints};
    let least = |c: &joints::Checked, what: &str| -> Option<(f64, f64)> {
        let x = c.checks.iter().find(|x| x.what.contains(what))?;
        assert!(x.distance, "{x:?}");
        Some((x.demand, x.resistance))
    };
    let near = |a: Option<(f64, f64)>, least: f64, there: f64| {
        let (d, r) = a.expect("the distance checked");
        assert!((d - least).abs() < 1e-9 && r == there, "{d} {r}");
    };
    let bolt = groups::Bolt {
        diameter: 0.016,
        hole: Some(0.0175),
        ultimate: Some(800e6),
        shear_capacity: None,
        shank: None,
        threads_in: None,
        grade: "8.8".into(),
        planes: 1,
        carries: vec!["D1".into()],
        at: [0.0, 0.0],
    };
    let ply = |redundant: bool| groups::Ply {
        part: "D1".into(),
        member: false,
        thickness: 0.008,
        fy: Some(355e6),
        fu: None,
        redundant,
        known: true,
    };
    let load = groups::Load {
        force: 20e3,
        ends: vec![Some(0.010)],
        sides: vec![Some(0.008)],
        ahead: vec![Some(0.030)],
    };
    let c = groups::bolt_checks(&bolt, &[ply(false)], &load);
    near(least(&c, "end distance"), 0.0208, 0.010);
    near(least(&c, "edge distance"), 0.85 * 0.0208 + 0.0015875, 0.008);
    assert!(
        !c.checks.iter().any(|x| x.what.contains("spacing")),
        "{c:?}"
    );
    let said = c.not_safe.join("; ");
    for w in [
        "bearing on D1 not checked (no ultimate strength)",
        "D1 without an ultimate strength: its end and edge distances compared with the bolt's \
         size and the thickness alone",
        "the spacing of its bolts not checked (Eq. 4.5-5)",
        "give the ultimate strength",
    ] {
        assert!(said.contains(w), "{w}: {said}");
    }
    // A redundant member's end and edge distances need no strength: the
    // larger of t + d/2 and 1.2 d = 19.2 mm (4.5-3, 4.5-4).
    let c = groups::bolt_checks(&bolt, &[ply(true)], &load);
    near(least(&c, "end distance"), 0.0192, 0.010);
    let said = c.not_safe.join("; ");
    assert!(
        !said.contains("end and edge") && said.contains("spacing"),
        "{said}"
    );
    // The plate of one member's bolts.
    let g = joints::BoltGroup {
        count: 1,
        diameter: 0.016,
        hole: Some(0.0175),
        bolt_ultimate: Some(800e6),
        lines: 1,
        per_line: 1,
        pitch: None,
        span: 0.0,
        end: [Some(0.010); 2],
        edge: Some(0.008),
        width: 0.060,
        width_words: "given".into(),
    };
    let plate = joints::PlateSteel {
        thickness: 0.008,
        fy: Some(355e6),
        fu: None,
    };
    let c = joints::bolted(&g, &plate, 20e3);
    near(least(&c, "end distance"), 0.0208, 0.010);
    near(least(&c, "edge distance"), 0.85 * 0.0208 + 0.0015875, 0.008);
    let said = c.not_safe.join("; ");
    for w in [
        "bearing on the plate not checked (no ultimate strength)",
        "block shear of the plate not checked",
        "the plate without an ultimate strength: its end and edge distances compared",
    ] {
        assert!(said.contains(w), "{w}: {said}");
    }
}

/// A truss (invented: 10 cm², S 235, 3 m, 10 kN of tension) under its own
/// weight and wind, 0.2 kN m about y and 0.1 about z, checked for its axial
/// force alone: with W_y = 20 cm³ and W_z = 10 cm³ the moments would add
/// 0.2/4.7 + 0.1/2.35 = 8.5 %; without W_y only z's 4.3 % is known, without
/// both nothing is (2026-12-25; before, a modulus not given counted as a
/// moment of nothing, and nothing said).
#[test]
fn a_truss_without_a_section_modulus_says_its_bending() {
    let analysis = crate::model::Analysis {
        single_angle_moments: false,
        no_compression: false,
        redundant_force: None,
    };
    let mut s = elastic(1.0e-3, 40e-8);
    s.yield_strength = Some(235e6);
    let mut m = member("T", s, 3.0, MemberDesign::default(), None);
    let mut f = axial(10e3, 3.0);
    f.lumped_load = [0.0, 0.1e3 * 8.0 / 9.0, 0.2e3 * 8.0 / 9.0];
    let mut said = |wy: Option<f64>, wz: Option<f64>| {
        (m.section.wy, m.section.wz) = (wy, wz);
        let u = crate::check::member_usage(&analysis, &m, &f, None, false, 1.0, None, None);
        assert!((u.usage.unwrap() - 10.0 / 235.0).abs() < 1e-12, "{u:?}");
        let mark = u.governs.find("[not on the safe side:").expect("the mark");
        u.governs[mark..].to_owned()
    };
    let w = said(Some(20e-6), Some(10e-6));
    assert!(
        w.contains("it would add 9 % (My 0.20, Mz 0.10 kN m along it)"),
        "{w}"
    );
    let w = said(None, Some(10e-6));
    assert!(
        w.contains(
            "it would add 4 % about the other axis, and what it would add about y is not known \
             (no section modulus or no yield strength: give the section's) (My 0.20, Mz 0.10 kN \
             m along it)"
        ),
        "{w}"
    );
    let w = said(None, None);
    assert!(
        w.contains("make it a frame to take them): what it would add about y and z is not known"),
        "{w}"
    );
}

/// What a plate's data does not let check is said not on the safe side,
/// never as a remark (2026-12-25), each with what to give: no pitch, no
/// edge along the force or beside it, no yield strength, compression
/// without a rule. And bearing on a leg whose steel is not known.
#[test]
fn what_a_plate_is_not_checked_for_is_said() {
    use crate::joints::{self, BoltGroup, PlateSteel};
    let g = BoltGroup {
        count: 4,
        diameter: 0.016,
        hole: Some(0.018),
        bolt_ultimate: Some(800e6),
        lines: 2,
        per_line: 2,
        pitch: Some(0.050),
        span: 0.060,
        end: [Some(0.040); 2],
        edge: Some(0.030),
        width: 0.120,
        width_words: "given".into(),
    };
    let steel = PlateSteel {
        thickness: 0.010,
        fy: Some(355e6),
        fu: Some(510e6),
    };
    let said = |g: &BoltGroup, s: &PlateSteel, n: f64, words: &str| {
        let c = joints::bolted(g, s, n);
        let w = c.not_safe.join("; ");
        assert!(w.contains(words), "{words}: {c:?}");
        assert!(
            !c.notes.iter().any(|n| n.contains("not checked")),
            "{:?}",
            c.notes
        );
    };
    assert!(joints::bolted(&g, &steel, 1e5).not_safe.is_empty());
    let no_pitch = BoltGroup {
        pitch: None,
        ..g.clone()
    };
    said(
        &no_pitch,
        &steel,
        1e5,
        "block shear of the plate not checked (no pitch)",
    );
    let no_side = BoltGroup {
        edge: None,
        ..g.clone()
    };
    said(
        &no_side,
        &steel,
        1e5,
        "towards its side edge not checked (the plate's side edge",
    );
    said(
        &no_side,
        &steel,
        1e5,
        "edge distance in the plate not checked",
    );
    let no_end = BoltGroup {
        end: [None; 2],
        ..g.clone()
    };
    said(
        &no_end,
        &steel,
        1e5,
        "block shear of the plate not checked (the plate's edge",
    );
    said(
        &no_end,
        &steel,
        1e5,
        "end distance in the plate not checked",
    );
    let no_fy = PlateSteel { fy: None, ..steel };
    said(
        &g,
        &no_fy,
        1e5,
        "net section of the plate not checked (no yield strength)",
    );
    said(&g, &steel, -1e5, "plate buckling not checked");
}

/// Bolts whose holes in one section are not given (2026-12-26): a hole in
/// each leg of the angle, by hand: L 60×6 with no root radius, A = 6 (120 −
/// 6) = 684 mm², two M16 in 17.5 mm holes, punched 19.1 mm, net 684 − 2 ×
/// 19.1 × 6 = 454.8 mm², one leg bolted × 0.9 × 355 MPa = 145.3086 kN
/// (before, one hole: 181.92 kN). Two gauge lines in one leg are said not
/// checked with what to give, in tension only; of one bolt they are not,
/// nor with the number given.
#[test]
fn a_hole_in_each_leg_where_the_number_is_not_given() {
    let (s, q) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.06,
        t: 0.006,
        r: 0.0,
    });
    assert!((q.area - 684e-6).abs() < 1e-12);
    let bolts = Bolts {
        diameter: 0.016,
        hole: Some(0.0175),
        count: 2,
        shear_planes: 1,
        shear_capacity: Some(1e6),
        ultimate: None,
        holes: None,
        grade: None,
    };
    let design = MemberDesign {
        bolts: Some(bolts),
        ..MemberDesign::default()
    };
    let mut b = member("b", s, 1.0, design, None);
    let said = |notes: &[String]| {
        notes.iter().any(|n| {
            n.starts_with("two gauge lines in a wide leg not checked") && n.contains("`holes`")
        })
    };
    let c = capacity(&b, None);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 454.8e-6 * 355e6 * 0.9).abs() < 1e-6, "{c:?}");
    assert_eq!(what, "net section");
    assert!(said(&c.tension_assumed), "{c:?}");
    assert!(!said(&c.compression_assumed), "{c:?}");
    // One bolt: the same holes, but it cannot be on two lines.
    b.design.bolts.as_mut().unwrap().count = 1;
    let c = capacity(&b, None);
    assert!((c.tension.clone().unwrap().0 - t).abs() < 1e-6, "{c:?}");
    assert!(!said(&c.tension_assumed), "{c:?}");
    // Given: as given, nothing said.
    b.design.bolts = Some(Bolts {
        holes: Some(1),
        ..bolts
    });
    let c = capacity(&b, None);
    let one = (684e-6 - 0.0191 * 0.006) * 355e6 * 0.9;
    assert!((c.tension.clone().unwrap().0 - one).abs() < 1e-6, "{c:?}");
    assert!(!said(&c.tension_assumed), "{c:?}");
}

/// An end whose bolt is in no library (2026-12-26): the member's three M16
/// (60 kN a plane) with the smaller number of the two, the one the end
/// gives, and the smaller number of shear planes: 1 × 1 × 60 kN (before,
/// the end's own numbers left out: 3 × 2 × 60 kN, more than the net
/// section). Said not on the safe side with the bolt and its joint, in
/// compression too; without bolts in the member's data, that its connection
/// is not checked.
#[test]
fn an_end_whose_bolt_is_in_no_library() {
    let (s, _) = profiled(ohl_sections::Shape::EqualAngle {
        h: 0.06,
        t: 0.006,
        r: 0.0,
    });
    let end = |count: u32| crate::model::EndDesign {
        bolt: Some("M99".into()),
        bolts: Some(crate::model::EndBolts {
            count,
            shear_planes: Some(1),
            ..Default::default()
        }),
        ..Default::default()
    };
    let bolts = Bolts {
        diameter: 0.016,
        hole: Some(0.0175),
        count: 3,
        shear_planes: 2,
        shear_capacity: Some(60e3),
        ultimate: Some(800e6),
        holes: Some(1),
        grade: None,
    };
    let design = MemberDesign {
        bolts: Some(bolts),
        ends: [None, Some(end(1))],
        ..MemberDesign::default()
    };
    let mut b = member("b", s, 0.5, design, None);
    let c = capacity(&b, None);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 60e3).abs() < 1e-6, "{c:?}");
    assert_eq!(what, "bolt shear at b");
    for notes in [&c.tension_assumed, &c.compression_assumed] {
        assert_eq!(
            notes
                .iter()
                .filter(|n| n.starts_with("bolt M99 at b is in no bolt library")
                    && n.contains("not checked")
                    && n.contains("(1 at this end, 3 in the member's data)")
                    && n.ends_with("`diameter`"))
                .count(),
            1,
            "{c:?}"
        );
    }
    // The end's number the larger: the member's own.
    b.design.ends[1] = Some(end(5));
    let (t, _) = capacity(&b, None).tension.unwrap();
    assert!((t - 180e3).abs() < 1e-6, "{t}");
    // No bolts in the member's data: not checked, said.
    b.design.bolts = None;
    let c = capacity(&b, None);
    assert!(
        c.tension_assumed.iter().any(|n| n.contains("bolt M99 at b")
            && n.contains("the member's data gives no bolts: this connection not checked")),
        "{c:?}"
    );
}
