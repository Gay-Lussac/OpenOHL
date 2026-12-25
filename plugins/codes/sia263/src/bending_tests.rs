// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Bending with axial force by hand (2026-12-24): the section where a bar
//! is bent most beside the stability formula (Table 7), lateral-torsional
//! buckling whatever the axial force (4.5.2.1), a class 4 angle's
//! eccentricity to its effective section, a crossing partner in as much
//! tension as the compression (Table 13, note 2), each end's own gauge;
//! and over many sections, that nothing jumps where the axial force
//! changes its sign.

use crate::check::{MemberUsage, member_usage, partner_holds};
use crate::model::{
    Analysis, Condition, EndConditions, EndDesign, Member, MemberClass, MemberDesign, MemberForces,
    MemberKind, Section, Source,
};
use crate::sia263;
use ohl_sections::Shape;

const E: f64 = 210e9;

/// A bar of `shape` (none: a section of given values alone, `like`'s), a
/// frame checked with its bending, `length` m, held at its ends.
fn bar(shape: Shape, fy: f64, length: f64) -> Member {
    let p = ohl_sections::Section {
        id: format!("{shape:?}"),
        name: String::new(),
        description: String::new(),
        shape,
        material: None,
        given: ohl_sections::Given::default(),
    };
    let q = p.properties();
    let c = Condition {
        value: Some(false),
        source: Source::Member,
        why: None,
    };
    Member {
        id: "B".into(),
        kind: MemberKind::Frame,
        frame: true,
        design: MemberDesign {
            length_ratios: Some([1.0; 3]),
            ..MemberDesign::default()
        },
        section: Section {
            area: q.area,
            iy: q.iy,
            iz: q.iz,
            j: q.it.unwrap_or(0.0),
            i_min: q.iv,
            wy: q.wel_y,
            wz: q.wel_z,
            e: E,
            g: E / 2.6,
            yield_strength: Some(fy),
            ultimate: Some(510e6),
            tension: None,
            compression: None,
            moment_y: None,
            moment_z: None,
            properties: Some(q),
            profile: Some(p),
        },
        length,
        k: 1.0,
        lk: None,
        lk_from_cut: false,
        capacity_tension: None,
        capacity_compression: None,
        joints: ["a".into(), "b".into()],
        conditions: EndConditions {
            eccentric: [c.clone(), c.clone()],
            restrained: [c.clone(), c],
            connected: [false; 2],
        },
        onto: [None, None],
    }
}

/// Its forces: axial `n`, the internal moments at its ends about y and z.
fn forces(n: f64, my: [f64; 2], mz: [f64; 2], length: f64) -> MemberForces {
    let mut e = [0.0; 12];
    e[0] = -n;
    e[6] = n;
    // In balance: M_y(x) = M_y,i + x F_z,i, M_z(x) = M_z,i − x F_y,i.
    e[4] = -my[0];
    e[10] = my[1];
    e[2] = (my[0] - my[1]) / length;
    e[8] = -e[2];
    e[5] = -mz[0];
    e[11] = mz[1];
    e[1] = (mz[1] - mz[0]) / length;
    e[7] = -e[1];
    MemberForces {
        axial: n,
        end_forces: e,
        slack: false,
        bowed: false,
        length,
        span_load: [0.0; 3],
        lumped_load: [0.0; 3],
    }
}

fn used(m: &Member, f: &MemberForces, partner: Option<f64>) -> MemberUsage {
    crate::params::set(crate::params::Params::default());
    let a = Analysis {
        single_angle_moments: true,
        no_compression: false,
        redundant_force: None,
    };
    member_usage(&a, m, f, partner, false, 1.0, None, None)
}

fn share(m: &Member, f: &MemberForces) -> f64 {
    used(m, f, None).usage.expect("a usage")
}

