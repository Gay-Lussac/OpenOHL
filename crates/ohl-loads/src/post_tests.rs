// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Post insulators (decided 2026-11-14): the wire point a post holds is
//! fixed at its top; its load goes to the post's base point with its
//! lever, and the post's own weight and wind at its middle.

use std::path::Path;

use super::*;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

/// Three spans, T2 holding the conductor on an upright post 1.6 m tall
/// (its base A1 at 28.4 m, its top W1 at 30 m).
fn on_a_post() -> Line {
    Line::from_json(POST_LINE).unwrap()
}

const POST_LINE: &str = r#"{
  "format": "ohl-line", "version": 17, "name": "post", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 30], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 28.4]}],
     "strings": [{"label": "P1", "top": "A1", "wire": "W1", "length": 1.6,
                  "angle_deg": 180.0, "weight": 450.0, "wind_area": 0.3,
                  "post": true, "cantilever_load": 8000.0}],
     "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [600, 0, 30], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}}]
}"#;

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"wind\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n",
    )
    .unwrap()
    .cases
}

/// The conductor's load at T2 acts at the post's top: a load of A1 with a
/// lever of 1.6 m up, its moment about A1 = lever × force; the post's own
/// weight and wind at its middle (0.8 m); the clamp does not move.
#[test]
fn a_post_carries_the_wire_to_its_base_with_its_moment() {
    let line = on_a_post();
    line.validate().unwrap();
    let w = weather();
    let cases = vec![LoadCase::from_weather("wind")];
    let r = structure_loads(&line, &library(), &w, &cases, &default_budget()).unwrap();
    let at_t2: Vec<&AttachmentLoad> = r[0]
        .loads
        .iter()
        .filter(|l| l.structure == "T2" && !l.point.is_empty())
        .collect();
    assert!(at_t2.iter().all(|l| l.point == "A1"), "{at_t2:?}");
    let top = at_t2
        .iter()
        .find(|l| (l.lever[2] - 1.6).abs() < 1e-6)
        .expect("the wire's load at the post's top");
    assert!(top.lever[0].abs() < 1e-6 && top.lever[1].abs() < 1e-6);
    assert!(top.label.contains("post"), "{}", top.label);
    // The wind across the line on the wire: a transverse load.
    assert!(top.local[0].abs() > 500.0, "{top:?}");
    let own = at_t2
        .iter()
        .find(|l| (l.lever[2] - 0.8).abs() < 1e-6)
        .expect("the post's own load at its middle");
    assert!((own.local[2] - 450.0).abs() < 1e-6, "{own:?}");
    assert!((own.local[0].abs() - 500.0 * 0.3).abs() < 1e-6, "{own:?}");
    // The moment about the base: the lever (up) × the transverse force.
    let m = crate::capacity::lever_moment(top);
    assert!((m[1] - 1.6 * top.factored[0]).abs() < 1e-6, "{m:?}");
    // The CSV gives it at the end of the post's row.
    let csv = to_csv(&r);
    let row = csv
        .lines()
        .find(|l| l.contains(&top.label))
        .expect("the post's row");
    let last: Vec<f64> = row
        .rsplit(',')
        .take(3)
        .map(|x| x.parse().unwrap())
        .collect();
    assert!((last[1] - m[1]).abs() < 0.1, "{row}");
    // The section's clamp at T2 stays at the post's top.
    let solved = ohl_line::solve::solve_line(&line, &library(), &w[0]);
    let s = solved[0].as_ref().unwrap();
    assert!((s.clamps[1][2] - 30.0).abs() < 1e-9, "{:?}", s.clamps[1]);
}

/// A load case's own wind on the spans ahead (1.5, 2026-12-26) is on the post
/// there: 500 Pa on 0.3 m² is 150 N, now 225 N, at its middle; a lesser wind
/// (0.5) takes none off it. The wire's load is the one the span rules give, and
/// the posts of the same case without rules carry what they did.
#[test]
fn a_load_cases_own_wind_is_in_the_posts_base_load() {
    let line = on_a_post();
    let own = |wind: Option<f64>| {
        let mut c = LoadCase::from_weather("wind");
        c.mirror = false;
        c.spans = (wind.iter())
            .map(|w| SpanRule {
                side: SpanSide::Ahead,
                wind: *w,
                ..SpanRule::default()
            })
            .collect();
        let r = structure_loads(&line, &library(), &weather(), &[c], &default_budget()).unwrap();
        let l = (r[0].loads.iter())
            .find(|l| l.structure == "T2" && (l.lever[2] - 0.8).abs() < 1e-6)
            .unwrap();
        (l.local[0].abs(), l.local[2])
    };
    for (wind, across) in [(None, 150.0), (Some(1.5), 225.0), (Some(0.5), 150.0)] {
        let (x, z) = own(wind);
        assert!((x - across).abs() < 1e-9, "{wind:?}: {x}");
        assert!((z - 450.0).abs() < 1e-9, "{wind:?}: {z}");
    }
}

