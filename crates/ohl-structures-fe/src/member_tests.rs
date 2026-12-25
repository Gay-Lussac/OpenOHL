// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A member's own capacities, effective length and angle orientation, on
//! invented models.

use ohl_structures::LibraryItem;

use crate::{Loads, Model, Options, default_budget, member_usage, solve};

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1e-30)
}

const MATERIAL: &str = "[analysis]\nnonlinear = false\ncapacity = \"simple\"\n\
    [[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\nyield = \"355 MPa\"\n";

/// A bar from a pinned joint to a joint held along y and z, pulled or
/// pushed along x by `force` (N), its member written with `extra`.
fn bar(extra: &str) -> String {
    format!(
        "{MATERIAL}\
         [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"10 cm2\"\ni_min = \"20 cm4\"\n\
         [[node]]\nid = \"a\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"pinned\"\n\
         [[node]]\nid = \"b\"\npoint = [\"3 m\", \"0 m\", \"0 m\"]\nsupport = [\"y\", \"z\"]\n\
         [[member]]\nid = \"m\"\nnodes = [\"a\", \"b\"]\nsection = \"s\"\n{extra}"
    )
}

fn usage(text: &str, force: f64) -> (f64, String) {
    let m = Model::parse(text).unwrap_or_else(|e| panic!("{e}"));
    let loads = Loads {
        nodal: vec![crate::NodalLoad {
            node: 1,
            force: [force, 0.0, 0.0],
            moment: [0.0; 3],
        }],
        self_weight: 0.0,
        ..Default::default()
    };
    let o = Options {
        nonlinear: false,
        ..Options::default()
    };
    let s = solve(&m, &loads, &o, &default_budget()).unwrap();
    let u = member_usage(&m, &s, 0.9);
    (u[0].usage.unwrap(), u[0].governs.clone())
}

/// `capacity_tension` and `capacity_compression` replace the computed
/// capacities (a given compression the buckling too); `lk` replaces
/// k × length in the Euler load; absent, the computation is as before.
#[test]
fn member_capacities_and_effective_length_override_the_computed_ones() {
    let a = 10e-4;
    let fy = 355e6;
    let i = 20e-8;
    let e = 210e9;
    // Tension: area × yield, or the member's.
    let (u, _) = usage(&bar(""), 100e3);
    assert!(close(u, 100e3 / (0.9 * a * fy), 1e-12));
    let (u, g) = usage(&bar("capacity_tension = \"180 kN\"\n"), 100e3);
    assert!(close(u, 100e3 / (0.9 * 180e3), 1e-12), "{u}");
    assert!(g.ends_with("of 180.0 kN (given)"), "{g}");
    // Compression: the Euler load of k × L, of lk, or the member's.
    let euler = |kl: f64| std::f64::consts::PI.powi(2) * e * i / (kl * kl);
    let (u, g) = usage(&bar(""), -30e3);
    assert!(close(u, 30e3 / (0.9 * euler(3.0)), 1e-12), "{u}");
    assert!(g.contains("(buckling)"), "{g}");
    let (u, _) = usage(&bar("k = 0.8\n"), -30e3);
    assert!(close(u, 30e3 / (0.9 * euler(2.4)), 1e-12));
    let (u, _) = usage(&bar("lk = \"1.5 m\"\n"), -30e3);
    assert!(close(u, 30e3 / (0.9 * euler(1.5)), 1e-12));
    let (u, g) = usage(&bar("capacity_compression = \"95 kN\"\n"), -30e3);
    assert!(close(u, 30e3 / (0.9 * 95e3), 1e-12), "{u}");
    assert!(g.ends_with("of 95.0 kN (given)"), "{g}");
    // The tension capacity leaves compression alone, and the other way.
    let (u, _) = usage(&bar("capacity_tension = \"180 kN\"\n"), -30e3);
    assert!(close(u, 30e3 / (0.9 * euler(3.0)), 1e-12));
    // Units, and only valid values or known keys.
    let (u, _) = usage(&bar("capacity_tension = \"40.5 kip\"\n"), 100e3);
    assert!(
        close(u, 100e3 / (0.9 * 40.5 * 4448.2216152605), 1e-9),
        "{u}"
    );
    for bad in [
        "capacity_tension = \"0 kN\"\n",
        "capacity_compression = \"-5 kN\"\n",
        "lk = \"0 m\"\n",
        "capacity_tensoin = \"5 kN\"\n",
        "lk = \"3 kN\"\n",
    ] {
        assert!(Model::parse(&bar(bad)).is_err(), "{bad}");
    }
}