/// A square tube 200×200×8 (sharp corners), S 235, 4 m, bent the two ways
/// at its ends by 140 kN m, by hand: W_pl = (200³ − 184³)/4 = 442 624 mm³,
/// M_Rd = 235 × 442 624 / 1.05 = 99.063 kN m (40), A = 200² − 184² = 6 144
/// mm², N_Rd = 1 375.1 kN. The section at the ends (44), class 1: 20 /
/// 1 375.1 + 140 / 99.063 = 1.4278 under a compression of 20 kN, and
/// 140/99.063 = 1.4132 without one. (50) alone, with ω = 0.4, gives 0.585:
/// what was shown before.
#[test]
fn the_section_at_the_ends_of_a_bar_bent_two_ways() {
    let m = bar(
        Shape::RectangularHollow {
            h: 0.2,
            b: 0.2,
            t: 0.008,
        },
        235e6,
        4.0,
    );
    for (n, want) in [(-20e3, 1.427787), (0.0, 1.413242), (20e3, 1.427787)] {
        let f = forces(n, [140e3, -140e3], [0.0; 2], 4.0);
        let u = used(&m, &f, None);
        assert!((u.usage.unwrap() - want).abs() < 1e-5, "{n} {u:?}");
        if n < 0.0 {
            assert!(u.governs.contains("formula 44"), "{}", u.governs);
        }
    }
    // Bent one way (ψ = 1) the stability formula governs.
    let f = forces(-200e3, [50e3, 50e3], [0.0; 2], 4.0);
    let u = used(&m, &f, None);
    assert!(u.governs.contains("formula 50"), "{}", u.governs);
}

/// An I section 300×150×7.1×10.7 (no root radius), S 235, 6 m, 90 kN m at
/// one end and none at the other, without axial force, by hand (Annex B):
/// class 3, W_el = 533 266 mm³, η = 1.75 (ψ = 0), σ_cr,D from (91)–(93),
/// M_D,Rd = 75.1 kN m by (9) and (10) with α_D 0.49, far below M_Rd =
/// 119.35 kN m: 119.8 %. Without a compression and under a tension alike
/// (4.5.2.1); before, 90/119.35 = 75.4 %.
#[test]
fn lateral_torsional_buckling_without_a_compression() {
    let (h, b, tw, tf, l, fy) = (0.3, 0.15, 0.0071, 0.0107, 6.0, 235e6);
    let m = bar(
        Shape::ISection {
            h,
            b,
            tw,
            tf,
            r: 0.0,
        },
        fy,
        l,
    );
    let q = m.section.properties.clone().unwrap();
    let hw: f64 = h - 2.0 * tf;
    let iy = (b * h.powi(3) - (b - tw) * hw.powi(3)) / 12.0;
    let iz = (2.0 * tf * b.powi(3) + hw * tw.powi(3)) / 12.0;
    // Class 3: the web taken as compressed all over, 278.6/7.1 = 39.2, above
    // class 2's 38 (elastic modulus).
    let wel = iy / (h / 2.0);
    assert!((wel - 533_265.8e-9).abs() < 1e-10, "{wel}");
    let pi = std::f64::consts::PI;
    let sv = pi / (l * wel) * (E / 2.6 * q.it.unwrap() * E * iz).sqrt();
    let af = b * tf + tw * hw / 6.0;
    let i2 = (tf * b.powi(3) + hw / 6.0 * tw.powi(3)) / 12.0 / af;
    let sw = pi * pi * E * i2 / (l * l);
    let sigma = 1.75 * sv.hypot(sw);
    let lb = (fy / sigma).sqrt();
    let phi = 0.5 * (1.0 + 0.49 * (lb - 0.4) + lb * lb);
    let m_d = wel * fy / 1.05 / (phi + (phi * phi - lb * lb).sqrt());
    assert!((m_d - 75.13e3).abs() < 0.5e3, "{m_d}");
    let want = 90e3 / m_d;
    assert!(want > 1.1, "{want}");
    for n in [-1.0, 0.0, 1.0, 100.0, 50e3] {
        let u = used(&m, &forces(n, [90e3, 0.0], [0.0; 2], l), None);
        assert!((u.usage.unwrap() - want).abs() < 1e-4, "{n} {want} {u:?}");
        assert!(u.governs.contains("lateral-torsional"), "{n} {}", u.governs);
    }
}

