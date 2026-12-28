// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;
use crate::insulators::InsulatorAssembly;
use std::path::Path;

/// Allowable spans by line angle on the safe side, with an invented
/// structure whose members' forces are linear in the loads: two
/// members, each keeping \\( q W + 2 T s \le F \\) (wind q per metre of
/// wind span W, the wires' pull 2T at s = sin(θ/2)), so the true
/// largest wind span is \\( \min_i (F_i - 2T_i s)/q_i \\); the uplift
/// limit \\( \max_i (a_i + b_i s) \\). The type's table gives them at
/// 0°, 30° and 60°; in between the interpolated limits never allow
/// more than the true ones, and linear in θ they would.
#[test]
fn allowable_spans_interpolate_on_the_safe_side() {
    // (F, 2T, q) of the two members, N and N/m (invented).
    let members = [(60_000.0, 100_000.0, 100.0), (45_000.0, 20_000.0, 90.0)];
    let wind = |s: f64| {
        members
            .iter()
            .map(|(f, t2, q)| (f - t2 * s) / q)
            .fold(f64::INFINITY, f64::min)
    };
    let uplift = |s: f64| (-80.0 + 150.0 * s).max(-40.0 + 60.0 * s);
    let half = |deg: f64| (deg.to_radians() / 2.0).sin();
    let row = |deg: f64| SpanLimit {
        angle: Some(ohl_core::units::Angle::from_degrees(deg)),
        wind_span: Length::from_si(wind(half(deg))),
        weight_span: Length::from_si(800.0),
        min_weight_span: Some(Length::from_si(uplift(half(deg)))),
    };
    let c = Capacity {
        spans: [0.0, 30.0, 60.0].map(row).to_vec(),
        attachments: Vec::new(),
    };
    // By hand at 45°: the first member governs 30°–60° (the second
    // below about 14.8°): W = 600 − 1000 s, so exact in s:
    // 600 − 1000 sin 22.5° = 217.317 m; linear in θ it would be
    // (341.181 + 100)/2 = 220.590 m — too much.
    let at45 = c.spans_at(45.0).unwrap();
    assert!((at45.wind_span - (600.0 - 1000.0 * half(45.0))).abs() < 1e-9);
    assert!((at45.wind_span - 217.317).abs() < 1e-3);
    let linear_theta = (wind(half(30.0)) + wind(half(60.0))) / 2.0;
    assert!((linear_theta - 220.590).abs() < 1e-3);
    for k in 0..=600 {
        let deg = k as f64 / 10.0;
        let a = c.spans_at(deg).unwrap();
        let s = half(deg);
        assert!(a.wind_span <= wind(s) + 1e-9, "{deg}°: {a:?}");
        assert!(
            a.min_weight_span.unwrap() >= uplift(s) - 1e-9,
            "{deg}°: {a:?}"
        );
    }
    assert!(c.spans_at(60.5).is_none());
}

fn insulators() -> InsulatorLibrary {
    let mut lib = InsulatorLibrary::default();
    for text in [
        "id = \"I5\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"5 m\"\nweight = \"1 kN\"",
        "id = \"S6\"\nname = \"S\"\nkind = \"strain\"\nlength = \"6 m\"\nweight = \"2 kN\"",
        "id = \"V5\"\nname = \"V\"\nkind = \"v_string\"\nlength = \"5 m\"\nhalf_width = \"3 m\"",
    ] {
        lib.insert(
            Path::new("t.ohli"),
            InsulatorAssembly::parse(Path::new("t.ohli"), text).unwrap(),
        )
        .unwrap();
    }
    lib
}

fn tower() -> StructureType {
    StructureType::parse(
        Path::new("t.ohls"),
        r#"
            id = "T"
            name = "test"
            kind = "lattice"
            [[attachment]]
            set = 1
            phase = 1
            point = ["-10 m", "0 m", "40 m"]
            insulator = "I5"
            [[attachment]]
            set = 2
            phase = 1
            point = ["10 m", "1 m", "40 m"]
            insulator = "S6"
            side = "ahead"
            [[extension]]
            name = "+3"
            dz = "3 m"
            "#,
    )
    .unwrap()
}