/// The post's own ice (2026-12-26), by hand: with its ice diameter (220 mm)
/// 20 mm of ice at 900 kg/m³ add 768.500 N at its middle and the wind blows
/// on 0.4264 m² in place of 0.3 m²; the wire's load is the same to the bit.
/// Without the diameter: its bare load, said NOT ON THE SAFE SIDE with what
/// to give, in the case with ice only.
#[test]
fn a_posts_own_ice_is_in_its_base_load() {
    let w = ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"iced\"\ntemperature = \"0 °C\"\nice_thickness = \"20 mm\"\n\
         ice_density = \"900 kg/m³\"\nwind_pressure = \"300 Pa\"\n\
         [[case]]\nname = \"bare\"\ntemperature = \"0 °C\"\nwind_pressure = \"300 Pa\"\n",
    )
    .unwrap()
    .cases;
    let cases = vec![
        LoadCase::from_weather("iced"),
        LoadCase::from_weather("bare"),
    ];
    let bare = on_a_post();
    let mut given = on_a_post();
    given.structures[1].strings[0].ice_diameter = Some(0.22);
    let of = |line: &Line| {
        let r = structure_loads(line, &library(), &w, &cases, &default_budget()).unwrap();
        [0, 1].map(|k| {
            let at = |up: f64| {
                (r[k].loads.iter())
                    .find(|l| l.structure == "T2" && (l.lever[2] - up).abs() < 1e-6)
                    .unwrap()
                    .local
            };
            let said = (r[k].notes.iter())
                .any(|n| n.contains("NOT ON THE SAFE SIDE") && n.contains("ice diameter"));
            (at(1.6), at(0.8), said)
        })
    };
    let ([iced_0, wind_0], [iced, wind]) = (of(&bare), of(&given));
    // The wire's load does not change; nor anything without ice.
    assert_eq!(iced_0.0, iced.0);
    assert_eq!((wind_0.0, wind_0.1), (wind.0, wind.1));
    assert!((iced_0.1[2] - 450.0).abs() < 1e-9 && (iced_0.1[0].abs() - 90.0).abs() < 1e-9);
    assert!((iced.1[2] - 1_218.499_537).abs() < 1e-5, "{iced:?}");
    assert!((iced.1[0].abs() - 127.92).abs() < 1e-9, "{iced:?}");
    assert_eq!(
        [iced_0.2, wind_0.2, iced.2, wind.2],
        [true, false, false, false]
    );
}

/// A level post the wire pulls up (its neighbours 70 m higher): its own ice
/// lowers the pull up and the moment at its base, and the case says so with
/// both values — by hand from the wire's pull: up less 1218.500 N with the
/// ice (a cylinder of 0.26 × 1.64 m at 900 kg/m³ and 450 N) and less 450 N
/// without; the moment 1.6 m × the pull less 0.8 m × the same. Not said of a
/// post pushed down, nor without its ice diameter, nor without ice.
#[test]
fn a_post_pulled_up_says_what_its_ice_takes_off() {
    let w = ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"iced\"\ntemperature = \"0 °C\"\nice_thickness = \"20 mm\"\n\
         ice_density = \"900 kg/m³\"\n\
         [[case]]\nname = \"bare\"\ntemperature = \"0 °C\"\n",
    )
    .unwrap()
    .cases;
    let cases = vec![
        LoadCase::from_weather("iced"),
        LoadCase::from_weather("bare"),
    ];
    let mut up = on_a_post();
    for k in [0, 2] {
        up.structures[k].wires[0].position[2] = 100.0;
    }
    up.structures[1].points[0].position = [300.0, 1.6, 30.0];
    up.structures[1].strings[0].ice_diameter = Some(0.22);
    let mut down = up.clone();
    for k in [0, 2] {
        down.structures[k].wires[0].position[2] = 30.0;
    }
    let mut without = up.clone();
    without.structures[1].strings[0].ice_diameter = None;
    let said = |line: &Line| {
        let r = structure_loads(line, &library(), &w, &cases, &default_budget()).unwrap();
        let pull = (r[0].loads.iter())
            .find(|l| l.structure == "T2" && (size3(l.lever) - 1.6).abs() < 1e-6)
            .unwrap()
            .local;
        let of = [0, 1].map(|k| -> Vec<String> {
            (r[k].notes.iter())
                .filter(|n| n.contains("their own ice is taken as heavy"))
                .cloned()
                .collect()
        });
        (-pull[2], of)
    };
    let (pull, [iced, bare]) = said(&up);
    assert!(pull > 2.0 * 1_218.5, "{pull}");
    assert_eq!((iced.len(), bare.len()), (1, 0));
    let moment = |own: f64| 1.6 * pull - 0.8 * own;
    for words in [
        "NOT ON THE SAFE SIDE".to_owned(),
        format!(
            "P1 on T2 ({:.0} N up, {:.0} N up; {:.0} N·m, {:.0} N·m)",
            pull - 1_218.499_537,
            pull - 450.0,
            moment(1_218.499_537),
            moment(450.0)
        ),
    ] {
        assert!(iced[0].contains(&words), "{words}\n{}", iced[0]);
    }
    let (pull, [iced, bare]) = said(&down);
    assert!(pull < 0.0 && iced.is_empty() && bare.is_empty(), "{iced:?}");
    assert!(said(&without).1.iter().all(Vec::is_empty));
}