/// A moment larger between the ends than at them: the section is checked
/// there. The tube above, 6 m, 20 kN/m along it, no end moments: q L²/8 =
/// 90 kN m of 99.063, N 50 of 1 375.1 kN.
#[test]
fn the_section_where_the_moment_is_largest() {
    let m = bar(
        Shape::RectangularHollow {
            h: 0.2,
            b: 0.2,
            t: 0.008,
        },
        235e6,
        6.0,
    );
    let mut f = forces(50e3, [0.0; 2], [0.0; 2], 6.0);
    f.lumped_load[2] = -20e3;
    let want = 50.0 / 1375.0857 + 90.0 / 99.06347;
    assert!((share(&m, &f) - want).abs() < 1e-6, "{want}");
    // In compression more: the moment grows with the bow (ω = 1).
    f.axial = -50e3;
    assert!(share(&m, &f) > want + 0.01);
    // A small load along a bar bent the two ways at its ends does not make
    // its end moment uniform: 0.4 × 60 + 0.9 of the load, not 60.
    let mut f = forces(-300e3, [60e3, -60e3], [0.0; 2], 6.0);
    f.lumped_load[2] = -200.0;
    let (_, st) = sia263::capacity(&m, None);
    let st = st.unwrap();
    let b = sia263::frame_moments(&st, &f);
    assert!((b.between[0].max(b.between[1]) - 900.0).abs() < 1e-9);
    let ax = &st.axes[0];
    let amp = 1.0 / (1.0 - 300e3 / ax.n_cr);
    let want50 = 300e3 / st.n_k + amp * (0.4 * 60e3 + 900.0) / ax.m_rd;
    let want44 = 300e3 / (6144e-6 * 235e6 / 1.05) + b.largest[0].max(b.largest[1]) / ax.m_rd;
    assert!((share(&m, &f) - want50.max(want44)).abs() < 1e-9);
}

/// A class 4 angle's eccentricity by hand: L 100×6 (no root radius), S
/// 355, bolted by one leg at 80 mm from the heel. b/t = 97/6 = 16.17, λ̄_P =
/// 16.17/(28.4 × 0.8136 × √0.426) = 1.0720, ρ = 0.9/1.0720 = 0.8396: legs
/// of 3 + 0.8396 × 97 = 84.44 mm, their centroid 23.33 mm from the heel
/// (the whole section's: 27.23). About v: (80 − 2 × 23.33)/√2 = 23.57 mm
/// (before, 12.55: the centroid moved the wrong way); about u, the axis of
/// symmetry: 80/√2 = 56.57 mm, whatever the centroid.
#[test]
fn a_class_4_angles_eccentricity_by_hand() {
    let mut m = bar(
        Shape::EqualAngle {
            h: 0.1,
            t: 0.006,
            r: 0.0,
        },
        355e6,
        1.5,
    );
    m.conditions
        .eccentric
        .iter_mut()
        .for_each(|c| c.value = Some(true));
    m.design.ends[0] = Some(EndDesign {
        gauges: vec![0.080],
        ..EndDesign::default()
    });
    m.design.ends[1] = m.design.ends[0].clone();
    let (_, st) = sia263::capacity(&m, None);
    let st = st.unwrap();
    assert_eq!(st.class, 4);
    let rho = 0.9 / ((97.0 / 6.0) / (28.4 * (235.0f64 / 355.0).sqrt() * 0.426f64.sqrt()));
    let he = 3.0 + rho * 97.0;
    let c = (he * 6.0 * he / 2.0 + (he - 6.0) * 6.0 * 3.0) / (6.0 * (2.0 * he - 6.0));
    assert!((c - 23.33).abs() < 0.01, "{c}");
    let e = (80.0 - 2.0 * c) / 2f64.sqrt() / 1000.0;
    assert!((e - 0.02357).abs() < 1e-5, "{e}");
    assert!((st.axes[1].e.abs() - e).abs() < 1e-9, "{:?}", st.axes[1]);
    assert!((st.axes[0].e.abs() - 0.080 / 2f64.sqrt()).abs() < 1e-9);
}