#[test]
fn detail_levels() {
    let parse = |body: &str| {
        let text = format!("id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n{body}");
        StructureType::parse(Path::new("t.ohls"), &text).map(|t| t.detail())
    };
    assert_eq!(parse("").unwrap(), Detail::Stick);
    // A level stated by an older file is read, but the content decides.
    assert_eq!(parse("detail = 3\n").unwrap(), Detail::Stick);
    // Body polylines: level 2 only when they make a 3D object; a line
    // or a face in one plane (a skew one too) stays level 1.
    let body = |polylines: &[&str]| {
        polylines
            .iter()
            .map(|p| format!("[[body]]\npoints = [{p}]\n"))
            .collect::<String>()
    };
    let mast = "[\"0 m\", \"0 m\", \"0 m\"], [\"0 m\", \"0 m\", \"30 m\"]";
    assert_eq!(parse(&body(&[mast])).unwrap(), Detail::Stick);
    let face =
        "[\"-4 m\", \"0 m\", \"0 m\"], [\"0 m\", \"0 m\", \"30 m\"], [\"4 m\", \"0 m\", \"0 m\"]";
    let arm = "[\"-6 m\", \"0 m\", \"20 m\"], [\"6 m\", \"0.0005 m\", \"20 m\"]";
    assert_eq!(parse(&body(&[face, arm])).unwrap(), Detail::Stick);
    let skew =
        "[\"0 m\", \"0 m\", \"0 m\"], [\"3 m\", \"3 m\", \"0 m\"], [\"3 m\", \"3 m\", \"9 m\"]";
    assert_eq!(parse(&body(&[skew])).unwrap(), Detail::Stick);
    let side =
        "[\"0 m\", \"-4 m\", \"0 m\"], [\"0 m\", \"0 m\", \"30 m\"], [\"0 m\", \"4 m\", \"0 m\"]";
    assert_eq!(parse(&body(&[face, side])).unwrap(), Detail::Outline);
    let off = "[\"-6 m\", \"0 m\", \"20 m\"], [\"6 m\", \"0.01 m\", \"20 m\"]";
    assert_eq!(parse(&body(&[face, off])).unwrap(), Detail::Outline);
    assert_eq!(parse("model = \"t.ohlfe\"\n").unwrap(), Detail::Design);
    // Joints and members: sticks; with sections and a support: a design.
    let joints = "[[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n\
                      [[node]]\nid = \"T\"\npoint = [\"0 m\", \"0 m\", \"30 m\"]\n";
    let member = "[[member]]\nid = \"M\"\nnodes = [\"B\", \"T\"]\n";
    assert_eq!(
        parse(&format!("{joints}{member}")).unwrap(),
        Detail::Outline
    );
    let section = "[[section]]\nid = \"L\"\nmaterial = \"steel\"\narea = \"10 cm2\"\n";
    let unsupported = format!("{joints}{section}{member}section = \"L\"\n");
    let t = StructureType::parse(
        Path::new("t.ohls"),
        &format!("id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n{unsupported}"),
    )
    .unwrap();
    assert_eq!(t.detail(), Detail::Outline);
    assert_eq!(
        t.missing_for_design(),
        vec!["no supported joint".to_string()]
    );
    let design = unsupported.replacen(
        "point = [\"0 m\", \"0 m\", \"0 m\"]\n",
        "point = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n",
        1,
    );
    assert_eq!(parse(&design).unwrap(), Detail::Design);
    // Members are drawn as sticks.
    assert_eq!(
        t.stick(None).unwrap(),
        vec![vec![[0.0; 3], [0.0, 0.0, 30.0]]]
    );
    // Unknown joint, a member on one joint: refused. A section not in
    // the file may be in the section library.
    for bad in [
        "[[member]]\nid = \"M\"\nnodes = [\"B\", \"X\"]\n",
        "[[member]]\nid = \"M\"\nnodes = [\"B\", \"B\"]\n",
    ] {
        assert!(parse(&format!("{joints}{bad}")).is_err(), "{bad}");
    }
    let library = "[[member]]\nid = \"M\"\nnodes = [\"B\", \"T\"]\nsection = \"Q\"\n";
    assert!(parse(&format!("{joints}{library}")).is_ok());
    assert_eq!(Detail::Outline.level(), 2);
}

/// Version 3: member groups, what a generator made, symmetry and the
/// generators' inputs (kept for the structure application); older
/// versions read, a newer one refused.
#[test]
fn version_3_groups_generators_and_symmetry() {
    let text = |version: u32| {
        format!(
            "format = \"ohl-structure\"\nversion = {version}\n\
                 id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n\
                 [[symmetry]]\nmirror = \"xy\"\n\
                 [[generator]]\nid = \"body\"\nkind = \"panels\"\n\
                 [[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nmade_by = \"body\"\n\
                 [[node]]\nid = \"T\"\npoint = [\"0 m\", \"0 m\", \"30 m\"]\n\
                 [[member]]\nid = \"M\"\nnodes = [\"B\", \"T\"]\ngroup = \"body-leg\"\nmade_by = \"body\"\n"
        )
    };
    let t = StructureType::parse(Path::new("t.ohls"), &text(3)).unwrap();
    assert_eq!(t.members[0].group.as_deref(), Some("body-leg"));
    assert_eq!(t.members[0].made_by.as_deref(), Some("body"));
    assert_eq!(t.nodes[0].made_by.as_deref(), Some("body"));
    assert_eq!((t.symmetry.len(), t.generators.len()), (1, 1));
    assert_eq!(t.detail(), Detail::Outline);
    for older in [1, 2, 5, 6, STRUCTURE_FILE_VERSION] {
        assert!(StructureType::parse(Path::new("t.ohls"), &text(older)).is_ok());
    }
    let newer =
        StructureType::parse(Path::new("t.ohls"), &text(STRUCTURE_FILE_VERSION + 1)).unwrap_err();
    assert!(newer.message.contains("newer"), "{}", newer.message);
}

/// A joint's review tick (version 29, O44 L31): read as given, passed
/// through; none in a file without it (every older file).
#[test]
fn a_joints_review_tick_is_read_and_older_files_have_none() {
    let text = |extra: &str| {
        format!(
            "format = \"ohl-structure\"\nversion = {REVIEWED_VERSION}\nid = \"t\"\nname = \"t\"\nkind = \"lattice\"\n\
                 [[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n{extra}"
        )
    };
    let t = StructureType::parse(Path::new("t.ohls"), &text("reviewed = \"0a1b\"\n")).unwrap();
    assert_eq!(t.nodes[0].reviewed.as_deref(), Some("0a1b"));
    let t = StructureType::parse(Path::new("t.ohls"), &text("")).unwrap();
    assert_eq!(t.nodes[0].reviewed, None);
    // A typo is refused, naming it.
    let e = StructureType::parse(Path::new("t.ohls"), &text("reviewd = \"x\"\n")).unwrap_err();
    assert!(e.message.contains("reviewd"), "{}", e.message);
    const { assert!(REVIEWED_VERSION <= STRUCTURE_FILE_VERSION) };
}