/// The member fields in a structure type file (`.ohls`): read by the
/// structure, given to the model.
#[test]
fn member_fields_in_a_structure_file() {
    let text = format!(
        "id = \"t\"\nname = \"t\"\nkind = \"lattice\"\n{}",
        bar(
            "lk = \"2 m\"\ncapacity_tension = \"150 kN\"\ncapacity_compression = \"60 kN\"\n\
             orientation = \"y+z+\"\ngroup = \"g\"\ndead_load_factor = 1.25\n"
        )
    );
    let t = ohl_structures::StructureType::parse(std::path::Path::new("t.ohls"), &text);
    assert!(t.is_ok(), "{:?}", t.err());
    let m = Model::from_structure_type(&text).unwrap();
    let b = &m.members[0];
    assert_eq!(
        (b.lk, b.capacity_tension, b.capacity_compression),
        (Some(2.0), Some(150e3), Some(60e3))
    );
    assert_eq!(b.reference, Some([0.0, 1.0, 0.0]));
    assert_eq!(b.dead_load_factor, Some(1.25));
}

/// A member's design data (version 4 / structure file 8): read in SI
/// units, the crossing partner resolved by id; a member without any has
/// none; an unknown key, a ratio of 0 or a missing partner refused.
#[test]
fn member_design_data_are_read() {
    use crate::design::{ConnectedLeg, Ends, MemberClass};
    let design = "[member.design]\nclass = \"crossing\"\ncrossing = \"n\"\n\
        length_ratios = [0.5, 0.5, 0.56]\nend_eccentricity = \"both_ends\"\n\
        end_restraint = \"one_end\"\nwidth_thickness = 10.2\nthickness = \"6 mm\"\nplies = 2\n\
        connected_leg = \"long\"\nedge_distance = \"25 mm\"\nend_distance = \"27 mm\"\n\
        spacing = \"50 mm\"\n\
        bolts = { diameter = \"16 mm\", hole = \"17.5 mm\", count = 3, shear_capacity = \"60.17 kN\", holes = 1 }\n";
    let other = "[[member]]\nid = \"n\"\nnodes = [\"b\", \"a\"]\nsection = \"s\"\n";
    let text = format!("{}{other}", bar(design));
    let m = Model::parse(&text).unwrap_or_else(|e| panic!("{e}"));
    let d = &m.members[0].design;
    assert_eq!(d.class, Some(MemberClass::Crossing));
    assert_eq!(d.crossing, Some(1));
    assert_eq!(d.length_ratios, Some([0.5, 0.5, 0.56]));
    assert_eq!(
        (d.end_eccentricity, d.end_restraint),
        (Some(Ends::BothEnds), Some(Ends::OneEnd))
    );
    assert_eq!(d.connected_leg, Some(ConnectedLeg::Long));
    assert!(close(d.thickness.unwrap(), 0.006, 1e-12));
    assert!(close(d.end_distance.unwrap(), 0.027, 1e-12));
    let b = d.bolts.unwrap();
    assert_eq!((b.count, b.shear_planes, b.holes), (3, 1, Some(1)));
    assert!(
        close(b.hole.unwrap(), 0.0175, 1e-12) && close(b.shear_capacity.unwrap(), 60170.0, 1e-12)
    );
    assert!(m.members[1].design.is_empty());
    // In a structure file too.
    let ohls = format!("id = \"t\"\nname = \"t\"\nkind = \"lattice\"\n{text}");
    let t = ohl_structures::StructureType::parse(std::path::Path::new("t.ohls"), &ohls);
    assert!(t.is_ok(), "{:?}", t.err());
    assert_eq!(
        Model::from_structure_type(&ohls).unwrap().members[0].design,
        *d
    );
    for (bad, says) in [
        (
            "[member.design]\nlength_ratios = [1, 0, 1]\n",
            "length_ratios",
        ),
        ("[member.design]\nunknown = 1\n", "unknown"),
        ("[member.design]\ncrossing = \"x\"\n", "no other member x"),
        ("[member.design]\ncrossing = \"m\"\n", "no other member m"),
    ] {
        let e = Model::parse(&bar(bad)).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
}

/// A frame cantilever along x of an unequal angle (iy = 100 cm4, iz = 400
/// cm4), loaded down at its tip: with its legs towards +y and +z the
/// local z is up and the bending about the local y (iy); towards +z and
/// −y the local y is up and the bending about z (iz). The tip deflection
/// is PL³/3EI of the axis the orientation gives.
#[test]
fn orientation_turns_the_bending_axis() {
    let model = |orientation: &str, iz: &str| {
        format!(
            "{MATERIAL}\
             [[section]]\nid = \"L\"\nmaterial = \"steel\"\narea = \"20 cm2\"\n\
             iy = \"100 cm4\"\niz = \"{iz}\"\nwy = \"20 cm3\"\nwz = \"40 cm3\"\n\
             [[node]]\nid = \"a\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n\
             [[node]]\nid = \"b\"\npoint = [\"2 m\", \"0 m\", \"0 m\"]\n\
             [[member]]\nid = \"m\"\nnodes = [\"a\", \"b\"]\nsection = \"L\"\nkind = \"frame\"\n\
             orientation = \"{orientation}\"\n"
        )
    };
    let tip = |text: &str| {
        let m = Model::parse(text).unwrap_or_else(|e| panic!("{e}"));
        let loads = Loads {
            nodal: vec![crate::NodalLoad {
                node: 1,
                force: [0.0, 0.0, -1e3],
                moment: [0.0; 3],
            }],
            self_weight: 0.0,
            ..Default::default()
        };
        let o = Options {
            nonlinear: false,
            ..Options::default()
        };
        solve(&m, &loads, &o, &default_budget())
            .unwrap()
            .displacements[1][2]
    };
    let pl3 = 1e3 * 8.0 / (3.0 * 210e9);
    let w = tip(&model("y+z+", "400 cm4"));
    assert!(close(w, -pl3 / 100e-8, 1e-9), "{w}");
    let w = tip(&model("z+y-", "400 cm4"));
    assert!(close(w, -pl3 / 400e-8, 1e-9), "{w}");
    // The default (reference global z: local y up) is the second.
    let plain = model("y+z+", "400 cm4").replace("orientation = \"y+z+\"\n", "");
    assert!(close(tip(&plain), -pl3 / 400e-8, 1e-9));
    // The mirror image of an unequal angle is refused, naming the fix;
    // an equal angle's legs are swapped.
    let e = Model::parse(&model("z+y+", "400 cm4")).unwrap_err();
    assert!(e.contains("give \"y+z+\""), "{e}");
    let equal = model("z+y+", "100 cm4").replace("wz = \"40 cm3\"", "wz = \"20 cm3\"");
    let m = Model::parse(&equal).unwrap();
    assert_eq!(m.members[0].reference, Some([0.0, 1.0, 0.0]));
    // A direction along the member, both along one line, or with a
    // reference too: refused.
    for (o, why) in [
        ("x+y+", "along the member"),
        ("y+y-", "parallel"),
        ("q+y+", "two directions"),
    ] {
        let e = Model::parse(&model(o, "400 cm4")).unwrap_err();
        assert!(e.contains(why), "{o}: {e}");
    }
    let both = model("y+z+", "400 cm4") + "reference = [0, 0, 1]\n";
    assert!(Model::parse(&both).unwrap_err().contains("not both"));
    // A roll turns the legs further (a correction, 2026-11-04): y+z+
    // turned a quarter is z+y-, its bending axes with it.
    let rolled = model("y+z+", "400 cm4") + "roll = \"90 deg\"\n";
    let w = tip(&rolled);
    assert!(close(w, -pl3 / 400e-8, 1e-9), "{w}");
}

/// A frame portal (two columns, a beam) under its own weight, with
/// `analysis` in its `[analysis]` table and `beam` on its beam.
fn portal(analysis: &str, beam: &str, nonlinear: bool) -> String {
    format!(
        "[analysis]\nnonlinear = {nonlinear}\n{analysis}\
         [[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n\
         [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"30 cm2\"\n\
         iy = \"800 cm4\"\niz = \"300 cm4\"\ntorsion = \"20 cm4\"\n\
         [[node]]\nid = \"a\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n\
         [[node]]\nid = \"b\"\npoint = [\"0 m\", \"0 m\", \"5 m\"]\n\
         [[node]]\nid = \"c\"\npoint = [\"6 m\", \"0 m\", \"5 m\"]\n\
         [[node]]\nid = \"d\"\npoint = [\"6 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n\
         [[member]]\nid = \"left\"\nnodes = [\"a\", \"b\"]\nsection = \"s\"\nkind = \"frame\"\n\
         [[member]]\nid = \"beam\"\nnodes = [\"b\", \"c\"]\nsection = \"s\"\nkind = \"frame\"\n{beam}\
         [[member]]\nid = \"right\"\nnodes = [\"c\", \"d\"]\nsection = \"s\"\nkind = \"frame\"\n"
    )
}

fn weight_solution(text: &str) -> (Model, crate::Solution) {
    let m = Model::parse(text).unwrap_or_else(|e| panic!("{e}"));
    let loads = Loads {
        nodal: Vec::new(),
        self_weight: 1.0,
        ..Default::default()
    };
    let o = Options {
        nonlinear: m.analysis.nonlinear,
        ..Options::default()
    };
    let s = solve(&m, &loads, &o, &default_budget()).unwrap();
    (m, s)
}

/// The dead-load factor multiplies the members' self-weight: factor 2
/// doubles every reaction, displacement and member force exactly (a
/// power of two: bit for bit), 1.35 to rounding, 1 written is no factor;
/// a member's own factor replaces the analysis's for it alone.
#[test]
fn dead_load_factor_scales_the_self_weight() {
    let (m1, s1) = weight_solution(&portal("", "", false));
    let (m2, s2) = weight_solution(&portal("dead_load_factor = 2.0\n", "", false));
    for (a, b) in s1.reactions.iter().zip(&s2.reactions) {
        assert_eq!(a.force.map(|f| 2.0 * f), b.force);
        assert_eq!(a.moment.map(|f| 2.0 * f), b.moment);
    }
    for (a, b) in s1.displacements.iter().zip(&s2.displacements) {
        assert_eq!(a.map(|f| 2.0 * f), *b);
    }
    assert_eq!(m2.weight(), 2.0 * m1.weight());
    assert_eq!(m2.steel_weight(), m1.weight());
    let (_, s) = weight_solution(&portal("dead_load_factor = 1.35\n", "", false));
    for (a, b) in s1.reactions.iter().zip(&s.reactions) {
        for k in 0..3 {
            assert!(close(b.force[k], 1.35 * a.force[k], 1e-12) || a.force[k].abs() < 1e-6);
        }
    }
    // 1 written changes nothing, also with P-Delta.
    for nonlinear in [false, true] {
        let (_, plain) = weight_solution(&portal("", "", nonlinear));
        let (_, one) = weight_solution(&portal("dead_load_factor = 1\n", "", nonlinear));
        assert_eq!(plain, one);
    }
    // The beam's own factor: the vertical reactions grow by its extra
    // weight (1.5 − 1) × w × 6 m, the columns' weight as before.
    let (m, s) = weight_solution(&portal(
        "dead_load_factor = 1.0\n",
        "dead_load_factor = 1.5\n",
        false,
    ));
    let w = 30e-4 * 7850.0 * ohl_core::units::STANDARD_GRAVITY;
    let total: f64 = s.reactions.iter().map(|r| r.force[2]).sum();
    let before: f64 = s1.reactions.iter().map(|r| r.force[2]).sum();
    assert!(
        close(total - before, 0.5 * w * 6.0, 1e-9),
        "{total} {before}"
    );
    assert!(close(m.weight(), w * (5.0 + 5.0 + 1.5 * 6.0), 1e-12));
    assert_eq!(m.dead_load_factor(&m.members[0]), 1.0);
    assert_eq!(m.dead_load_factor(&m.members[1]), 1.5);
    for bad in ["dead_load_factor = 0\n", "dead_load_factor = -1.2\n"] {
        assert!(Model::parse(&portal(bad, "", false)).is_err(), "{bad}");
        assert!(Model::parse(&portal("", bad, false)).is_err(), "{bad}");
    }
}

/// Pieces cut from member `arm` (6 m along x) at P: `p` where P is, `end`
/// where its far joint is, `more` on each piece.
fn cut_arm(p: [f64; 3], end: [f64; 3], more: &str) -> Result<Model, String> {
    let at = |[x, y, z]: [f64; 3]| format!("[\"{x} m\", \"{y} m\", \"{z} m\"]");
    Model::parse(&format!(
        "[[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\nyield = \"355 MPa\"\n\
         [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"20 cm2\"\ni_min = \"50 cm4\"\n\
         [[node]]\nid = \"A\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n\
         [[node]]\nid = \"P\"\npoint = {}\n[[node]]\nid = \"B\"\npoint = {}\nsupport = \"fixed\"\n\
         [[member]]\nid = \"arm\"\nnodes = [\"A\", \"P\"]\nsection = \"s\"\ncut_from = \"arm\"\n{more}\n\
         [[member]]\nid = \"arm-2\"\nnodes = [\"B\", \"P\"]\nsection = \"s\"\ncut_from = \"arm\"\n{more}\n",
        at(p),
        at(end)
    ))
}

/// The buckling length of a cut member follows its pieces (2026-12-25):
/// the whole 6 m wherever the joint lies on it, the new length when an end
/// moved, and both marked as not given; the joint moved off the line, the
/// length along the pieces, given to every axis (nothing holds the kink). A
/// length, a `k` or ratios in the file win. A newer file than this program
/// reads is refused by its version.
#[test]
fn a_cut_members_length_follows_its_pieces() {
    let lk = |m: Model| {
        m.members
            .iter()
            .map(|m| (m.lk, m.lk_from_cut))
            .collect::<Vec<_>>()
    };
    let read = |p, end, more: &str| lk(cut_arm(p, end, more).unwrap());
    let end = [6.0, 0.0, 0.0];
    for x in [3.0, 1.5] {
        assert_eq!(read([x, 0.0, 0.0], end, ""), [(Some(6.0), true); 2]);
    }
    assert_eq!(
        read([3.0, 0.0, 0.0], [8.0, 0.0, 0.0], ""),
        [(Some(8.0), true); 2]
    );
    // 3-4-5 on both sides: 10 m along the pieces, 74° bent.
    assert_eq!(read([3.0, 0.0, 4.0], end, ""), [(Some(10.0), false); 2]);
    let mid = [3.0, 0.0, 0.0];
    assert_eq!(read(mid, end, "lk = \"2 m\""), [(Some(2.0), false); 2]);
    assert_eq!(read(mid, end, "k = 0.5"), [(Some(3.0), false); 2]);
    // With ratios, which a code takes in place of k: the whole length.
    let ratios = "k = 0.5\ndesign = { length_ratios = [0.5, 0.5, 0.5] }";
    assert_eq!(read(mid, end, ratios), [(Some(6.0), false); 2]);
    // One piece and the joint deleted: what is left, its own length.
    let text = "[[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\n\
        [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"20 cm2\"\ni_min = \"50 cm4\"\n\
        [[node]]\nid = \"A\"\npoint = [0, 0, 0]\nsupport = \"fixed\"\n\
        [[node]]\nid = \"B\"\npoint = [3, 0, 0]\nsupport = \"fixed\"\n\
        [[member]]\nid = \"arm\"\nnodes = [\"A\", \"B\"]\nsection = \"s\"\ncut_from = \"arm\"\n";
    assert_eq!(lk(Model::parse(text).unwrap()), [(Some(3.0), true)]);
    let newer = format!("format = \"ohl-structure-model\"\nversion = 9\n{text}");
    assert!(Model::parse(&newer).unwrap_err().contains("version"));
}