/// Each end bolted at its own gauge: the larger eccentricity counts,
/// whichever end has it (before, the first end's). L 100×10 (class 3), one
/// end at 45 mm, the other at 65 mm from the heel: about u 65/√2 = 45.96
/// mm.
#[test]
fn the_farther_gauge_of_the_two_ends() {
    let mut m = bar(
        Shape::EqualAngle {
            h: 0.1,
            t: 0.010,
            r: 0.0,
        },
        355e6,
        1.5,
    );
    m.conditions
        .eccentric
        .iter_mut()
        .for_each(|c| c.value = Some(true));
    let end = |g: f64| {
        Some(EndDesign {
            gauges: vec![g],
            ..EndDesign::default()
        })
    };
    let e = |m: &Member| {
        let (_, st) = sia263::capacity(m, None);
        st.unwrap().axes.map(|a| a.e.abs())
    };
    m.design.ends = [end(0.065), end(0.045)];
    let first = e(&m);
    m.design.ends = [end(0.045), end(0.065)];
    assert_eq!(first, e(&m));
    assert!((first[0] - 0.065 / 2f64.sqrt()).abs() < 1e-9, "{first:?}");
    // An end connected concentrically has no eccentricity.
    m.conditions.eccentric[1].value = Some(false);
    assert!((e(&m)[0] - 0.045 / 2f64.sqrt()).abs() < 1e-9);
}

/// A crossing diagonal is held out of the plane only by a partner in at
/// least as much tension (Table 13, note 2: "barres comprimées et tendues
/// identiques"); before, by any tension.
#[test]
fn a_crossing_partner_in_as_much_tension() {
    assert!(partner_holds(50e3, -50e3) && !partner_holds(49.9e3, -50e3));
    assert!(!partner_holds(0.0, 0.0) && !partner_holds(-1.0, -50e3));
    let mut m = bar(
        Shape::EqualAngle {
            h: 0.06,
            t: 0.006,
            r: 0.0,
        },
        355e6,
        3.0,
    );
    m.kind = MemberKind::Truss;
    m.frame = false;
    m.design.class = Some(MemberClass::Crossing);
    m.design.length_ratios = Some([0.5; 3]);
    let f = forces(-50e3, [0.0; 2], [0.0; 2], 3.0);
    let u = |p| used(&m, &f, p).usage.unwrap();
    // Unbraced over 3 m about its leg's axis: A 684 mm², I = 233 000 mm⁴.
    let (_, st) = sia263::capacity(&m, Some(false));
    let nk = st.unwrap().n_k;
    assert!((u(None) - 50e3 / nk).abs() < 1e-9);
    // Cut in two at a wire's point, each half with the whole's buckling
    // length: held by nothing over 3 m all the same.
    let mut half = m.clone();
    (half.length, half.lk) = (1.5, Some(3.0));
    let (_, of_half) = sia263::capacity(&half, Some(false));
    assert!((of_half.unwrap().n_k - nk).abs() < 1e-6 * nk);
    assert_eq!(u(Some(1e3)), u(None));
    assert_eq!(u(Some(49e3)), u(None));
    assert!(
        u(Some(50e3)) < 0.9 * u(None),
        "{} {}",
        u(Some(50e3)),
        u(None)
    );
}

/// A bent crossing diagonal that its partner does not hold is amplified by
/// its critical load out of the plane over its whole length, not by the one
/// of its half. RHS 200x200x8, 8 m, ratios 0.5: I = (200⁴ − 184⁴)/12 =
/// 37.814 · 10⁶ mm⁴, N_cr = π² · 210 000 · I/8000² = 1224.6 kN (before 4898
/// kN, over 4 m); 400 kN and 40 of 99.06 kN m: the bending's share 59.97 %
/// (before 43.97 %).
#[test]
fn an_unheld_diagonal_is_amplified_over_its_whole_length() {
    let mut m = bar(
        Shape::RectangularHollow {
            h: 0.2,
            b: 0.2,
            t: 0.008,
        },
        235e6,
        8.0,
    );
    m.design.class = Some(MemberClass::Crossing);
    m.design.length_ratios = Some([0.5; 3]);
    let f = forces(-400e3, [40e3, 40e3], [0.0; 2], 8.0);
    let bending = |partner: Option<f64>, held| {
        let (_, st) = sia263::capacity(&m, held);
        used(&m, &f, partner).usage.unwrap() - 400e3 / st.unwrap().n_k
    };
    let u = bending(None, None);
    assert!((u - 0.5997).abs() < 2e-4, "{u}");
    let u = bending(Some(400e3), Some(true));
    assert!((u - 0.4397).abs() < 2e-4, "{u}");
}