/// A string's limits (version 4, not checked by OpenOHL): read with
/// units, absent staying absent; placed with its own only (its
/// insulator's are the assembly's); bad values refused.
#[test]
fn version_4_string_limits() {
    let text = "format = \"ohl-structure\"\nversion = 4\nid = \"T\"\nname = \"t\"\n\
            kind = \"lattice\"\n\
            [[point]]\nlabel = \"A\"\npoint = [\"-6 m\", \"0 m\", \"30 m\"]\n\
            [[point]]\nlabel = \"B\"\npoint = [\"6 m\", \"0 m\", \"30 m\"]\n\
            [[wire]]\nlabel = \"W1\"\nset = 1\n\
            [[wire]]\nlabel = \"W2\"\nset = 2\n\
            [[string]]\nlabel = \"S1\"\ntop = \"A\"\nwire = \"W1\"\ninsulator = \"I5\"\n\
            max_load = \"120 kN\"\nmax_swing_across = \"40 deg\"\n\
            [[string]]\nlabel = \"S2\"\ntop = \"B\"\nwire = \"W2\"\nlength = \"3 m\"\n";
    let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
    let l = t.strings[0].limits();
    assert_eq!(l.max_load, Some(120_000.0));
    assert!((l.max_swing_across_deg.unwrap() - 40.0).abs() < 1e-9);
    assert_eq!((l.max_swing_deg, l.max_swing_along_deg), (None, None));
    assert!(t.strings[1].limits().is_empty());
    let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
    assert_eq!(placed.strings[0].limits, l);
    assert!(placed.strings[1].limits.is_empty());
    for (from, to) in [("120 kN", "-1 kN"), ("40 deg", "181 deg")] {
        let worse = text.replace(from, to);
        assert!(
            StructureType::parse(Path::new("t.ohls"), &worse).is_err(),
            "{to}"
        );
    }
    let typo = text.replace("max_swing_across", "max_swing_sideways");
    assert!(StructureType::parse(Path::new("t.ohls"), &typo).is_err());
}

/// A type with a fixed upright post on A and a hinged post on B braced
/// by a string from C (version 13).
const POSTS: &str = "format = \"ohl-structure\"\nversion = 13\nid = \"T\"\nname = \"t\"\n\
        kind = \"lattice\"\n\
        [[point]]\nlabel = \"A\"\npoint = [\"-6 m\", \"0 m\", \"30 m\"]\n\
        [[point]]\nlabel = \"B\"\npoint = [\"6 m\", \"0 m\", \"30 m\"]\n\
        [[point]]\nlabel = \"C\"\npoint = [\"6 m\", \"0 m\", \"32 m\"]\n\
        [[wire]]\nlabel = \"W1\"\nset = 1\n\
        [[wire]]\nlabel = \"W2\"\nset = 2\n\
        [[string]]\nlabel = \"P1\"\ntop = \"A\"\nwire = \"W1\"\nlength = \"1.5 m\"\n\
        angle = \"180 deg\"\nweight = \"450 N\"\npost = true\ncantilever_load = \"8 kN\"\n\
        exit_angle = \"-15 deg\"\nexit_direction = \"90 deg\"\n\
        [[string]]\nlabel = \"P2\"\ntop = \"B\"\nwire = \"W2\"\nlength = \"2 m\"\n\
        angle = \"90 deg\"\ndirection = \"90 deg\"\npost = true\nhinged = true\n\
        compression = \"20 kN\"\n\
        [[string]]\nlabel = \"S2\"\ntop = \"C\"\nwire = \"W2\"\nlength = \"2.8284 m\"\n";