fn size3(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// A post holds its wire point alone and is no strain string; its ratings
/// and exit angles are a post's only.
#[test]
fn a_post_is_checked() {
    let mut line = on_a_post();
    line.structures[1].strings[0].strain = true;
    assert!(line.validate().is_err());
    let mut line = on_a_post();
    line.structures[1].strings[0].post = false;
    assert!(line.validate().is_err(), "a cantilever load on a string");
    let mut line = on_a_post();
    line.structures[1].strings[0].exit_angle_deg = Some(120.0);
    assert!(line.validate().is_err());
    // Written as version 17 (a line without a post: older).
    assert!(on_a_post().to_json().contains("\"version\": 17"));
}

/// `on_a_post`'s T2 given by a structure type holding the same post
/// (structure file version 13, 2026-11-15): its point A1 28.4 m up, the
/// upright post P1 1.6 m tall on it.
const POST_TYPE: &str = "format = \"ohl-structure\"\nversion = 13\nid = \"PT\"\nname = \"post\"\n\
    kind = \"pole\"\n\
    [[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"28.4 m\"]\n\
    [[wire]]\nlabel = \"W1\"\nset = 1\n\
    [[string]]\nlabel = \"P1\"\ntop = \"A1\"\nwire = \"W1\"\nlength = \"1.6 m\"\n\
    angle = \"180 deg\"\nweight = \"450 N\"\nwind_area = \"0.3 m²\"\npost = true\n\
    cantilever_load = \"8 kN\"\n";

/// A typed structure's post loads its structure as the same post made by
/// hand: every load at T2 — the wires' at the post's top with its lever,
/// the post's own weight and wind at its middle — and the post's check
/// values are the same.
#[test]
fn a_typed_post_loads_as_one_made_by_hand() {
    let by_hand = on_a_post();
    let mut types = ohl_structures::StructureLibrary::default();
    let path = Path::new("PT.ohls");
    types
        .insert(
            path,
            <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(path, POST_TYPE)
                .unwrap(),
        )
        .unwrap();
    let mut typed = on_a_post();
    let t2 = &mut typed.structures[1];
    t2.points.clear();
    t2.strings.clear();
    t2.wires.clear();
    t2.structure_type = Some("PT".into());
    let typed = typed
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    let p1 = typed.structures[1].string("P1").unwrap();
    assert!(p1.post && p1.cantilever_load == Some(8000.0));
    let w = weather();
    let cases = vec![LoadCase::from_weather("wind")];
    let at_t2 = |line: &Line| -> Vec<AttachmentLoad> {
        let r = structure_loads(line, &library(), &w, &cases, &default_budget()).unwrap();
        r[0].loads
            .iter()
            .filter(|l| l.structure == "T2")
            .cloned()
            .collect()
    };
    let (a, b) = (at_t2(&by_hand), at_t2(&typed));
    assert_eq!(a.len(), b.len());
    assert!(a.len() >= 2, "{a:?}");
    let near =
        |x: [f64; 3], y: [f64; 3]| (0..3).all(|k| (x[k] - y[k]).abs() < 1e-6 * (1.0 + x[k].abs()));
    for (x, y) in a.iter().zip(&b) {
        assert_eq!((&x.point, &x.label), (&y.point, &y.label));
        assert!(near(x.local, y.local), "{x:?}\n{y:?}");
        assert!(
            near(x.lever, y.lever) && near(x.couple, y.couple),
            "{x:?}\n{y:?}"
        );
        assert!(near(
            x.moments_by_component()[0],
            y.moments_by_component()[0]
        ));
    }
    // The post's check values.
    let posts = |line: &Line| {
        let s = ohl_line::solve::solve_line(line, &library(), &w[0]);
        let shapes: Vec<_> = s.into_iter().map(Result::unwrap).collect();
        ohl_line::post::post_loads(line, &library(), &w[0], &shapes)
    };
    let (pa, pb) = (posts(&by_hand), posts(&typed));
    assert_eq!(pa.len(), 1);
    assert_eq!(pb.len(), 1);
    assert!((pa[0].cantilever() - pb[0].cantilever()).abs() < 1e-6 * pa[0].cantilever());
    assert!((pa[0].compression() - pb[0].compression()).abs() < 1e-6 * (1.0 + pa[0].compression()));
}

/// `on_a_post` with a jumper from the post's top (T2 W1) to a wire point
/// fixed to T2 3 m to the side and 1.5 m lower (W2, no section ends
/// there), stiff (400 N·m²; else none: hinged), held level at the post's
/// clamp.
pub(super) fn with_a_jumper(stiff: bool) -> Line {
    let t2 = r#""wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]}"#;
    assert!(POST_LINE.contains(t2));
    let json = POST_LINE
        .replace(
            t2,
            r#""wires": [{"label": "W1", "position": [300, 0, 30], "set": 1},
                         {"label": "W2", "position": [300, 3, 28.5], "set": 2}]}"#,
        )
        .replace(
            r#""sections":"#,
            &format!(
                r#""jumpers": [{{"id": "J", "cable": "acsr-drake-26-7",
                    "from": {{"structure": "T2", "set": 1}}, "to": {{"structure": "T2", "set": 2}},
                    "sag": 0.5, "temperature": 15.0{}}}],
                  "sections":"#,
                if stiff {
                    r#", "bending_stiffness": 400.0"#
                } else {
                    r#", "bending_stiffness": 0.0"#
                }
            ),
        );
    Line::from_json(&json).unwrap()
}

/// The vertical load (down) at T2's point `point` with a lever of `lever`
/// m up.
fn down_at(r: &CaseLoads, point: &str, lever: f64) -> f64 {
    r.loads
        .iter()
        .filter(|l| l.structure == "T2" && l.point == point && (l.lever[2] - lever).abs() < 1e-6)
        .map(|l| l.local[2])
        .sum()
}