/// The same diagonal's chord is not held at the crossing against
/// lateral-torsional buckling, and an angle of class 4 has its bow over the
/// whole length: 3 m/200 (curve c) = 15 mm out of the plane, about u and v
/// × sin 45°: 10.61 mm (before 7.5 mm, over its half).
#[test]
fn an_unheld_diagonals_chord_and_bow() {
    let i = Shape::ISection {
        h: 0.2,
        b: 0.1,
        tw: 0.0056,
        tf: 0.0085,
        r: 0.0,
    };
    let lt = |ratio: f64, class, held| {
        let mut m = bar(i.clone(), 235e6, 6.0);
        m.design.class = class;
        m.design.length_ratios = Some([ratio; 3]);
        sia263::capacity(&m, held).1.unwrap().axes[0].lt.unwrap().0
    };
    let crossing = Some(MemberClass::Crossing);
    let (whole, half) = (lt(1.0, None, None), lt(0.5, None, None));
    assert!(half > 1.9 * whole);
    assert!((lt(0.5, crossing, Some(false)) - whole).abs() < 1e-6 * whole);
    assert!((lt(0.5, crossing, Some(true)) - half).abs() < 1e-6 * half);
    let mut m = bar(
        Shape::EqualAngle {
            h: 0.1,
            t: 0.006,
            r: 0.0,
        },
        355e6,
        3.0,
    );
    m.design.class = crossing;
    m.design.length_ratios = Some([0.5; 3]);
    let st = |held| sia263::capacity(&m, held).1.unwrap();
    let (free, held) = (st(Some(false)), st(Some(true)));
    assert_eq!(free.class, 4);
    for k in 0..2 {
        assert!(
            (free.axes[k].w0 - 0.015 * 0.5f64.sqrt()).abs() < 1e-6,
            "{free:?}"
        );
        assert!((held.axes[k].w0 - 0.0075).abs() < 1e-6, "{held:?}");
        assert!(free.axes[k].n_cr < held.axes[k].n_cr);
    }
}

/// Its torsional-flexural buckling bends out of the plane over the whole
/// length too (4.5.1.2, elastic theory). By hand, S 235, sharp corners, both
/// lengths halved by the crossing, curve c, λ_E = π √(210 000/235) = 93.91:
/// - 2 L 80×40×6, gap 8, short legs out, 2 m: A 1 368 mm², r_t 34.442, r_z
///   16.812, u_0 25.965 mm: λ 125.53 (before 75.40, and 118.96 about z
///   governed), χ 0.3737: 114.42 kN (before 123.44);
/// - U 100×80×6, 2.5 m: A 1 488 mm², r_t 27.201, r_y 40.695, u_0 55.862 mm:
///   λ 104.81 (before 94.94; 97.42 about z), χ 0.4758: 158.45 kN (before
///   172.70).
///
/// Held by the partner, or no crossing: as before, 202.17 and 177.71 kN.
#[test]
fn an_unheld_diagonal_twists_and_bends_over_its_whole_length() {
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
    for (shape, length, free, held) in [
        (two, 2.0, 114.420e3, 202.174e3),
        (channel, 2.5, 158.450e3, 177.705e3),
    ] {
        let mut d = bar(shape, 235e6, length);
        d.design.class = Some(MemberClass::Crossing);
        d.design.length_ratios = Some([0.5; 3]);
        let n = |m: &Member, partner| {
            let (c, _) = sia263::capacity(m, partner);
            c.compression.unwrap()
        };
        let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-4, "{a} {b}");
        for partner in [Some(false), None] {
            let (n, what) = n(&d, partner);
            near(n, free);
            assert!(what.contains("torsional-flexural (elastic)"), "{what}");
        }
        near(n(&d, Some(true)).0, held);
        let mut plain = d.clone();
        plain.design.class = Some(MemberClass::Bracing);
        assert_eq!(n(&d, Some(true)).0.to_bits(), n(&plain, None).0.to_bits());
        // k 0.5 in place of the ratios, whole and cut in two at a wire's
        // point (each half keeping k × the whole length).
        let mut k = d.clone();
        (k.design.length_ratios, k.k) = (None, 0.5);
        near(n(&k, Some(false)).0, free);
        (k.length, k.lk) = (length / 2.0, Some(length / 2.0));
        near(n(&k, Some(false)).0, free);
    }
}