/// Post fields (version 13, 2026-11-15): read with their units, placed
/// (the fixed post's wire point 1.5 m up, the hinged one's where it
/// and its brace meet), carried into the placed strings; refused as a
/// line's strings are: a post's fields on a string, a strain post, a
/// post on a wire point, a fixed post sharing its wire point, a hinged
/// one without a brace, a rating ≤ 0, an exit angle beyond 90°; read at
/// 12 too (the version only says what an older program refuses), a
/// typo refused.
#[test]
fn version_13_post_strings() {
    let parse = |text: &str| StructureType::parse(Path::new("t.ohls"), text);
    let t = parse(POSTS).unwrap();
    let (p1, p2) = (&t.strings[0], &t.strings[1]);
    assert!(p1.post && !p1.hinged && p2.post && p2.hinged);
    assert!(p1.uses_post_fields() && !t.strings[2].uses_post_fields());
    assert_eq!(p1.cantilever_load.map(|f| f.si()), Some(8000.0));
    let (a, d) = p1.exit_deg();
    assert!((a.unwrap() + 15.0).abs() < 1e-9 && (d.unwrap() - 90.0).abs() < 1e-9);
    assert_eq!(p2.exit_deg(), (None, None));
    let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
    let w1 = placed.wires.iter().find(|w| w.label == "W1").unwrap();
    assert!((w1.position[2] - 31.5).abs() < 1e-9 && (w1.position[0] + 6.0).abs() < 1e-9);
    let w2 = placed.wires.iter().find(|w| w.label == "W2").unwrap();
    assert!((w2.position[0] - 8.0).abs() < 1e-3 && (w2.position[2] - 30.0).abs() < 1e-3);
    let (q1, q2) = (&placed.strings[0], &placed.strings[1]);
    assert!(q1.post && !q1.hinged && q2.post && q2.hinged && !placed.strings[2].post);
    assert_eq!(q1.cantilever_load, Some(8000.0));
    assert!((q1.exit_angle_deg.unwrap() + 15.0).abs() < 1e-9);
    assert!((q1.exit_direction_deg.unwrap() - 90.0).abs() < 1e-9);
    assert_eq!(q2.compression, Some(20_000.0));
    assert!(parse(&POSTS.replace("version = 13", "version = 12")).is_ok());
    let refused = [
        // A post's fields on a plain string.
        POSTS.replacen("post = true\ncantilever", "cantilever", 1),
        POSTS.replacen("post = true\nhinged = true", "hinged = true", 1),
        POSTS.replacen("post = true\ncantilever_load = \"8 kN\"\n", "", 1),
        // A strain post, a post on a wire point.
        POSTS.replacen(
            "post = true\ncantilever",
            "post = true\nstrain = true\ncantilever",
            1,
        ),
        POSTS.replace("top = \"B\"", "top = \"W1\""),
        // A string hanging from a fixed post's wire point.
        POSTS.replace("top = \"C\"", "top = \"W1\""),
        // A fixed post sharing its wire point; a hinged one alone.
        POSTS.replace("hinged = true\n", ""),
        POSTS.replace("top = \"C\"\nwire = \"W2\"", "top = \"C\"\nwire = \"W1\""),
        POSTS.replace("cantilever_load = \"8 kN\"", "cantilever_load = \"0 kN\""),
        POSTS.replace("-15 deg", "-95 deg"),
        POSTS.replace("exit_direction", "exit_bearing"),
    ];
    for (k, text) in refused.iter().enumerate() {
        assert!(parse(text).is_err(), "{k}: read");
    }
    // The version only an older program needs: a newer one refused.
    let newer = POSTS.replace(
        "version = 13",
        &format!("version = {}", STRUCTURE_FILE_VERSION + 1),
    );
    const { assert!(POST_VERSION <= STRUCTURE_FILE_VERSION) };
    assert!(parse(&newer).is_err());
    // A hinge friction (version 15): read; on a fixed post refused.
    let friction = POSTS.replace(
        "post = true\nhinged = true\n",
        "post = true\nhinged = true\nhinge_friction_nm = 250.0\n",
    );
    assert_ne!(friction, POSTS);
    let t = parse(&friction).unwrap();
    let hinged = t.strings.iter().find(|s| s.hinged).unwrap();
    assert_eq!(hinged.hinge_friction_nm, Some(250.0));
    assert!(hinged.uses_hinge_friction() && !t.strings[0].uses_hinge_friction());
    // What the ratings are (version 37): read, carried to the placed
    // string; another word refused.
    let rated = friction.replace(
        "post = true\nhinged = true\n",
        "post = true\nhinged = true\nratings = \"design_value\"\n",
    );
    let t = parse(&rated).unwrap();
    let s = t.strings.iter().find(|s| s.hinged).unwrap();
    assert_eq!(s.ratings, Some(crate::RatingKind::DesignValue));
    assert!(parse(&rated.replace("design_value", "design")).is_err());
    const { assert!(RATINGS_VERSION <= STRUCTURE_FILE_VERSION) };
}

/// A fixed post's ice diameter (version 43, 2026-12-26): read with its unit
/// and carried to the placed string; refused on a string, on a hinged post,
/// at 0 and in metres where millimetres are meant.
#[test]
fn a_posts_ice_diameter() {
    let parse = |text: &str| StructureType::parse(Path::new("t.ohls"), text);
    let fixed = "post = true\ncantilever";
    let iced = |d: &str| {
        POSTS.replacen(
            fixed,
            &format!("post = true\nice_diameter = \"{d}\"\ncantilever"),
            1,
        )
    };
    let t = parse(&iced("220 mm")).unwrap();
    let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
    assert!((placed.strings[0].ice_diameter.unwrap() - 0.22).abs() < 1e-15);
    assert_eq!(placed.strings[1].ice_diameter, None);
    for refused in [
        iced("0 mm"),
        iced("220 m"),
        POSTS.replacen(
            "post = true\nhinged = true\n",
            "post = true\nhinged = true\nice_diameter = \"220 mm\"\n",
            1,
        ),
        format!("{POSTS}ice_diameter = \"220 mm\"\n"),
    ] {
        assert!(parse(&refused).is_err(), "{refused}");
    }
    const { assert!(ICE_DIAMETER_VERSION <= STRUCTURE_FILE_VERSION) };
}

/// A fixed post's deflection (version 45, 2026-12-28): read with its units
/// and carried to the placed string; refused on a string, on a hinged post,
/// at 0 and in metres where millimetres are meant.
#[test]
fn a_posts_deflection() {
    let parse = |text: &str| StructureType::parse(Path::new("t.ohls"), text);
    let value = |by: &str| format!("deflection = {{ by = \"{by}\", under = \"5 kN\" }}\n");
    let bent = |by: &str| {
        POSTS.replacen(
            "post = true\ncantilever",
            &format!("post = true\n{}cantilever", value(by)),
            1,
        )
    };
    let t = parse(&bent("25 mm")).unwrap();
    let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
    let k = placed.strings[0].deflection.unwrap().stiffness();
    assert!((k / 200_000.0 - 1.0).abs() < 1e-12, "{k}");
    assert_eq!(placed.strings[1].deflection, None);
    for refused in [
        bent("0 mm"),
        bent("25 m"),
        POSTS.replacen(
            "post = true\nhinged = true\n",
            &format!("post = true\nhinged = true\n{}", value("25 mm")),
            1,
        ),
        format!("{POSTS}{}", value("25 mm")),
    ] {
        assert!(parse(&refused).is_err(), "{refused}");
    }
    const { assert!(DEFLECTION_VERSION <= STRUCTURE_FILE_VERSION) };
}