/// A jumper ending at a post's top: its end load reaches the post's base
/// with the post's lever (before 2026-11-14 a clamp fixed to the
/// structure dropped it), and its other end — a wire point no section
/// ends at — is loaded too; stiff, held level in the post's clamp, it puts
/// a moment on the clamp, added to the base's.
#[test]
fn a_jumper_on_a_post_reaches_its_base() {
    let w = weather();
    let cases = vec![LoadCase::from_weather("wind")];
    let lib = library();
    let plain = structure_loads(&on_a_post(), &lib, &w, &cases, &default_budget()).unwrap();
    let line = with_a_jumper(true);
    line.validate().unwrap();
    let r = structure_loads(&line, &lib, &w, &cases, &default_budget()).unwrap();
    // Its own pull at both ends (2026-12-29): together its weight, 7.74 m of it
    // (held level in the clamp it needs so much wire for its sag; a parabola
    // has 3.51 m), the most of it at the end below.
    let of_jumper = |r: &CaseLoads| {
        let more = down_at(r, "A1", 1.6) - down_at(&plain[0], "A1", 1.6);
        (more, down_at(r, "W2", 0.0))
    };
    let weight = lib.get("acsr-drake-26-7").unwrap().weight().si();
    let (more, far) = of_jumper(&r[0]);
    // The jumper's clamp moment, on its own and in the post's loads.
    let solved = ohl_line::solve::solve_line(&line, &lib, &w[0]);
    let shapes: Vec<_> = solved.into_iter().map(Result::unwrap).collect();
    let j =
        ohl_line::jumper::solve_one_jumper(&line, &lib, &w[0], &shapes, &line.jumpers[0]).unwrap();
    assert!((j.unstressed_length - 7.74).abs() < 0.01);
    assert!((more + far - weight * j.unstressed_length).abs() < 0.5);
    assert!((more + j.end_forces[0][2]).abs() < 0.5, "{more} {far}");
    assert!((far + j.end_forces[1][2]).abs() < 0.5, "{more} {far}");
    let m = j.end_moments[0];
    let size = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
    assert!(size > 1.0, "{m:?}");
    assert_eq!(j.end_moments[1], [0.0; 3], "a hinged end");
    let posts = ohl_line::post::post_loads(&line, &lib, &w[0], &shapes);
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].clamp_moment, m);
    // With the line's lookups open (O17, item 14's question 31,
    // 2026-12-11): the post's loads and the structure loads as with every
    // lookup searched as before, bit for bit.
    let searched =
        ohl_line::lookups::searched(|| ohl_line::post::post_loads(&line, &lib, &w[0], &shapes));
    assert!(format!("{posts:?}") == format!("{searched:?}"));
    let loads = || {
        format!(
            "{:?}",
            structure_loads(&line, &lib, &w, &cases, &default_budget())
        )
    };
    assert!(loads() == ohl_line::lookups::searched(loads));
    assert!(posts[0].cantilever() > 0.0 && posts[0].compression() > 0.0);
    // In the structure loads: a moment of its own at A1, with the post's
    // lever.
    let couple: Vec<&AttachmentLoad> = r[0]
        .loads
        .iter()
        .filter(|l| l.structure == "T2" && l.couple != [0.0; 3])
        .collect();
    assert_eq!(couple.len(), 1, "{couple:?}");
    assert_eq!(couple[0].point, "A1");
    let c = couple[0].couple;
    assert!(((c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt() - size).abs() < 1e-6 * size);
    // Without a bending stiffness: no moment, its weight (3.51 m).
    let line = with_a_jumper(false);
    let r = structure_loads(&line, &lib, &w, &cases, &default_budget()).unwrap();
    assert!(r[0].loads.iter().all(|l| l.couple == [0.0; 3]));
    let (more, far) = of_jumper(&r[0]);
    assert!((more + far - weight * 3.5103).abs() < 0.5, "{more} {far}");
}

/// A braced line post: a hinged post standing level 1.5 m out from A1,
/// a brace from A2 1.5 m above A1 to its top. Under the conductor's weight
/// the post pushes and the brace pulls; alone, a hinged post is refused.
#[test]
fn a_braced_post_pushes_and_its_brace_pulls() {
    let mut line = on_a_post();
    let t2 = &mut line.structures[1];
    t2.wires[0].position = [300.0, -1.5, 28.4];
    let a2 = {
        let mut a = t2.points[0].clone();
        a.label = "A2".into();
        a.position = [300.0, 0.0, 29.9];
        a
    };
    t2.points.push(a2);
    let post = &mut t2.strings[0];
    post.hinged = true;
    post.angle_deg = 90.0;
    post.length = 1.5;
    post.cantilever_load = None;
    let alone = line.clone();
    assert!(alone.validate().is_err(), "a hinged post needs a brace");
    let brace = ohl_line::InsulatorString {
        label: "B1".into(),
        top: "A2".into(),
        wire: "W1".into(),
        length: (1.5f64 * 1.5 * 2.0).sqrt(),
        weight: 200.0,
        ..Default::default()
    };
    line.structures[1].strings.push(brace);
    line.validate().unwrap();
    let still =
        ohl_weather::WeatherCases::parse("[[case]]\nname = \"still\"\ntemperature = \"10 °C\"\n")
            .unwrap()
            .cases;
    let s = ohl_line::solve::solve_line(&line, &library(), &still[0]);
    let s = s[0].as_ref().unwrap();
    let force = |label: &str| {
        s.strings[1]
            .iter()
            .find(|x| x.label == label)
            .unwrap_or_else(|| panic!("{label}: {:?}", s.strings[1]))
            .force
    };
    assert!(force("P1") < -100.0, "the post pushes: {}", force("P1"));
    assert!(force("B1") > 100.0, "the brace pulls: {}", force("B1"));
    // Statics: the brace at 45° carries the weight on the clamp, the post
    // its horizontal part.
    assert!((force("P1") + force("B1") / 2f64.sqrt()).abs() < 0.05 * force("B1"));
}

/// `on_a_post` with, at T2, a hinged post P3 standing level 1.5 m out to
/// the left (+y) from A3 (300, 1, 27), braced by B3 from A4 1.5 m straight
/// above A3, holding W3 (set 3) — it turns freely about the vertical
/// through A3 and A4 — and a jumper J from the conductor's clamp (set 1) to
/// W3, no bending stiffness; and a second such post P5 out to the right
/// holding W5, to which nothing is attached.
pub(super) fn with_pivoting_posts() -> Line {
    let t2 = r#""wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]}"#;
    let points = r#""points": [{"label": "A1", "position": [300, 0, 28.4]}],"#;
    assert!(POST_LINE.contains(t2) && POST_LINE.contains(points));
    let json = POST_LINE
        .replace(
            points,
            r#""points": [{"label": "A1", "position": [300, 0, 28.4]},
                         {"label": "A3", "position": [300, 1, 27]},
                         {"label": "A4", "position": [300, 1, 28.5]},
                         {"label": "A5", "position": [300, -1, 27]},
                         {"label": "A6", "position": [300, -1, 28.5]}],"#,
        )
        .replace(
            t2,
            r#""wires": [{"label": "W1", "position": [300, 0, 30], "set": 1},
                         {"label": "W3", "position": [300, 2.5, 27], "set": 3},
                         {"label": "W5", "position": [300, -2.5, 27]}]}"#,
        )
        .replace(
            r#""cantilever_load": 8000.0}],"#,
            r#""cantilever_load": 8000.0},
               {"label": "P3", "top": "A3", "wire": "W3", "length": 1.5, "angle_deg": 90.0,
                "direction_deg": 270.0, "weight": 300.0, "post": true, "hinged": true},
               {"label": "B3", "top": "A4", "wire": "W3", "length": 2.1213203, "weight": 100.0},
               {"label": "P5", "top": "A5", "wire": "W5", "length": 1.5, "angle_deg": 90.0,
                "direction_deg": 90.0, "weight": 300.0, "post": true, "hinged": true},
               {"label": "B5", "top": "A6", "wire": "W5", "length": 2.1213203, "weight": 100.0}],"#,
        )
        .replace(
            r#""sections":"#,
            r#""jumpers": [{"id": "J", "cable": "acsr-drake-26-7",
                "from": {"structure": "T2", "set": 1}, "to": {"structure": "T2", "set": 3},
                "sag": 0.5, "temperature": 15.0, "bending_stiffness": 0.0}],
              "sections":"#,
        );
    let line = Line::from_json(&json).unwrap();
    line.validate().unwrap();
    line
}