/// A section of given values without a library profile: f_y W / γ_M1 and
/// the amplified moments of (50), as any other; what cannot be looked at is
/// said. W 100 cm³, S 235: 235 × 100 / 1.05 = 22.381 kN m; 10 kN m: 44.68 %
/// (before 42.55 %, without γ_M1).
#[test]
fn a_section_of_given_values_in_bending() {
    let mut m = bar(
        Shape::RectangularHollow {
            h: 0.2,
            b: 0.2,
            t: 0.008,
        },
        235e6,
        4.0,
    );
    m.section.profile = None;
    m.section.properties = None;
    m.section.wy = Some(100e-6);
    m.section.wz = Some(100e-6);
    let u = used(&m, &forces(0.0, [10e3, 10e3], [0.0; 2], 4.0), None);
    assert!((u.usage.unwrap() - 10.0 / 22.38095).abs() < 1e-6, "{u:?}");
    assert!(
        u.governs.contains("not on the safe side")
            && u.governs.contains("lateral-torsional buckling not checked"),
        "{}",
        u.governs
    );
    let u = share(&m, &forces(-400e3, [10e3, 10e3], [0.0; 2], 4.0));
    let (_, st) = sia263::capacity(&m, None);
    let st = st.unwrap();
    let want = 400e3 / st.n_k + 10.0 / 22.38095 / (1.0 - 400e3 / st.axes[0].n_cr);
    assert!((u - want).abs() < 1e-6, "{u} {want}");
    // Without a modulus its bending is said not checked.
    m.section.wy = None;
    let u = used(&m, &forces(0.0, [10e3, 10e3], [0.0; 2], 4.0), None);
    assert!(
        u.governs
            .contains("its bending about y (10.00 kN m) not checked"),
        "{}",
        u.governs
    );
}

/// A resistance given on a bent member takes the place of the code's in the
/// same formulas: 500 kN given, 100 kN and 40 kN m uniform on the tube.
#[test]
fn a_given_resistance_with_bending() {
    let mut m = bar(
        Shape::RectangularHollow {
            h: 0.2,
            b: 0.2,
            t: 0.008,
        },
        235e6,
        4.0,
    );
    m.capacity_compression = Some(500e3);
    let (_, st) = sia263::capacity(&m, None);
    let ax = st.unwrap().axes[0].clone();
    let want = 100.0 / 500.0 + 40.0 / 99.06347 / (1.0 - 100e3 / ax.n_cr);
    let u = share(&m, &forces(-100e3, [40e3, 40e3], [0.0; 2], 4.0));
    assert!((u - want).abs() < 1e-6, "{u} {want}");
    m.capacity_tension = Some(200e3);
    let u = share(&m, &forces(100e3, [40e3, 40e3], [0.0; 2], 4.0));
    assert!((u - (0.5 + 40.0 / 99.06347)).abs() < 1e-6, "{u}");
}

/// Numbers that look random, the same every run (a linear congruence).
struct Dice(u64);