/// Points at a joint follow it; one written along a member is on a
/// joint inserted there (the member split).
#[test]
fn points_on_joints_and_members() {
    let text = "id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n\
            [[node]]\nid = \"N1\"\npoint = [\"0 m\", \"0 m\", \"30 m\"]\n\
            [[node]]\nid = \"N2\"\npoint = [\"-10 m\", \"0 m\", \"30 m\"]\n\
            [[member]]\nid = \"arm\"\nnodes = [\"N1\", \"N2\"]\n\
            [[point]]\nlabel = \"tip\"\nnode = \"N2\"\n\
            [[point]]\nlabel = \"mid\"\nmember = \"arm\"\nat = 0.25\n";
    let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
    assert_eq!(t.point_local("tip", None), Some([-10.0, 0.0, 30.0]));
    assert_eq!(t.point_local("mid", None), Some([-2.5, 0.0, 30.0]));
    assert_eq!(t.point_link("mid"), Some(("mid", [0.0; 3])));
    assert_eq!(t.members.len(), 2);
    assert_eq!(t.members[0].nodes, ["N1".to_owned(), "mid".to_owned()]);
    assert_eq!(t.members[1].nodes, ["mid".to_owned(), "N2".to_owned()]);
    assert_eq!(t.joint("mid").unwrap().kind, Some(JointKind::Attach));
    for bad in [
        "[[point]]\nlabel = \"x\"\nnode = \"N9\"\n",
        "[[point]]\nlabel = \"x\"\nmember = \"arm\"\nat = 1.5\n",
        "[[point]]\nlabel = \"x\"\nnode = \"N1\"\npoint = [\"0 m\", \"0 m\", \"1 m\"]\n",
        "[[point]]\nlabel = \"x\"\n",
    ] {
        assert!(
            StructureType::parse(Path::new("t.ohls"), &format!("{text}{bad}")).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn rotation_round_trip_and_axes() {
    // Line heading east: local y (ahead) = east, local x (right) = south,
    // i.e. local x points at -90°.
    let g = to_global([100.0, 200.0, 0.0], -90.0, [2.0, 5.0, 1.0]);
    assert!((g[0] - 105.0).abs() < 1e-12 && (g[1] - 198.0).abs() < 1e-12);
    let l = to_local([100.0, 200.0, 0.0], -90.0, g);
    assert!((l[0] - 2.0).abs() < 1e-12 && (l[1] - 5.0).abs() < 1e-12 && (l[2] - 1.0).abs() < 1e-12);
}

#[test]
fn placement_with_insulators_and_extension() {
    let placed = tower()
        .place([0.0, 0.0, 500.0], -90.0, Some("+3"), &insulators())
        .unwrap();
    // Suspension: wire 5 m below the attachment point (43 m with extension).
    assert_eq!(placed[0].insulator_point[2], 543.0);
    assert_eq!(placed[0].wire_point[2], 538.0);
    assert_eq!(placed[0].insulator_weight, 1000.0);
    // Strain, ahead: 6 m along the line (east when heading east).
    let d = [
        placed[1].wire_point[0] - placed[1].insulator_point[0],
        placed[1].wire_point[1] - placed[1].insulator_point[1],
    ];
    assert!((d[0] - 6.0).abs() < 1e-12 && d[1].abs() < 1e-12, "{d:?}");
    assert!(
        tower()
            .place([0.0; 3], 0.0, Some("nope"), &insulators())
            .is_err()
    );
}

#[test]
fn v_string_legs_lie_across_the_line() {
    let mut t = tower();
    t.attachments[0].insulator = Some("V5".into());
    let placed = t
        .place([0.0, 0.0, 500.0], -90.0, None, &insulators())
        .unwrap();
    let v = &placed[0];
    // Leg depth sqrt(5² − 3²) = 4 m; legs ±3 m along local x (south here).
    assert!((v.wire_point[2] - 536.0).abs() < 1e-12);
    let legs = v.legs.unwrap();
    for (leg, dy) in legs.iter().zip([3.0, -3.0]) {
        assert!((leg[0] - v.insulator_point[0]).abs() < 1e-12);
        assert!(
            (leg[1] - v.insulator_point[1] - dy).abs() < 1e-12,
            "{leg:?}"
        );
        assert_eq!(leg[2], v.insulator_point[2]);
    }
    assert!(placed[1].legs.is_none());
}

/// A simple pylon: 3 crossarms each side and an earth wire on top,
/// strings defined in the file.
fn stick_pylon() -> StructureType {
    let mut text = String::from(
        "id = \"D\"\nname = \"double circuit\"\nkind = \"lattice\"\nheight = \"50 m\"\n",
    );
    for (set, x, z) in [(1, -9.0, 30.0), (2, -11.0, 36.0), (3, -9.0, 42.0)] {
        for (phase, sign) in [(1, 1.0), (2, -1.0)] {
            text.push_str(&format!(
                "[[attachment]]\nset = {set}\nphase = {phase}\npoint = [\"{} m\", \"0 m\", \"{z} m\"]\nstring = {{ length = \"4 m\", weight = \"0.8 kN\", top = \"A{set}{phase}\", bottom = \"L{set}{phase}\" }}\n",
                x * sign
            ));
        }
    }
    text.push_str(
        "[[attachment]]\nset = 9\nphase = 1\nlabel = \"earth wire\"\npoint = [\"0 m\", \"0 m\", \"50 m\"]\n",
    );
    text.push_str("[[extension]]\nname = \"+3\"\ndz = \"3 m\"\n");
    StructureType::parse(Path::new("d.ohls"), &text).unwrap()
}

#[test]
fn pylon_with_strings_in_its_file() {
    let t = stick_pylon();
    let placed = t
        .place(
            [100.0, 0.0, 500.0],
            -90.0,
            None,
            &InsulatorLibrary::default(),
        )
        .unwrap();
    // Strings hang 4 m, with their weight and labels.
    let a = &placed[0];
    assert_eq!(a.insulator_point[2] - a.wire_point[2], 4.0);
    assert_eq!(a.insulator_weight, 800.0);
    assert_eq!(
        (a.top_label.as_str(), a.bottom_label.as_str()),
        ("A11", "L11")
    );
    assert!(!a.strain && a.insulator.is_none());
    // The earth wire is clamped at its point (no string).
    let e = placed.iter().find(|p| p.set == 9).unwrap();
    assert_eq!(e.insulator_point, e.wire_point);
    // A strain string with a side lies along the line.
    let mut t2 = t.clone();
    t2.attachments[0].side = Some(Side::Ahead);
    let s = &t2
        .place([0.0; 3], 0.0, None, &InsulatorLibrary::default())
        .unwrap()[0];
    assert!(s.strain && (s.wire_point[1] - s.insulator_point[1] - 4.0).abs() < 1e-12);
    // Insulator and string together: refused.
    let mut bad = t.clone();
    bad.attachments[0].insulator = Some("I5".into());
    assert!(bad.check().is_err());
}

#[test]
fn stick_drawing() {
    let t = stick_pylon();
    // Mast to 50 m and six crossarms (the earth wire sits on the mast).
    let lines = t.stick(None).unwrap();
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[0], vec![[0.0, 0.0, 0.0], [0.0, 0.0, 50.0]]);
    assert!(lines.contains(&vec![[0.0, 0.0, 36.0], [-11.0, 0.0, 36.0]]));
    // The extension raises everything above the ground.
    assert_eq!(t.stick(Some("+3")).unwrap()[0][1][2], 53.0);
    // A body replaces the generated sticks.
    let mut body = t.clone();
    body.body = vec![Outline {
        points: vec![
            [Length::from_meters(-3.0), Length::ZERO, Length::ZERO],
            [Length::ZERO, Length::ZERO, Length::from_meters(50.0)],
            [Length::from_meters(3.0), Length::ZERO, Length::ZERO],
        ],
    }];
    let lines = body.stick(Some("+3")).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0][1][2], 53.0);
    assert_eq!(lines[0][0][2], 0.0);
    // Placed: rotated and moved like the attachments.
    let placed = t.place_stick([100.0, 50.0, 500.0], 90.0, None).unwrap();
    assert_eq!(placed.get(0).unwrap()[1], [100.0, 50.0, 550.0]);
    // Placed as made (2026-12-19): each line of the drawing in the type's
    // axes moved, to the last bit, with or without a body.
    for (t, e) in [(&t, None), (&t, Some("+3")), (&body, Some("+3"))] {
        let at = [2_612_345.678, 1_187_654.321, 512.3];
        let placed = t.place_stick(at, 37.25, e).unwrap();
        let moved: Vec<Vec<[f64; 3]>> = t
            .stick(e)
            .unwrap()
            .into_iter()
            .map(|l| l.into_iter().map(|p| to_global(at, 37.25, p)).collect())
            .collect();
        // (Debug writes each number to its last bit, -0 apart from 0.)
        assert_eq!(format!("{placed:?}"), format!("{moved:?}"));
    }
}