/// A pivoting post holding only a jumper's end, **solved together with
/// its jumper** (decided 2026-11-15: "Should the jumper be solved together
/// with the post? — yes"). The jumper J runs from the conductor's clamp at
/// (300, 0, 30) to P3's top: its pull draws the top towards that clamp,
/// whose place in plan lies inside the post's circle about the vertical
/// through A3 (300, 1); the wind (500 Pa) pushes the jumper, which lies
/// across the line, ahead. Turned alone under the jumper's estimated load
/// as given (before), the 28 N of wind along the line turned it 90° (its
/// forces' directions noted NOT ON THE SAFE SIDE). Solved together, the
/// jumper's end moving with the top, it settles about 107° round, where the
/// wind's push and the pull towards the conductor's clamp balance about the
/// axis — every direction consistent: the jumper's pull on the top has no
/// moment about the axis there, and A3 and A4 take
/// the statics of the post and brace at that top
/// ([`ohl_line::post::hinged_post_loads`]: the post pushes, the brace
/// pulls, each with half its weight; frictionless, nothing more at A3). A
/// post to which nothing is attached is said to be free; its own weight and
/// its brace's (300 N and 100 N) are on their points as they hang (2026-12-27;
/// before, not computed): the wind on them is none here (no wind area).
#[test]
fn a_jumper_holds_a_pivoting_post() {
    let line = with_pivoting_posts();
    let w = weather();
    let cases = vec![LoadCase::from_weather("wind")];
    let lib = library();
    let r = structure_loads(&line, &lib, &w, &cases, &default_budget()).unwrap();
    assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
    let at = |point: &str| -> [f64; 3] {
        r[0].loads
            .iter()
            .filter(|l| l.structure == "T2" && l.point == point)
            .fold([0.0; 3], |a, l| [0, 1, 2].map(|k| a[k] + l.force[k]))
    };
    let solved: Vec<_> = ohl_line::solve::solve_line(&line, &lib, &w[0])
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let shape = ohl_line::jumper::solve_jumpers(&line, &lib, &w[0], &solved)
        .remove(0)
        .unwrap();
    let pivot = &shape.pivots[0];
    assert_eq!((pivot.post.as_str(), pivot.wire.as_str()), ("P3", "W3"));
    assert!(!pivot.stuck && pivot.hinge_moment == 0.0, "{pivot:?}");
    // Turned about 107°: the jumper's wind (its direction as on the
    // jumper as given, which lies across the line) against its pull
    // towards the conductor's clamp.
    assert!(
        pivot.turn_deg.abs() > 95.0 && pivot.turn_deg.abs() < 120.0,
        "{pivot:?}"
    );
    let c = pivot.clamp;
    assert!((c[2] - 27.0).abs() < 1e-9, "{c:?}");
    let radius = (c[0] - 300.0).hypot(c[1] - 1.0);
    assert!((radius - 1.5).abs() < 1e-9, "{c:?}");
    // The jumper's end on it; its pull without a moment about the axis.
    let end = shape.points.last().unwrap();
    assert!(
        (0..3).all(|k| (end[k] - c[k]).abs() < 1e-9),
        "{end:?} {c:?}"
    );
    let pull = shape.end_forces[1];
    let (rx, ry) = (c[0] - 300.0, c[1] - 1.0);
    let moment = rx * pull[1] - ry * pull[0];
    assert!(
        moment.abs() < 1e-6 * (1.0 + pull[0].hypot(pull[1])),
        "{moment} {pull:?}"
    );
    // The loads at A3 and A4: the statics at that top.
    let t2 = line.structure("T2").unwrap();
    let (members, (_, _, force, couple)) = ohl_line::post::hinged_post_loads(
        t2,
        "W3",
        pull,
        shape.end_moments[1],
        Some(pivot),
        [0.0; 3],
        line.defaults.insulator_stiffness,
    )
    .unwrap();
    assert!(force.iter().all(|x| x.abs() < 1e-9) && couple.iter().all(|x| x.abs() < 1e-9));
    let (post, brace) = (&members[0], &members[1]);
    assert_eq!((post.top.as_str(), brace.top.as_str()), ("A3", "A4"));
    assert!(post.force < 0.0 && brace.force > 0.0, "{members:?}");
    for (point, member) in [("A3", post), ("A4", brace)] {
        let (got, expected) = (at(point), member.on_top);
        assert!(
            (0..3).all(|k| (got[k] - expected[k]).abs() < 1e-6 * (1.0 + expected[k].abs())),
            "{point}: {got:?} {expected:?}"
        );
    }
    // The post pushes A3 away from its top: along the post as it settled.
    let a3 = at("A3");
    let along = [300.0 - c[0], 1.0 - c[1]];
    let n = along[0].hypot(along[1]);
    let plan = a3[0].hypot(a3[1]);
    assert!(
        (a3[0] * along[0] + a3[1] * along[1]) / (n * plan) > 0.999,
        "{a3:?} {c:?}"
    );
    // Said with the case: solved together with its jumpers, its
    // frictionless hinge NOT ON THE SAFE SIDE for the longitudinal load.
    let note = r[0]
        .notes
        .iter()
        .find(|n| n.starts_with("hinged post P3 at T2 pivots"))
        .unwrap_or_else(|| panic!("{:?}", r[0].notes));
    assert!(
        note.contains("solved together with it") && note.contains("NOT ON THE SAFE SIDE"),
        "{note}"
    );
    // The free post: said; A5 and A6 carry its and its brace's weight.
    let note = r[0]
        .notes
        .iter()
        .find(|n| n.starts_with("hinged post P5 at T2: nothing holds it (free to pivot)"))
        .unwrap_or_else(|| panic!("{:?}", r[0].notes));
    assert!(!note.contains("NOT ON THE SAFE SIDE"), "{note}");
    let (a5, a6) = (at("A5"), at("A6"));
    assert!((a5[2] + a6[2] + 400.0).abs() < 1e-6, "{a5:?} {a6:?}");
    // The brace pulls A6 out towards the post's top, the post pushes A5 back
    // by as much: a couple of 1.5 m × what hangs at the top (half of each,
    // 200 N) over the 1.5 m between them. No force of its own in plan.
    assert!((a5[1] + a6[1]).abs() < 1e-6, "{a5:?} {a6:?}");
    assert!((a6[1].abs() - 200.0).abs() < 1.0, "{a5:?} {a6:?}");
}

