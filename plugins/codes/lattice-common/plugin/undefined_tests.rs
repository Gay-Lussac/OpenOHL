// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is not a number, infinite or nothing never looks like a pass
//! (2026-12-26). Each value sent with a member, a plate, a weld, a bolt
//! group and a bend is put in turn to not a number and to 0 (a force or a
//! moment: to infinite, a length of a member to 0 too), everything else as
//! it was (all invented): a usage up to 100 % is then only taken when
//! something is said not on the safe side that was not said before, or
//! when the value is one of the few whose absence is on the safe side (the
//! lists of [`FINE`]). Both plugins' tests take this file in
//! (`#[path]`), so `crate` is the plugin.

use crate::bends::{self, Bend, BendLoad};
use crate::check::member_usage;
use crate::groups::{self, Bolt, BoltTension, Group, GroupTension, Load, Ply, Tee};
use crate::joints::{self, BoltGroup, Checked, Extra, PlateSteel, WeldInput, WeldKind};
use crate::model::{
    Analysis, Bolts, Condition, EndConditions, Member, MemberDesign, MemberForces, MemberKind,
    Section, Source,
};
use ohl_sections::Shape;

/// What a result says: its usage and its marks not on the safe side.
type Said = (Option<f64>, String);

/// A value of `T` put to `x`.
type Put<T> = (&'static str, fn(&mut T, f64));

/// The values that may be 0 with a pass and no new mark: of what (a part
/// of its name), the value, why.
const FINE: &[(&str, &str, &str)] = &[
    ("in tension", "I", "nothing buckles"),
    ("in tension", "E", "nothing buckles"),
    ("", "W", "a truss without moments; with them it is said"),
    ("", "the end distance", "refused in a file: above 0"),
    ("", "the edge distance", "refused in a file: above 0"),
    ("", "the pitch", "refused in a file: above 0"),
    (
        "",
        "the hole",
        "refused in a file: no smaller than the bolt",
    ),
    ("", "the bolts' strength", "refused in a file: above 0"),
    ("", "the bolt's strength", "refused in a file: above 0"),
    ("", "a ply's f_y", "read by no check of a ply"),
    ("", "the plates' thickness", "refused in a file: above 0"),
    ("a plate", "the span", "one line of bolts: the usage rises"),
    (
        "a bolt group",
        "a flange's edge",
        "the bolt on its edge: it pries more",
    ),
    (
        "a bolt group",
        "a plate's edge",
        "the bolt on its edge: it pries more",
    ),
];

/// The passes nothing is said of, `what` swept from `base` over `puts`.
fn sweep<T: Clone>(
    what: &str,
    base: &T,
    puts: &[Put<T>],
    with: &[f64],
    said: impl Fn(&T) -> Said,
    out: &mut Vec<String>,
) {
    let before = said(base);
    if !before.0.is_some_and(|u| u > 0.0 && u <= 1.0) {
        out.push(format!("{what}: the case itself must pass: {before:?}"));
        return;
    }
    for (name, put) in puts {
        for x in with {
            let mut t = base.clone();
            put(&mut t, *x);
            let after = said(&t);
            let passes = after.0.is_some_and(|u| u <= 1.0);
            let fine = *x == 0.0
                && FINE
                    .iter()
                    .any(|(of, value, _)| what.contains(of) && value == name);
            if passes && after.1 == before.1 && !fine {
                out.push(format!(
                    "{what}: {name} = {x}: {:.4} ({:.4} before)",
                    after.0.unwrap_or(f64::NAN),
                    before.0.unwrap_or(f64::NAN)
                ));
            }
        }
    }
}

const ALL: &[f64] = &[f64::NAN, 0.0];
const LOADS: &[f64] = &[f64::NAN, f64::INFINITY];

fn bar(shape: Shape, kind: MemberKind) -> Member {
    let p = ohl_sections::Section {
        id: "p".into(),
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
        kind,
        frame: kind == MemberKind::Frame,
        design: MemberDesign {
            length_ratios: Some([1.0; 3]),
            thickness: Some(0.010),
            bolts: Some(Bolts {
                diameter: 0.020,
                hole: Some(0.022),
                count: 3,
                shear_planes: 1,
                shear_capacity: Some(120e3),
                ultimate: Some(800e6),
                holes: Some(1),
                grade: None,
            }),
            end_distance: Some(0.040),
            edge_distance: Some(0.035),
            spacing: Some(0.070),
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
            e: 210e9,
            g: 81e9,
            yield_strength: Some(355e6),
            ultimate: Some(490e6),
            tension: None,
            compression: None,
            moment_y: None,
            moment_z: None,
            properties: Some(q),
            profile: Some(p),
        },
        length: 2.0,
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

/// A member, its forces and the case's strength factor.
type Loaded = (Member, MemberForces, f64);

fn member_said((m, f, strength): &Loaded) -> Said {
    let a = Analysis {
        single_angle_moments: true,
        no_compression: false,
        redundant_force: None,
    };
    let u = member_usage(&a, m, f, None, false, *strength, None, None);
    let mark = u
        .governs
        .find("[not on the safe side:")
        .map_or(String::new(), |i| u.governs[i..].to_owned());
    (u.usage, mark)
}

const SECTION: &[Put<Loaded>] = &[
    ("area", |t, x| t.0.section.area = x),
    ("I", |t, x| {
        let s = &mut t.0.section;
        (s.iy, s.iz, s.i_min) = (x, x, x);
    }),
    ("W", |t, x| {
        let s = &mut t.0.section;
        (s.wy, s.wz) = (Some(x), Some(x));
    }),
    ("E", |t, x| t.0.section.e = x),
    ("f_y", |t, x| t.0.section.yield_strength = Some(x)),
    ("f_u", |t, x| t.0.section.ultimate = Some(x)),
    ("strength factor", |t, x| t.2 = x),
    ("the bolts' diameter", |t, x| {
        t.0.design.bolts.as_mut().unwrap().diameter = x
    }),
    ("the bolts' shear capacity", |t, x| {
        t.0.design.bolts.as_mut().unwrap().shear_capacity = Some(x)
    }),
    ("the connected thickness", |t, x| {
        t.0.design.thickness = Some(x)
    }),
    ("the end distance", |t, x| t.0.design.end_distance = Some(x)),
    ("the edge distance", |t, x| {
        t.0.design.edge_distance = Some(x)
    }),
    ("the pitch", |t, x| t.0.design.spacing = Some(x)),
];

const FORCES: &[Put<Loaded>] = &[
    ("the axial force", |t, x| t.1.axial = x),
    ("the end moment about y", |t, x| t.1.end_forces[4] = x),
    ("the end moment about z", |t, x| t.1.end_forces[5] = x),
    ("the end shear along z", |t, x| t.1.end_forces[2] = x),
    ("the load along it", |t, x| t.1.lumped_load[2] = x),
    ("its own weight", |t, x| t.1.span_load[2] = x),
];

fn members(out: &mut Vec<String>) {
    let angle = Shape::EqualAngle {
        h: 0.100,
        t: 0.010,
        r: 0.012,
    };
    let tube = Shape::CircularHollow { d: 0.168, t: 0.007 };
    let given = |mut m: Member| {
        (m.section.profile, m.section.properties) = (None, None);
        m
    };
    for (what, m, frame) in [
        ("an angle", bar(angle.clone(), MemberKind::Truss), false),
        (
            "a section of given values",
            given(bar(angle, MemberKind::Truss)),
            false,
        ),
        ("a tube", bar(tube.clone(), MemberKind::Frame), true),
        (
            "a frame of given values",
            given(bar(tube, MemberKind::Frame)),
            true,
        ),
    ] {
        for n in [-40e3, 40e3] {
            let mut e = [0.0; 12];
            if frame {
                (e[4], e[10], e[5], e[11]) = (-4e3, 4e3, -2e3, 2e3);
            }
            let f = MemberForces {
                axial: n,
                end_forces: e,
                slack: false,
                bowed: false,
                length: 2.0,
                span_load: [0.0; 3],
                lumped_load: [0.0; 3],
            };
            let t = (m.clone(), f, 1.0);
            let what = format!(
                "{what} in {}",
                if n < 0.0 { "compression" } else { "tension" }
            );
            sweep(&what, &t, SECTION, ALL, member_said, out);
            sweep(&what, &t, FORCES, LOADS, member_said, out);
            // Its length: where it is compressed.
            if n < 0.0 {
                let length: &[Put<Loaded>] = &[("its length", |t, x| t.0.length = x)];
                sweep(
                    &what,
                    &t,
                    length,
                    &[f64::NAN, f64::INFINITY],
                    member_said,
                    out,
                );
            }
        }
    }
}

fn plate_said(c: &Checked) -> Said {
    (c.governing(1.0).map(|x| x.0), c.not_safe.join("; "))
}

type Plate = (BoltGroup, PlateSteel, f64, Extra, Option<f64>);

fn plate() -> Plate {
    (
        BoltGroup {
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
        },
        PlateSteel {
            thickness: 0.010,
            fy: Some(355e6),
            fu: Some(510e6),
        },
        20e3,
        Extra::default(),
        Some(0.100),
    )
}

fn plates(out: &mut Vec<String>) {
    let base = plate();
    let said = |(g, s, n, x, free): &Plate| plate_said(&joints::bolted_with(g, s, *n, x, *free));
    let given: &[Put<Plate>] = &[
        ("the diameter", |t, x| t.0.diameter = x),
        ("the hole", |t, x| t.0.hole = Some(x)),
        ("the bolts' strength", |t, x| t.0.bolt_ultimate = Some(x)),
        ("the pitch", |t, x| t.0.pitch = Some(x)),
        ("the span", |t, x| t.0.span = x),
        ("the end distance", |t, x| t.0.end = [Some(x); 2]),
        ("the edge distance", |t, x| t.0.edge = Some(x)),
        ("the width", |t, x| t.0.width = x),
        ("the thickness", |t, x| t.1.thickness = x),
        ("f_y", |t, x| t.1.fy = Some(x)),
        ("f_u", |t, x| t.1.fu = Some(x)),
    ];
    let loads: &[Put<Plate>] = &[
        ("the force", |t, x| t.2 = x),
        ("the shear", |t, x| t.3.shear = x),
        ("the moment in its plane", |t, x| t.3.in_plane = x),
        ("the moment out of its plane", |t, x| t.3.out_of_plane = x),
        ("the force square to it", |t, x| t.3.normal = x),
    ];
    for (what, n, x) in [
        ("a plate in tension", 20e3, Extra::default()),
        ("a plate in compression", -20e3, Extra::default()),
        (
            "a plate bent",
            20e3,
            Extra {
                shear: 2e3,
                in_plane: 200.0,
                out_of_plane: 5.0,
                normal: 100.0,
            },
        ),
    ] {
        let t = (base.0.clone(), base.1, n, x, base.4);
        sweep(what, &t, given, ALL, said, out);
        sweep(what, &t, loads, LOADS, said, out);
        if n < 0.0 {
            let free: &[Put<Plate>] = &[("its free length", |t, x| t.4 = Some(x))];
            sweep(what, &t, free, LOADS, said, out);
        }
    }
}

fn weld() -> WeldInput {
    WeldInput {
        kind: WeldKind::Fillet,
        size: Some(0.006),
        length: 0.220,
        length_given: true,
        angle: 90.0,
        fy: Some(355e6),
        thickness: [0.010, 0.010],
    }
}

type Weld = (WeldInput, Option<u32>, f64, Extra);

fn welds(out: &mut Vec<String>) {
    let w = weld();
    let given: &[Put<Weld>] = &[
        ("the size", |t, x| t.0.size = Some(x)),
        ("the length", |t, x| t.0.length = x),
        ("f_y", |t, x| t.0.fy = Some(x)),
        ("the plates' thickness", |t, x| t.0.thickness = [x; 2]),
    ];
    let angle: &[Put<Weld>] = &[("the angle", |t, x| t.0.angle = x)];
    let loads: &[Put<Weld>] = &[
        ("the force", |t, x| t.2 = x),
        ("the force the other way", |t, x| t.2 = -x),
        ("the moment along it", |t, x| t.3.in_plane = x),
        ("the moment about the seam", |t, x| t.3.out_of_plane = x),
    ];
    for (what, x) in [
        ("a weld", Extra::default()),
        (
            "a weld with its moments",
            Extra {
                in_plane: 300.0,
                out_of_plane: 10.0,
                ..Extra::default()
            },
        ),
    ] {
        for sides in [None, Some(1), Some(2)] {
            let t: Weld = (w.clone(), sides, 20e3, x);
            let said = |(w, sides, n, x): &Weld| plate_said(&joints::weld_sides(w, *sides, *n, x));
            if joints::weld_sides(&w, sides, 20e3, &x).checks.is_empty() {
                // ASCE 10-97 has no rule for a weld: no usage at all.
                continue;
            }
            let of = format!(
                "{what}, sides {}",
                sides.map_or("not given".into(), |s| s.to_string())
            );
            sweep(&of, &t, given, ALL, said, out);
            sweep(&of, &t, angle, &[f64::NAN], said, out);
            sweep(&of, &t, loads, LOADS, said, out);
            // The function without its sides.
            let said = |(w, _, n, x): &Weld| plate_said(&joints::weld_with(w, *n, x));
            sweep(&format!("{of} (as given)"), &t, given, ALL, said, out);
            sweep(&format!("{of} (as given)"), &t, loads, LOADS, said, out);
        }
    }
}

type Bolted = (Group, GroupTension);

fn bolt_groups(out: &mut Vec<String>) {
    let ply = |part: &str| Ply {
        part: part.into(),
        member: true,
        thickness: 0.010,
        fy: Some(355e6),
        fu: Some(490e6),
        redundant: false,
        known: true,
    };
    let g = Group {
        plies: vec![ply("L1"), ply("G1")],
        bolts: vec![Bolt {
            diameter: 0.020,
            hole: Some(0.022),
            ultimate: Some(800e6),
            shear_capacity: Some(120e3),
            shank: None,
            threads_in: Some(true),
            grade: "8.8".into(),
            planes: 1,
            carries: vec!["L1".into()],
            at: [0.0; 2],
        }],
        loads: vec![vec![Load {
            force: 20e3,
            ends: vec![Some(0.040); 2],
            sides: vec![Some(0.035); 2],
            ahead: vec![Some(0.070); 2],
        }]],
        packings: Some(vec![None]),
    };
    let tee = Tee {
        part: "L1".into(),
        thickness: 0.010,
        fy: Some(355e6),
        edge: 0.030,
        web: 0.035,
        width: 0.070,
    };
    let t = GroupTension {
        bolts: vec![BoltTension {
            capacity: Some(100e3),
            tees: vec![tee.clone()],
            plates: vec![tee],
            unknown: Vec::new(),
        }],
        loads: vec![vec![5e3]],
    };
    let given: &[Put<Bolted>] = &[
        ("the diameter", |t, x| t.0.bolts[0].diameter = x),
        ("the hole", |t, x| t.0.bolts[0].hole = Some(x)),
        ("the shear capacity", |t, x| {
            t.0.bolts[0].shear_capacity = Some(x)
        }),
        ("the bolt's strength", |t, x| {
            t.0.bolts[0].ultimate = Some(x)
        }),
        ("the tension capacity", |t, x| {
            t.1.bolts[0].capacity = Some(x)
        }),
        ("a ply's thickness", |t, x| t.0.plies[1].thickness = x),
        ("a ply's f_u", |t, x| t.0.plies[1].fu = Some(x)),
        ("a ply's f_y", |t, x| t.0.plies[1].fy = Some(x)),
        ("the end distance", |t, x| t.0.loads[0][0].ends[1] = Some(x)),
        ("the side distance", |t, x| {
            t.0.loads[0][0].sides[1] = Some(x)
        }),
        ("the hole ahead", |t, x| t.0.loads[0][0].ahead[1] = Some(x)),
        ("a flange's thickness", |t, x| {
            t.1.bolts[0].tees[0].thickness = x
        }),
        ("a flange's f_y", |t, x| t.1.bolts[0].tees[0].fy = Some(x)),
        ("a flange's edge", |t, x| t.1.bolts[0].tees[0].edge = x),
        ("a flange's web", |t, x| t.1.bolts[0].tees[0].web = x),
        ("a flange's width", |t, x| t.1.bolts[0].tees[0].width = x),
        ("a plate's edge", |t, x| t.1.bolts[0].plates[0].edge = x),
        ("a plate's web", |t, x| t.1.bolts[0].plates[0].web = x),
    ];
    let loads: &[Put<Bolted>] = &[
        ("the force", |t, x| t.0.loads[0][0].force = x),
        ("the pull", |t, x| t.1.loads[0][0] = x),
    ];
    let said = |(g, t): &Bolted| {
        let r = groups::check_group(g, &[1.0], Some(t));
        (r.usages[0].as_ref().map(|u| u.0), r.not_safe.join("; "))
    };
    let base = (g, t);
    sweep("a bolt group", &base, given, ALL, said, out);
    sweep("a bolt group", &base, loads, LOADS, said, out);
}

type Bent = (Bend, BendLoad, f64);

fn bent_plates(out: &mut Vec<String>) {
    let base: Bent = (
        Bend {
            part: "G1".into(),
            thickness: 0.012,
            fy: Some(355e6),
            width: 0.200,
            inner_radius: 0.030,
            welded: false,
        },
        BendLoad {
            axial: 20e3,
            shear: 5e3,
            moment: 500.0,
            moment_in_plane: 500.0,
        },
        0.0,
    );
    let given: &[Put<Bent>] = &[
        ("the thickness", |t, x| t.0.thickness = x),
        ("f_y", |t, x| t.0.fy = Some(x)),
        ("the width", |t, x| t.0.width = x),
    ];
    let loads: &[Put<Bent>] = &[
        ("the axial force", |t, x| t.1.axial = x),
        ("the shear", |t, x| t.1.shear = x),
        ("the moment", |t, x| t.1.moment = x),
        ("the moment in its plane", |t, x| t.1.moment_in_plane = x),
    ];
    let said = |(b, l, e): &Bent| {
        let r = bends::check_bend_eccentric(b, &[*l], &[*e], &[1.0]);
        (r.usages[0].as_ref().map(|u| u.0), r.not_safe.join("; "))
    };
    sweep("a bend", &base, given, ALL, said, out);
    sweep("a bend", &base, loads, LOADS, said, out);
}

/// Nothing undefined looks like a pass, in members, plates, welds, bolt
/// groups and bends.
#[test]
fn nothing_undefined_looks_like_a_pass() {
    let mut out = Vec::new();
    members(&mut out);
    plates(&mut out);
    welds(&mut out);
    bolt_groups(&mut out);
    bent_plates(&mut out);
    assert!(out.is_empty(), "{} passes:\n{}", out.len(), out.join("\n"));
}

/// A compressed member without a second moment about one of its axes: its
/// buckling there is in no usage, and it says so (2026-12-26). Not in
/// tension, not with its resistance given, not a tension-only member the
/// solve lets go slack.
#[test]
fn a_compressed_member_without_a_second_moment_says_so() {
    let mut m = bar(
        Shape::EqualAngle {
            h: 0.100,
            t: 0.010,
            r: 0.012,
        },
        MemberKind::Truss,
    );
    (m.section.profile, m.section.properties) = (None, None);
    let f = |n: f64| MemberForces {
        axial: n,
        end_forces: [0.0; 12],
        slack: false,
        bowed: false,
        length: 2.0,
        span_load: [0.0; 3],
        lumped_load: [0.0; 3],
    };
    let said = |m: &Member, n: f64| member_said(&(m.clone(), f(n), 1.0)).1;
    let mark = "its buckling about an axis without a second moment not checked";
    assert!(!said(&m, -40e3).contains(mark));
    let whole = m.clone();
    for (iy, iz, i_min, words) in [
        (0.0, 0.0, 0.0, "(iy, iz, i_min of its section"),
        (whole.section.iy, 0.0, 0.0, "(iz, i_min of its section"),
        (
            whole.section.iy,
            whole.section.iz,
            0.0,
            "(i_min of its section",
        ),
    ] {
        (m.section.iy, m.section.iz, m.section.i_min) = (iy, iz, i_min);
        let w = said(&m, -40e3);
        assert!(w.contains(mark) && w.contains(words), "{w}");
        assert!(!said(&m, 40e3).contains(mark));
        let mut given = m.clone();
        given.capacity_compression = Some(100e3);
        assert!(!said(&given, -40e3).contains(mark));
        let mut only = m.clone();
        only.kind = MemberKind::Tension;
        assert!(!said(&only, -40e3).contains(mark));
    }
}

/// A section with its least second moment only (`i_min`, no `iy`, no `iz`),
/// as the example tower's: buckling is worked out with it about every axis,
/// so the usage is the one of a section with that second moment about y
/// and z too. By SIA 263 none was until 2026-12-26 (the member was taken up
/// to its yield strength); by both, a crossing diagonal nothing holds out
/// of its plane was not checked over its whole length.
#[test]
fn the_least_second_moment_counts_for_the_axes_not_given() {
    let f = MemberForces {
        axial: -40e3,
        end_forces: [0.0; 12],
        slack: false,
        bowed: false,
        length: 2.0,
        span_load: [0.0; 3],
        lumped_load: [0.0; 3],
    };
    let mut m = bar(
        Shape::EqualAngle {
            h: 0.100,
            t: 0.010,
            r: 0.012,
        },
        MemberKind::Truss,
    );
    (m.section.profile, m.section.properties) = (None, None);
    let least = m.section.i_min;
    for (class, whole) in [
        (None, None),
        (Some(crate::model::MemberClass::Crossing), Some(6.0)),
    ] {
        m.design.class = class;
        // (Slender enough to buckle long before its bolts shear.)
        (m.length, m.lk) = (4.0, whole);
        let with = |iy: f64, iz: f64| {
            let mut m = m.clone();
            (m.section.iy, m.section.iz, m.section.i_min) = (iy, iz, least);
            member_said(&(m, f.clone(), 1.0)).0.unwrap()
        };
        let all = with(least, least);
        assert!(all > 0.15, "the bolts govern: {all}");
        assert_eq!(with(0.0, 0.0), all, "{class:?}");
        assert_eq!(with(least, 0.0), all, "{class:?}");
        assert_eq!(with(0.0, least), all, "{class:?}");
    }
}

/// Bolts closer than half a hole (a pitch of 5 mm for 50): never a lower
/// usage. By SIA 263 their bearing came out below 0 (p_1 − d_0/2), and a
/// frame's share of it was taken off its bending until 2026-12-26.
#[test]
fn bolts_too_close_never_lower_a_usage() {
    let tube = Shape::CircularHollow { d: 0.168, t: 0.007 };
    let mut e = [0.0; 12];
    (e[4], e[10]) = (-4e3, 4e3);
    for n in [-40e3, 40e3] {
        let f = MemberForces {
            axial: n,
            end_forces: e,
            slack: false,
            bowed: false,
            length: 2.0,
            span_load: [0.0; 3],
            lumped_load: [0.0; 3],
        };
        let with = |pitch: f64| {
            let mut m = bar(tube.clone(), MemberKind::Frame);
            m.design.spacing = Some(pitch);
            member_said(&(m, f.clone(), 1.0)).0.unwrap()
        };
        let far = with(0.070);
        for pitch in [0.005, 0.010, 0.011] {
            assert!(with(pitch) >= far, "{n}: {} {far}", with(pitch));
        }
    }
}

/// A fillet whose two plates meet in one point has no length to carry
/// anything: with or without moments, whatever its sides, no usage, and it
/// says so (0 % until 2026-12-26). A code without a rule for welds checks
/// none either way.
#[test]
fn a_weld_without_a_length_is_not_checked() {
    let mut w = weld();
    let x = Extra {
        in_plane: 300.0,
        out_of_plane: 10.0,
        ..Extra::default()
    };
    let rules = !joints::weld_with(&w, 20e3, &x).checks.is_empty();
    w.length = 0.0;
    for given in [true, false] {
        w.length_given = given;
        for x in [Extra::default(), x] {
            for sides in [None, Some(1), Some(2)] {
                for c in [
                    joints::weld_sides(&w, sides, 20e3, &x),
                    joints::weld_with(&w, 20e3, &x),
                ] {
                    assert_eq!(plate_said(&c).0, None, "{sides:?} {x:?}");
                    assert_eq!(rules, c.not_safe.iter().any(|w| w.contains("no length")));
                }
            }
        }
    }
}

/// A force or a moment the other way round loads a part as much.
#[test]
fn the_sign_of_a_force_does_not_lower_a_usage() {
    let x = Extra {
        shear: 2e3,
        in_plane: 300.0,
        out_of_plane: 10.0,
        normal: 100.0,
    };
    let minus = Extra {
        shear: -2e3,
        in_plane: -300.0,
        out_of_plane: -10.0,
        normal: -100.0,
    };
    let w = weld();
    for (x, m) in [(Extra::default(), Extra::default()), (x, minus)] {
        assert_eq!(
            joints::weld_with(&w, -20e3, &m),
            joints::weld_with(&w, 20e3, &x)
        );
        for sides in [None, Some(1), Some(2)] {
            assert_eq!(
                joints::weld_sides(&w, sides, -20e3, &m),
                joints::weld_sides(&w, sides, 20e3, &x)
            );
        }
        let (g, s, _, _, free) = plate();
        for n in [-20e3, 20e3] {
            assert_eq!(
                joints::bolted_with(&g, &s, n, &m, free),
                joints::bolted_with(&g, &s, n, &x, free)
            );
        }
    }
}