#[test]
fn a_type_drawn_from_its_arms_stands_on_its_feet() {
    // z = 0 under the lowest crossarm, the feet 30 m below it.
    let mut text = String::from(
        "id = \"F\"\nname = \"f\"\nkind = \"lattice\"\nheight = \"12 m\"\nfoot = \"-30 m\"\n",
    );
    text.push_str("[[point]]\nlabel = \"A1\"\npoint = [\"-9 m\", \"0 m\", \"0 m\"]\n");
    text.push_str("[[wire]]\nlabel = \"W1\"\nset = 1\n");
    text.push_str("[[string]]\nlabel = \"S1\"\ntop = \"A1\"\nwire = \"W1\"\nlength = \"4 m\"\n");
    text.push_str("[[extension]]\nname = \"+3\"\ndz = \"3 m\"\n");
    text.push_str(
        "[[body]]\npoints = [[\"-4 m\", \"0 m\", \"-30 m\"], [\"0 m\", \"0 m\", \"12 m\"]]\n",
    );
    let t = StructureType::parse(Path::new("f.ohls"), &text).unwrap();
    let none = InsulatorLibrary::default();
    let placed = t
        .place_strings([0.0, 0.0, 500.0], 0.0, None, &none)
        .unwrap();
    assert_eq!(placed.points[0].position[2], 530.0);
    assert_eq!(placed.wires[0].position[2], 526.0);
    // An extension lengthens the body: the arms rise, the feet stay.
    let placed = t
        .place_strings([0.0, 0.0, 500.0], 0.0, Some("+3"), &none)
        .unwrap();
    assert_eq!(placed.points[0].position[2], 533.0);
    let body = t.stick(Some("+3")).unwrap();
    assert_eq!((body[0][0][2], body[0][1][2]), (0.0, 45.0));
    // Generated sticks: the mast from the ground to the top.
    let mut sticks = t.clone();
    sticks.body.clear();
    assert_eq!(
        sticks.stick(None).unwrap()[0],
        vec![[0.0; 3], [0.0, 0.0, 42.0]]
    );
    // Point positions for the pole check: above the feet.
    assert_eq!(t.point_local("A1", None), Some([-9.0, 0.0, 30.0]));
}