impl Dice {
    fn next(&mut self, from: f64, to: f64) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        from + (to - from) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

/// Over 500 invented bars: the usage does not jump where the axial force
/// changes its sign (SIA 263 asks nothing there), is never below the
/// section's own at its ends (Table 7), and grows with the moments.
#[test]
fn nothing_jumps_where_the_axial_force_changes_sign() {
    let mut d = Dice(20_261_224);
    for k in 0..500 {
        let h = d.next(0.05, 0.4);
        let b = h * d.next(0.4, 1.0);
        let t = h * d.next(0.02, 0.09);
        let shape = match k % 6 {
            0 => Shape::ISection {
                h,
                b,
                tw: t,
                tf: 1.5 * t,
                r: 0.0,
            },
            1 => Shape::RectangularHollow { h, b, t },
            2 => Shape::Channel {
                h,
                b,
                tw: t,
                tf: 1.5 * t,
                r: 0.0,
            },
            3 => Shape::EqualAngle { h, t, r: 0.0 },
            4 => Shape::UnequalAngle { h, b, t, r: 0.0 },
            _ => Shape::RoundBar { d: b / 3.0 },
        };
        let l = d.next(0.5, 8.0);
        let mut m = bar(shape, d.next(235e6, 460e6), l);
        if k % 5 == 0 {
            m.section.profile = None;
            m.section.properties = None;
        }
        if k % 7 == 0 {
            m.conditions
                .eccentric
                .iter_mut()
                .for_each(|c| c.value = Some(true));
        }
        if k % 11 == 0 {
            m.capacity_compression = Some(0.3 * m.section.area * 235e6);
        }
        let fy = m.section.yield_strength.unwrap();
        let (mut ry, mut rz) = (
            m.section.wy.unwrap() * fy / 1.05,
            m.section.wz.unwrap() * fy / 1.05,
        );
        let my = [d.next(-1.0, 1.0) * ry, d.next(-1.0, 1.0) * ry];
        let mz = [d.next(-1.0, 1.0) * rz, d.next(-1.0, 1.0) * rz];
        let mut f = forces(0.0, my, mz, l);
        if k % 3 == 0 {
            f.lumped_load[2] = d.next(-1.0, 1.0) * ry * 8.0 / (l * l);
        }
        let at = |n: f64, f: &MemberForces| {
            let mut f = f.clone();
            f.axial = n;
            share(&m, &f)
        };
        let squash = m.section.area * fy;
        let u0 = at(0.0, &f);
        // (The bar's own scale: its critical load may be far below A f_y.)
        let i = m.section.i_min.max(1e-12);
        let small = 1e-7 * squash.min(E * i / (l * l));
        for n in [-small, small] {
            let u = at(n, &f);
            assert!((u - u0).abs() < 1e-3 * (1.0 + u0), "{k} {n} {u} {u0} {m:?}");
        }
        // The section at either end, with W no more than twice elastic.
        (ry, rz) = (2.0 * ry, 2.0 * rz);
        let n = -d.next(0.0, 0.5) * squash.min(5.0 * E * i / (l * l));
        let ends = (0..2)
            .map(|e| my[e].abs() / ry + mz[e].abs() / rz)
            .fold(0.0, f64::max);
        let u = at(n, &f);
        assert!(u >= ends + n.abs() / squash - 1e-9, "{k} {u} {ends}");
        // (Rising with the axial force, either way.)
        assert!(at(2.0 * n, &f) >= u && at(-2.0 * n, &f) >= at(-n, &f));
        assert!(at(-n, &f) >= u0 - 1e-9);
        // Larger moments, no smaller usage.
        let mut more = f.clone();
        for j in [1, 2, 4, 5, 7, 8, 10, 11] {
            more.end_forces[j] *= 1.1;
        }
        assert!(at(n, &more) >= u - 1e-9, "{k}");
    }
}

/// A section without a section modulus, a yield strength or an allowable
/// force: no usage, and what is not checked is still said (2026-12-25;
/// before, nothing).
#[test]
fn bending_without_any_resistance_is_said() {
    let mut m = bar(Shape::RoundBar { d: 0.03 }, 235e6, 2.0);
    let s = &mut m.section;
    (s.profile, s.properties) = (None, None);
    (s.yield_strength, s.ultimate, s.wy, s.wz) = (None, None, None, None);
    let u = used(&m, &forces(1e3, [2e3, 2e3], [0.0; 2], 2.0), None);
    assert_eq!(u.usage, None);
    assert!(
        u.governs.starts_with(
            "[not on the safe side: its bending about y (2.00 kN m) not checked (no section \
             modulus or no yield strength: give the section's)"
        ),
        "{u:?}"
    );
}

/// A truss of a section without a modulus, 0.2 kN m about y from the load
/// along it: what its bending would add is not known, and said so
/// (2026-12-25; before, nothing).
#[test]
fn a_truss_without_a_section_modulus_says_its_bending() {
    let mut m = bar(Shape::RoundBar { d: 0.03 }, 235e6, 2.0);
    (m.kind, m.frame) = (MemberKind::Truss, false);
    let s = &mut m.section;
    (s.profile, s.properties, s.wy, s.wz) = (None, None, None, None);
    let mut f = forces(10e3, [0.0; 2], [0.0; 2], 2.0);
    f.lumped_load = [0.0, 0.0, 0.2e3 * 8.0 / 4.0];
    let u = used(&m, &f, None);
    assert!(u.usage.is_some(), "{u:?}");
    let mark = u.governs.find("[not on the safe side:").expect("the mark");
    assert!(
        u.governs[mark..].contains(
            "make it a frame to take them): what it would add about y is not known (no section \
             modulus or no yield strength: give the section's) (My 0.20, Mz 0.00 kN m along it)"
        ),
        "{u:?}"
    );
}