/// `on_a_post` with a jumper of its own at T2 between two wire points fixed
/// to it (W5 and W6, 6 m apart along the line at 30 m), 7.2 m long, no
/// bending stiffness, passing at its middle through the clamp of a second
/// post: P4, 1.5 m, 300 N, 0.2 m², its top W4 at (300, 2, 28.5) without a
/// set, standing upright on A4 — or level, out from A4 (`level`).
pub(super) fn with_a_jumper_through_a_post(level: bool) -> Line {
    let t2 = r#""wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]}"#;
    let json = POST_LINE
        .replace(
            t2,
            r#""wires": [{"label": "W1", "position": [300, 0, 30], "set": 1},
                         {"label": "W4", "position": [300, 2, 28.5]},
                         {"label": "W5", "position": [297, 2, 30], "set": 5},
                         {"label": "W6", "position": [303, 2, 30], "set": 6}]}"#,
        )
        .replace(
            r#""sections":"#,
            r#""jumpers": [{"id": "J", "cable": "acsr-drake-26-7", "length": 7.2,
                    "temperature": 10.0, "bending_stiffness": 0.0,
                    "from": {"structure": "T2", "set": 5}, "to": {"structure": "T2", "set": 6}}],
                  "sections":"#,
        );
    let mut line = Line::from_json(&json).unwrap();
    let t2 = &mut line.structures[1];
    t2.points.push(ohl_line::StructurePoint {
        label: "A4".into(),
        position: if level {
            [300.0, 0.5, 28.5]
        } else {
            [300.0, 2.0, 27.0]
        },
        ..Default::default()
    });
    t2.strings.push(ohl_line::InsulatorString {
        label: "P4".into(),
        top: "A4".into(),
        wire: "W4".into(),
        weight: 300.0,
        wind_area: 0.2,
        post: true,
        ..Default::default()
    });
    line.jumpers[0].edit_supports(|c| c.push(ohl_line::JumperClamp::new("W4", 0.5)));
    line.validate().unwrap();
    line
}

/// A jumper passing through a fixed post's clamp (2026-12-26): its force on
/// the post's top goes to the post's base with the post's lever; the post's
/// own weight and wind are at its middle, once. By hand, symmetric about the
/// post: the two halves' pulls along the line cancel, so nothing is left
/// along it; across it the wind on half the jumper (the quarter next to the
/// post of each half); down the weight that hangs on it.
#[test]
fn a_jumper_through_a_post_loads_its_base_once() {
    let lib = library();
    let cases = |w: &[WeatherCase]| -> Vec<LoadCase> {
        w.iter().map(|w| LoadCase::from_weather(&w.name)).collect()
    };
    let mut w = weather();
    let mut still = w[0].clone();
    still.name = "still".into();
    still.wind_pressure = ohl_core::units::Stress::from_pascals(0.0);
    w.push(still);
    for level in [false, true] {
        let line = with_a_jumper_through_a_post(level);
        let r = structure_loads(&line, &lib, &w, &cases(&w), &default_budget()).unwrap();
        assert!(
            (r[0].notes.iter()).any(|n| n.contains("free to turn") && n.contains("J through P4")),
            "{:?}",
            r[0].notes
        );
        for (case, r) in w.iter().zip(&r) {
            let solved: Vec<_> = ohl_line::solve::solve_line(&line, &lib, case)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            let j =
                ohl_line::jumper::solve_one_jumper(&line, &lib, case, &solved, &line.jumpers[0])
                    .unwrap();
            let on = j.supports[0].strings[0].on_post.unwrap();
            let at_a4: Vec<&AttachmentLoad> = r
                .loads
                .iter()
                .filter(|l| l.structure == "T2" && l.point == "A4")
                .collect();
            assert_eq!(at_a4.len(), 2, "the jumper's and its own: {at_a4:?}");
            // The jumper's, at the post's top.
            // (In the structure's axes, right, ahead, up: north is to the
            // left of a line going east.)
            let lever = if level {
                [-1.5, 0.0, 0.0]
            } else {
                [0.0, 0.0, 1.5]
            };
            let near =
                |a: [f64; 3], b: [f64; 3], tol: f64| (0..3).all(|k| (a[k] - b[k]).abs() < tol);
            let top = at_a4.iter().find(|l| near(l.lever, lever, 1e-6)).unwrap();
            assert!(near(top.force, on, 1e-6), "{:?} {on:?}", top.force);
            // Its own, once: half as far out.
            let own = at_a4
                .iter()
                .find(|l| near(l.lever, lever.map(|x| 0.5 * x), 1e-6))
                .unwrap();
            let p = case.wind_pressure.si();
            assert!((own.force[2] + 300.0).abs() < 1e-9, "{own:?}");
            assert!((own.force[1].abs() - 0.2 * p).abs() < 1e-6, "{own:?}");
            // By hand. q: the weight of a metre as cut (10 °C). The post's top
            // is lower than the jumper's ends: they carry more than half of
            // it.
            let q = lib
                .get("acsr-drake-26-7")
                .unwrap()
                .weight_at(ohl_core::units::Temperature::from_celsius(10.0))
                .si();
            assert!(on[0].abs() < 0.01, "nothing along the line: {on:?}");
            assert!(on[2].abs() < 0.5 * q * 7.2, "{on:?}");
            // The ends' pulls and the post's together: the whole jumper.
            let sum = [0, 1, 2].map(|k| on[k] + j.end_forces[0][k] + j.end_forces[1][k]);
            assert!((sum[2] + q * 7.2).abs() < 0.01, "{sum:?}");
            if p > 0.0 {
                assert!(on[1].abs() > 1.0 && on[1] * own.force[1] > 0.0, "{on:?}");
                assert!(on[1].abs() < 0.75 * sum[1].abs());
            } else {
                assert!(on[1].abs() < 0.01, "{on:?}");
            }
            // The moment about the base (lever × force), by component.
            let m = top
                .moments_by_component()
                .iter()
                .fold([0.0; 3], |a, x| [0, 1, 2].map(|k| a[k] + x[k]));
            let size = m.iter().map(|x| x * x).sum::<f64>().sqrt();
            let by_hand = 1.5 * if level { on[2].abs() } else { on[1].abs() };
            assert!((size - by_hand).abs() < 0.02, "{size} {by_hand}");
        }
    }
}