#[test]
fn rejects_bad_types() {
    let missing_side = tower();
    let mut t = missing_side.clone();
    t.attachments[1].side = None;
    assert!(
        t.place([0.0; 3], 0.0, None, &insulators())
            .unwrap_err()
            .contains("needs a side")
    );
    let text = "id = \"X\"\nname = \"x\"\nkind = \"lattice\"\n[[attachment]]\nset = 1\nphase = 1\npoint = [\"0 m\", \"0 m\", \"-1 m\"]";
    assert!(StructureType::parse(Path::new("x.ohls"), text).is_err());
}

/// Version 2: a V with a string below and a TAK, their wire points
/// placed from the strings (the V's tip where its legs meet, the clamp
/// below it; the TAK's strain strings along the line), the capacity
/// by point; the sets of both kinds of file.
#[test]
fn strings_hang_from_strings_in_a_type() {
    let text = r#"
            id = "VT"
            name = "V and TAK"
            kind = "lattice"
            [[point]]
            label = "L"
            point = ["-3 m", "0 m", "30 m"]
            [[point]]
            label = "R"
            point = ["3 m", "0 m", "30 m"]
            [[point]]
            label = "K"
            point = ["0 m", "0 m", "40 m"]
            [[wire]]
            label = "V"
            [[wire]]
            label = "C"
            set = 1
            [[wire]]
            label = "N"
            [[wire]]
            label = "B"
            set = 2
            [[wire]]
            label = "F"
            set = 3
            [[string]]
            label = "l"
            top = "L"
            wire = "V"
            length = "5 m"
            weight = "400 N"
            [[string]]
            label = "r"
            top = "R"
            wire = "V"
            length = "5 m"
            [[string]]
            label = "i"
            top = "V"
            wire = "C"
            insulator = "I5"
            [[string]]
            label = "k"
            top = "K"
            wire = "N"
            length = "4 m"
            [[string]]
            label = "b"
            top = "N"
            wire = "B"
            length = "2 m"
            side = "back"
            strain = true
            compression = "500 N"
            [[string]]
            label = "f"
            top = "N"
            wire = "F"
            insulator = "S6"
            side = "ahead"
            [[capacity.attachment]]
            point = "K"
            vertical = "10 kN"
        "#;
    let t = StructureType::parse(Path::new("vt.ohls"), text).unwrap();
    assert_eq!(t.sets(), vec![1, 2, 3]);
    assert!(t.capacity_at("K").is_some() && t.capacity_at("L").is_none());
    let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
    let at = |l: &str| placed.wires.iter().find(|w| w.label == l).unwrap().position;
    let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
    // The tip 4 m below the tops (legs of 5 m, 3 m out), the clamp the
    // insulator's 5 m below it.
    assert!(close(at("V"), [0.0, 0.0, 26.0]), "{:?}", at("V"));
    assert!(close(at("C"), [0.0, 0.0, 21.0]), "{:?}", at("C"));
    assert!(close(at("N"), [0.0, 0.0, 36.0]));
    assert!(close(at("B"), [0.0, -2.0, 36.0]));
    assert!(close(at("F"), [0.0, 6.0, 36.0]));
    let string = |l: &str| placed.strings.iter().find(|x| x.label == l).unwrap();
    assert_eq!(string("l").weight, 400.0);
    assert_eq!(string("i").weight, 1000.0);
    assert!(string("f").strain && string("b").strain && !string("k").strain);
    assert_eq!(string("b").compression, Some(500.0));
    let ends = t.wire_ends([0.0; 3], 0.0, None, &insulators()).unwrap();
    assert_eq!(ends.len(), 3);
    assert!(
        ends.iter().find(|e| e.0 == 2).unwrap().2,
        "B on strain strings"
    );
    // Version 1 files still read, their sets for phases other than 1
    // their own.
    let v1 = tower();
    let mut expected: Vec<u32> = v1
        .attachments
        .iter()
        .map(|a| set_from_v1(a.set, a.phase))
        .collect();
    expected.sort_unstable();
    expected.dedup();
    assert_eq!(v1.sets(), expected);
    assert_eq!(set_from_v1(4, 2), 3004);
    // A wire point no string reaches and without a position: refused.
    let bad = text.replace("label = \"i\"", "label = \"i\"\n").replace(
        "[[string]]\n            label = \"i\"\n\n            top = \"V\"\n            wire = \"C\"\n            insulator = \"I5\"",
        "",
    );
    let t = StructureType::parse(Path::new("vt.ohls"), &bad).unwrap();
    assert!(
        t.place_strings([0.0; 3], 0.0, None, &insulators())
            .unwrap_err()
            .contains("no position and no string")
    );
}

/// A library's files read on every core are the library read one file
/// after another: the same items from the same files, and of two bad
/// files (or a duplicate id) the error of the first by name.
#[test]
fn a_library_read_on_every_core_is_the_library_read_on_one() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structures-load-dir-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let text = |id: &str| {
        format!(
            "version = 3\nid = \"{id}\"\nname = \"{id}\"\nkind = \"pole\"\nheight = \"{} m\"\n",
            10 + id.len()
        )
    };
    let path = |k: usize| dir.join(format!("t{k:03}.{}", StructureType::EXTENSION));
    let n = 60;
    for k in 0..n {
        std::fs::write(path(k), text(&format!("T{}", n - k))).unwrap();
    }
    let one = |dir: &Path| -> Result<Library<StructureType>, crate::LibraryError> {
        let mut l = Library::default();
        for p in ohl_core::files::files_with_extension(dir, StructureType::EXTENSION) {
            let t = std::fs::read_to_string(&p).unwrap();
            l.insert(&p, StructureType::parse(&p, &t)?)?;
        }
        Ok(l)
    };
    let all = Library::<StructureType>::load_dir(&dir).unwrap();
    let serial = one(&dir).unwrap();
    assert_eq!(all.len(), n);
    assert!(all.iter().eq(serial.iter()));
    for t in serial.iter() {
        assert_eq!(all.path(&t.id), serial.path(&t.id));
    }
    // Two bad files: the first by name is said.
    std::fs::write(path(41), "version = 3\nid = ").unwrap();
    std::fs::write(path(12), "not a type").unwrap();
    let e = Library::<StructureType>::load_dir(&dir).unwrap_err();
    assert_eq!(e, one(&dir).unwrap_err());
    assert_eq!(e.path, path(12));
    // A duplicate id: said at the later file.
    std::fs::write(path(12), text("T1")).unwrap();
    std::fs::write(path(41), text("T19")).unwrap();
    let e = Library::<StructureType>::load_dir(&dir).unwrap_err();
    assert_eq!(e, one(&dir).unwrap_err());
    assert!(e.message.contains("duplicate"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A type's joints and members hold each TOML value the same to the last
/// bit once (2026-12-19): the values as written, shared; other values, 0
/// and −0, and values of another kind each their own; the lists
/// without room to spare, the extension's too.
#[test]
fn values_the_same_are_held_once() {
    let mut text = String::from("id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n");
    for (id, z, support) in [
        ("A", 0, "\"fixed\""),
        ("B", 10, "\"fixed\""),
        ("C", 20, "\"pinned\""),
        ("D", 30, "\"pinned\""),
    ] {
        text.push_str(&format!(
            "[[node]]\nid = \"{id}\"\npoint = [\"0 m\", \"0 m\", \"{z} m\"]\nsupport = {support}\n"
        ));
    }
    for (id, nodes, rest) in [
        (
            "m1",
            "\"A\", \"B\"",
            "design = {class = 'bracing', thickness = 0.0}\nroll = 0.0\n",
        ),
        (
            "m2",
            "\"B\", \"C\"",
            "design = {class = 'bracing', thickness = 0.0}\nroll = -0.0\n",
        ),
        (
            "m3",
            "\"A\", \"C\"",
            "design = {class = 'leg', thickness = 0.0}\nroll = 0\n",
        ),
        (
            "m4",
            "\"C\", \"D\"",
            "design = {class = 'bracing', thickness = -0.0}\nlk = \"2 m\"\n",
        ),
    ] {
        text.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [{nodes}]\n{rest}"
        ));
    }
    text.push_str("[[extension]]\nname = \"+3\"\ndz = \"3 m\"\n");
    text.push_str("[[extension.node]]\nid = \"E\"\npoint = [\"1 m\", \"0 m\", \"-3 m\"]\nsupport = \"fixed\"\n");
    text.push_str("[[extension.member]]\nid = \"e1\"\nnodes = [\"E\", \"A\"]\ndesign = {class = 'bracing', thickness = 0.0}\n");
    let t = StructureType::parse(Path::new("t.ohls"), &text).unwrap();
    let m = |id: &str| {
        t.members
            .iter()
            .chain(&t.extensions[0].members)
            .find(|m| m.id == id)
            .unwrap()
    };
    let same = |a: &Option<Shared>, b: &Option<Shared>| {
        std::sync::Arc::ptr_eq(a.as_ref().unwrap(), b.as_ref().unwrap())
    };
    // As written.
    let d = m("m1").design.as_deref().unwrap();
    assert_eq!(
        d.get("class").and_then(toml::Value::as_str),
        Some("bracing")
    );
    assert_eq!(m("m3").roll.as_deref(), Some(&toml::Value::Integer(0)));
    assert_eq!(
        m("m2")
            .roll
            .as_deref()
            .and_then(toml::Value::as_float)
            .map(f64::to_bits),
        Some((-0.0f64).to_bits())
    );
    assert_eq!(
        m("m4").lk.as_deref().and_then(toml::Value::as_str),
        Some("2 m")
    );
    // Shared where the same to the last bit, the extension's too.
    assert!(same(&m("m1").design, &m("m2").design));
    assert!(same(&m("m1").design, &m("e1").design));
    assert!(same(&t.nodes[0].support, &t.nodes[1].support));
    assert!(same(&t.nodes[0].support, &t.extensions[0].nodes[0].support));
    // Not shared: another value, −0, another kind.
    assert!(!same(&m("m1").design, &m("m3").design));
    assert!(!same(&m("m1").design, &m("m4").design));
    assert!(!same(&m("m1").roll, &m("m2").roll));
    assert!(!same(&m("m1").roll, &m("m3").roll));
    assert!(!same(&t.nodes[0].support, &t.nodes[2].support));
    // The same values as numbers are still equal (as before).
    assert_eq!(m("m1").design, m("m4").design);
    // No room to spare.
    assert_eq!(t.members.capacity(), t.members.len());
    assert_eq!(t.nodes.capacity(), t.nodes.len());
    assert_eq!(t.extensions[0].members.capacity(), 1);
}

/// At most [`SharedValues::MOST`] values are kept to share: the others
/// each held on their own, as written.
#[test]
fn many_values_each_held_as_written() {
    let mut text = String::from(
        "id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n[[node]]\nid = \"A\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n[[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"1 m\"]\n",
    );
    let n = SharedValues::MOST + 10;
    for k in 0..n {
        text.push_str(&format!(
            "[[member]]\nid = \"m{k}\"\nnodes = [\"A\", \"B\"]\nroll = {k}\n"
        ));
    }
    let t = StructureType::parse(Path::new("t.ohls"), &text).unwrap();
    for (k, m) in t.members.iter().enumerate() {
        assert_eq!(m.roll.as_deref(), Some(&toml::Value::Integer(k as i64)));
    }
}