/// [`on_a_post`] with its post hanging from a point above the wire.
fn hanging() -> Line {
    let mut line = on_a_post();
    let t = &mut line.structures[1];
    t.points[0].position[2] = 31.6;
    t.strings[0].angle_deg = 0.0;
    line.validate().unwrap();
    line
}

/// The same line with post `label` at T2 giving way by 50 mm under 1 kN.
fn giving_way(line: &Line, label: &str) -> Line {
    let mut line = line.clone();
    let post = (line.structures[1].strings.iter_mut())
        .find(|x| x.label == label)
        .unwrap();
    post.deflection = Some(ohl_structures::insulators::PostDeflection {
        by: 0.05,
        under: 1000.0,
    });
    line.validate().unwrap();
    line
}

/// The load at `point` of T2 farthest from it: the wire's at the post's top.
fn at_top<'a>(r: &'a CaseLoads, point: &str) -> &'a AttachmentLoad {
    let size = |l: &AttachmentLoad| size3(l.lever);
    (r.loads.iter())
        .filter(|l| l.structure == "T2" && l.point == point)
        .max_by(|a, b| size(a).total_cmp(&size(b)))
        .unwrap()
}

/// A post that gives way (2026-12-28), holding a section's clamp or a
/// jumper's: its base takes, component by component, the larger of the loads
/// solved with its top where it moves to and of those of the rigid post, the
/// first with the moment of the top's way, u × F. Its own weight and wind,
/// and every load elsewhere, are no smaller than the rigid post's.
#[test]
fn a_post_that_gives_way_loads_its_base_with_the_larger() {
    let lib = library();
    let w = weather();
    let mut case = LoadCase::from_weather("wind");
    case.mirror = false;
    for (bare, label, point) in [
        (on_a_post(), "P1", "A1"),
        (hanging(), "P1", "A1"),
        (with_a_jumper_through_a_post(false), "P4", "A4"),
        (with_a_jumper_through_a_post(true), "P4", "A4"),
    ] {
        let line = giving_way(&bare, label);
        let of = |l: &Line| {
            structure_loads(l, &lib, &w, std::slice::from_ref(&case), &default_budget())
                .unwrap()
                .remove(0)
        };
        let (given, rigid) = (of(&line), of(&bare));
        // Where the top is and what pulls on it.
        let sections: Vec<_> = ohl_line::solve::solve_line(&line, &lib, &w[0])
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let (top, on) = if label == "P1" {
            let s = &sections[0];
            (s.clamps[1], s.attachment_loads[1][0].force)
        } else {
            let j = ohl_line::jumper::solve_jumpers(&line, &lib, &w[0], &sections).remove(0);
            let s = &j.unwrap().supports[0];
            (s.clamp, s.strings[0].on_post.unwrap())
        };
        let post = line.structures[1].any_post_at(if label == "P1" { "W1" } else { "W4" });
        let wire = &post.unwrap().wire;
        let drawn = line.structures[1].wire(wire).unwrap().position;
        let u = [0, 1, 2].map(|k| top[k] - drawn[k]);
        assert!(size3(u) > 1e-4, "{label} {u:?}");
        // T2 looks east: right is south, ahead east.
        let local = |f: [f64; 3]| [-f[1], f[0], f[2]];
        let moment = local([
            u[1] * on[2] - u[2] * on[1],
            u[2] * on[0] - u[0] * on[2],
            u[0] * on[1] - u[1] * on[0],
        ]);
        let (l, r) = (at_top(&given, point), at_top(&rigid, point));
        assert_eq!((l.lever, l.point.as_str()), (r.lever, r.point.as_str()));
        let way = local(on);
        for (k, way) in way.iter().enumerate() {
            let largest = way.abs().max(r.local[k].abs());
            assert!(
                (l.local[k].abs() - largest).abs() < 0.01,
                "{label} {k}: {l:?}"
            );
        }
        // Its moment about the base, the force's at the lever and its own.
        let about = |l: &AttachmentLoad| {
            let of = l.moments_by_component();
            [0, 1, 2].map(|k| of.iter().map(|m| m[k]).sum::<f64>() + l.couple[k])
        };
        let arm = post_ice::cross(l.lever, way);
        let (all, stiff) = (about(l), about(r));
        for k in 0..3 {
            let largest = (arm[k] + moment[k]).abs().max(stiff[k].abs());
            assert!(
                (all[k].abs() - largest).abs() < 0.05,
                "{label} {k}: {l:?} {r:?}"
            );
        }
        if bare.structures[1].strings[0].angle_deg == 0.0 {
            // (The pull down on the top moved aside turns it back.)
            assert!((arm[1] + moment[1]).abs() < 0.95 * stiff[1].abs());
        }
        for r in &rigid.loads {
            let l = (given.loads.iter())
                .find(|l| {
                    (&l.structure, &l.point, &l.label, l.lever)
                        == (&r.structure, &r.point, &r.label, r.lever)
                })
                .unwrap();
            for k in 0..3 {
                assert!(l.factored[k].abs() >= r.factored[k].abs(), "{l:?} {r:?}");
            }
        }
        assert!(given.parts.is_empty());
        let says = |r: &CaseLoads| (r.notes.iter()).any(|n| n.contains("giving way at their top"));
        assert_eq!((says(&given), says(&rigid)), (true, false));
    }
}

/// A break in every span in turn: the post gives way in each, and no load is
/// smaller than with it rigid.
#[test]
fn a_post_gives_way_with_a_wire_broken_too() {
    let lib = library();
    let w = weather();
    let bare = on_a_post();
    let line = giving_way(&bare, "P1");
    let mut broken = LoadCase::from_weather("wind");
    broken.broken = Some(BrokenWire {
        section: "S".into(),
        span: BrokenSpan::Every,
        set: None,
        subconductors: None,
    });
    let of = |l: &Line| {
        structure_loads(
            l,
            &lib,
            &w,
            std::slice::from_ref(&broken),
            &default_budget(),
        )
        .unwrap()
        .remove(0)
    };
    let (given, rigid) = (of(&line), of(&bare));
    assert!(given.failed.is_empty(), "{:?}", given.failed);
    let (l, r) = (at_top(&given, "A1"), at_top(&rigid, "A1"));
    assert!(
        r.factored[1].abs() > 1000.0,
        "the break's pull along: {r:?}"
    );
    for k in 0..3 {
        assert!(l.factored[k].abs() >= r.factored[k].abs(), "{l:?} {r:?}");
    }
}

/// Two solves with a component of opposite signs: the larger is kept, and the
/// note names the point; with the same sign, or one of them next to nothing,
/// nothing is said.
#[test]
fn a_load_that_turns_between_the_two_is_said() {
    let (lib, w) = (library(), weather());
    let r = structure_loads(
        &on_a_post(),
        &lib,
        &w,
        &[LoadCase::from_weather("wind")],
        &default_budget(),
    )
    .unwrap()
    .remove(0);
    let base = at_top(&r, "A1").clone();
    let out = |along: f64| {
        let mut l = base.clone();
        (l.local[1], l.factored[1]) = (along, along);
        let at = [(("T2".to_owned(), "A1".to_owned()), l)]
            .into_iter()
            .collect();
        CaseOut {
            rigid: (at, Vec::new(), Vec::new(), Vec::new()),
            lifted: Default::default(),
            relieved: Default::default(),
            turned: Default::default(),
            own_pull: Default::default(),
            broken_slack: Default::default(),
            flexible: None,
        }
    };
    for (way, rigid, kept, said) in [
        (300.0, -900.0, -900.0, true),
        (300.0, 900.0, 900.0, false),
        (1200.0, -900.0, 1200.0, true),
        (3.0, -900.0, -900.0, false),
    ] {
        let both = post_deflection::larger(out(way), out(rigid), &on_a_post());
        let l = both.rigid.0.values().next().unwrap();
        assert_eq!(l.factored[1], kept);
        let note = both.turned.note();
        assert_eq!(note.is_some(), said, "{way} {rigid}");
        if let Some(n) = note {
            assert!(
                n.starts_with("NOT ON THE SAFE SIDE") && n.contains(" on T2"),
                "{n}"
            );
        }
    }
}

/// A clamp held in the post's exit direction (2026-12-28): its moment on the
/// post is a couple at the post's base; free to turn, there is none.
#[test]
fn a_clamp_held_in_one_direction_gives_the_base_its_moment() {
    let (lib, w) = (library(), weather());
    let mut line = with_a_jumper_through_a_post(false);
    let of = |l: &Line| {
        let mut case = LoadCase::from_weather("wind");
        case.mirror = false;
        structure_loads(l, &lib, &w, &[case], &default_budget())
            .unwrap()
            .remove(0)
    };
    assert_eq!(at_top(&of(&line), "A4").couple, [0.0; 3]);
    let post = line.structures[1].strings.last_mut().unwrap();
    (post.exit_direction_deg, post.exit_angle_deg) = (Some(0.0), Some(25.0));
    line.validate().unwrap();
    let j = ohl_line::jumper::solve_jumpers(&line, &lib, &w[0], &[]).remove(0);
    let m = j.unwrap().supports[0].strings[0].on_post_moment;
    assert!(size3(m) > 0.5, "{m:?}");
    let r = of(&line);
    // T2 looks east: right is south, ahead east.
    let l = at_top(&r, "A4");
    for (a, b) in l.couple.iter().zip([-m[1], m[0], m[2]]) {
        assert!((a - b).abs() < 1e-6, "{l:?} {m:?}");
    }
    assert!(!r.notes.iter().any(|n| n.contains("free to turn")));
}
