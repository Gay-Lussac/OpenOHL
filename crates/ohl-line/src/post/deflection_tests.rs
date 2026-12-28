// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Posts whose top gives way, against balances worked out here on their own.
//! Every value is invented.

use ohl_core::units::{Stress, Temperature};
use ohl_structures::insulators::PostDeflection;
use ohl_weather::{WeatherCase, WindSide};

use super::*;
use crate::jumper::{JumperShape, solve_jumpers};
use crate::post::{PostLoad, post_loads};
use crate::solve::{SectionShape, solve_line};
use crate::{InsulatorString, JumperClamp, LineError};

type V3 = Vector3<f64>;

/// The textbook cable: EA 30 MN, 1.6 kg/m at 20 °C, 20·10⁻⁶ per °C, without
/// stress-strain curves.
fn library() -> ohl_cables::Library {
    let mut l = ohl_cables::Library::default();
    l.add_toml(
        std::path::Path::new("tb"),
        "format = \"ohl-wire\"\nversion = 1\n\n[[cable]]\nid = \"tb\"\nname = \"Textbook cable\"\n\
         kind = \"aaac\"\nsource = \"Invented textbook data\"\ndiameter = \"28 mm\"\n\
         mass_per_length = \"1.6 kg/m\"\nrated_tensile_strength = \"120 kN\"\n\
         outer = { area = \"400 mm²\", modulus = \"75 GPa\", thermal_expansion = 20e-6 }\n",
    )
    .unwrap();
    l
}

const EA: f64 = 30e6;
const W: f64 = 1.6 * ohl_core::units::STANDARD_GRAVITY;

fn given(by: f64, under: f64) -> Option<PostDeflection> {
    Some(PostDeflection { by, under })
}

/// The unstressed lengths of level spans of `spans` m at 15 kN and 20 °C.
fn lengths(spans: [f64; 2]) -> [f64; 2] {
    spans.map(|s| bisect(0.9 * s, 1.2 * s, |l| reach(15_000.0, l, W) - s))
}

/// Two spans going east, 300 m and 100 m, clipped in with [`lengths`]; at T2
/// the wire at (300, 0, 20) on a post 2 m long, its base at `base` from its
/// top. T3 stands `aside` to the north.
fn on_a_post(base: Point, aside: f64) -> Line {
    let at = [0, 1, 2].map(|k| [300.0, 0.0, 20.0][k] + base[k]);
    let mut line = Line::from_json(&format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "post", "crs": "local",
 "structures": [
  {{"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
   "wires": [{{"label": "W1", "position": [0, 0, 20], "set": 1}}]}},
  {{"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
   "points": [{{"label": "A1", "position": {at:?}}}],
   "strings": [{{"label": "P1", "top": "A1", "wire": "W1", "weight": 450.0, "wind_area": 0.3,
                 "post": true, "stiffness": 1e9}}],
   "wires": [{{"label": "W1", "position": [300, 0, 20], "set": 1}}]}},
  {{"id": "T3", "position": [400, {aside}, 0], "orientation_deg": -90,
   "wires": [{{"label": "W1", "position": [400, {aside}, 20], "set": 1}}]}}
 ],
 "sections": [{{"id": "S", "cable": "tb", "bundle": 1,
   "points": [{{"structure": "T1", "set": 1}}, {{"structure": "T2", "set": 1}},
              {{"structure": "T3", "set": 1}}],
   "stringing": {{"kind": "unstressed_lengths", "lengths": {:?}, "temperature": 20.0}}}}]
}}"#,
        lengths([300.0, f64::hypot(100.0, aside)])
    ))
    .unwrap();
    line.structures[1].take_string_geometry();
    line.validate().unwrap();
    line
}

const UPRIGHT: Point = [0.0, 0.0, -2.0];

fn with(mut line: Line, deflection: Option<PostDeflection>) -> Line {
    line.structures[1].strings[0].deflection = deflection;
    line.validate().unwrap();
    line
}

fn cold() -> WeatherCase {
    WeatherCase::still("cold", Temperature::from_celsius(-20.0))
}

fn wind() -> WeatherCase {
    WeatherCase {
        wind_pressure: Stress::from_pascals(500.0),
        wind_from: WindSide::Left,
        ..cold()
    }
}

fn solved(line: &Line, case: &WeatherCase) -> SectionShape {
    solve_line(line, &library(), case).remove(0).unwrap()
}

/// The x in [`a`, `b`] where `f`, growing with x, is 0.
fn bisect(mut a: f64, mut b: f64, f: impl Fn(f64) -> f64) -> f64 {
    assert!(f(a) < 0.0 && f(b) > 0.0, "{} {}", f(a), f(b));
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if f(m) > 0.0 { b = m } else { a = m }
    }
    0.5 * (a + b)
}

/// The span an elastic catenary of unstressed length `l0` reaches between
/// level ends at horizontal tension `h`, `w` per unstressed metre:
/// \\( S = H l_0 / EA + (2H/w) \operatorname{asinh}(w l_0 / 2H) \\).
fn reach(h: f64, l0: f64, w: f64) -> f64 {
    h * l0 / EA + 2.0 * h / w * (w * l0 / (2.0 * h)).asinh()
}

/// Strung at 20 °C the two spans pull alike and the post stands straight; at
/// −20 °C the short one pulls harder. The top moves to where the spring holds
/// the difference, k x = H₂(100 − x) − H₁(300 + x), each H from the catenary
/// equation by bisection.
#[test]
fn the_top_moves_to_where_its_spring_balances_the_two_spans() {
    let k = 40_000.0;
    let l0 = lengths([300.0, 100.0]);
    let thermal = (20e-6 * -40.0_f64).exp();
    let h = |span: f64, l0: f64| bisect(100.0, 1e6, |h| reach(h, l0 * thermal, W / thermal) - span);
    let x = bisect(-1.0, 1.0, |x| {
        k * x - (h(100.0 - x, l0[1]) - h(300.0 + x, l0[0]))
    });
    assert!(x > 0.02, "{x}");
    let line = with(on_a_post(UPRIGHT, 0.0), given(0.05, 2000.0));
    let shape = solved(&line, &cold());
    let moved = shape.clamps[1][0] - 300.0;
    assert!((moved - x).abs() < 1e-5, "{moved} {x}");
    let on = &shape.attachment_loads[1];
    assert_eq!((on.len(), on[0].label.as_str()), (1, "A1"));
    assert!((on[0].force[0] - k * x).abs() < 0.5, "{on:?}");
    // In the state it was strung in, it stands as drawn.
    let strung = WeatherCase::still("strung", Temperature::from_celsius(20.0));
    let shape = solved(&line, &strung);
    assert!((shape.clamps[1][0] - 300.0).abs() < 1e-6);
    assert!((shape.spans[0].horizontal_tension - 15_000.0).abs() < 0.01);
}

/// Posts standing up, level across and along the line, hanging and aslant, the
/// line turning by 17° there, in still air and in wind: the top is where its
/// spring puts it under the load reported at its base; that load is given at
/// the top as drawn, with the moment of its way there; and with a very stiff
/// spring (1 µm under 1 kN) everything is the rigid post's: some newtons of
/// 10 kN, what a span of 100 m pulls less 10 µm closer.
#[test]
fn a_post_in_every_direction_gives_way_across_it() {
    let aslant = V3::new(1.0, -1.2, -0.9).normalize() * 2.0;
    for base in [
        UPRIGHT,
        [0.0, 2.0, 0.0],
        [-2.0, 0.0, 0.0],
        [0.0, 0.0, 2.0],
        aslant.into(),
    ] {
        for case in [cold(), wind()] {
            let bare = on_a_post(base, 30.0);
            let line = with(bare.clone(), given(0.1, 2000.0));
            let shape = solved(&line, &case);
            let s = &line.structures[1];
            let spring = of_post(&line, s, &s.strings[0]).unwrap().unwrap();
            let u = V3::from(shape.clamps[1]) - V3::from(s.wires[0].position);
            let on = &shape.attachment_loads[1];
            let expected = V3::from(spring.moved(on[0].force));
            // (The 10 km bars turn with the top by u / 10 km: so much of the
            // force along one goes to the others.)
            assert!(
                (u - expected).norm() < 1e-4 * u.norm(),
                "{base:?} {u} {expected}"
            );
            assert!(u.norm() > 0.01, "{base:?} {u}");
            assert_eq!(on[0].at, s.wires[0].position);
            let moment = u.cross(&V3::from(on[0].force));
            assert!((moment - V3::from(on[0].moment)).norm() < 1e-6);
            // Between the spans' pulls and the post nothing is lost.
            let pulls: V3 = V3::from(shape.pulls[1]);
            assert!((pulls - V3::from(on[0].force)).norm() < 0.05, "{pulls}");

            let hard = solved(&with(bare.clone(), given(1e-6, 1000.0)), &case);
            let rigid = solved(&bare, &case);
            let (a, b) = (&hard.attachment_loads[1][0], &rigid.attachment_loads[1][0]);
            assert_eq!((&a.label, a.at), (&b.label, b.at));
            assert!(
                (V3::from(a.force) - V3::from(b.force)).norm() < 10.0,
                "{base:?} {a:?} {b:?}"
            );
            for (a, b) in hard.spans.iter().zip(&rigid.spans) {
                assert!((a.max_tension - b.max_tension).abs() < 10.0);
                assert!((a.sag - b.sag).abs() < 1e-3);
            }
        }
    }
}

/// In the blocks the wire rolls over the post's sheave: the post still takes
/// what the sheave leaves it.
#[test]
fn a_post_gives_way_in_the_blocks_too() {
    let mut line = on_a_post(UPRIGHT, 30.0);
    line.sections[0].stringing = crate::Stringing::Tension {
        horizontal_tension: 15_000.0,
        temperature: 20.0,
        condition: Default::default(),
    };
    let line = with(line, given(0.05, 2000.0));
    for case in [cold(), wind()] {
        let shape = solved(&line, &case);
        let s = &line.structures[1];
        let spring = of_post(&line, s, &s.strings[0]).unwrap().unwrap();
        let u = V3::from(shape.clamps[1]) - V3::from(s.wires[0].position);
        let expected = V3::from(spring.moved(shape.attachment_loads[1][0].force));
        assert!((u - expected).norm() < 1e-5 && u.norm() > 0.005, "{u}");
    }
}

/// A structure with two fixed wire points (sets 1 and 2) 3.3 m apart, a post
/// P1 (450 N) standing level 1.5 m out to `W1`, and a jumper of `length` at
/// 10 °C from the post's top (`through`: from a third wire point, through the
/// post's clamp at its middle).
fn jumper_line(length: f64, through: bool) -> Line {
    let (set, more) = if through {
        (
            "",
            r#", {"label": "W3", "position": [-3, -2.0, 10], "set": 1}"#,
        )
    } else {
        (r#", "set": 1"#, "")
    };
    let mut line = Line::from_json(&format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "jumper", "crs": "local",
 "structures": [
  {{"id": "T", "position": [0, 0, 0], "orientation_deg": -90,
   "points": [{{"label": "A1", "position": [0, 0, 10]}}],
   "strings": [{{"label": "P1", "top": "A1", "wire": "W1", "weight": 450.0, "post": true}}],
   "wires": [{{"label": "W1", "position": [0, -1.5, 10]{set}}},
             {{"label": "W2", "position": [3, -2.5, 9], "set": 2}}{more}]}}
 ],
 "jumpers": [{{"id": "J", "cable": "tb", "from": {{"structure": "T", "set": 1}},
               "to": {{"structure": "T", "set": 2}}, "length": {length}, "temperature": 10.0,
               "bending_stiffness": 0.0}}],
 "sections": []
}}"#
    ))
    .unwrap();
    if through {
        line.jumpers[0].edit_supports(|c| c.push(JumperClamp::new("W1", 0.5)));
    }
    line.structures[0].take_string_geometry();
    line.validate().unwrap();
    line
}

fn jumper(line: &Line, case: &WeatherCase) -> Result<JumperShape, LineError> {
    solve_jumpers(line, &library(), case, &[]).remove(0)
}

fn at(celsius: f64, pressure: f64) -> WeatherCase {
    WeatherCase {
        wind_pressure: Stress::from_pascals(pressure),
        ..WeatherCase::still("case", Temperature::from_celsius(celsius))
    }
}

/// The top and the jumper's force on it, of a jumper ending there or passing
/// through.
fn on_top(shape: &JumperShape) -> (Point, Point) {
    match shape.supports.first() {
        Some(s) => (s.clamp, s.strings[0].on_post.unwrap()),
        None => (shape.points[0], shape.end_forces[0]),
    }
}

/// A jumper ending at a post's top or passing through its clamp, slack and
/// taut, in still air and in wind: the top is where its spring puts it under
/// the jumper's force, and a rigid post drawn with its top there carries the
/// same jumper with the same force (what the rigid post is checked against by
/// statics, `post_clamp_tests`).
#[test]
fn a_jumper_and_the_top_it_pulls_on_are_in_balance() {
    // (3.3 m of wire between ends 3.317 m apart: taut; rigid it pulls 150 kN.)
    for (length, through, k, least) in [
        (4.0, false, 1.0e3, 0.01),
        (3.3, false, 1.0e5, 0.01),
        (7.2, true, 1.0e3, 0.02),
    ] {
        for case in [at(10.0, 0.0), at(10.0, 600.0)] {
            let mut line = jumper_line(length, through);
            let bare = jumper(&line, &case).unwrap();
            line.structures[0].strings[0].deflection = given(0.1, 0.1 * k);
            let shape = jumper(&line, &case).unwrap();
            assert_eq!(shape.taut, length < 3.31, "{length}");
            let s = &line.structures[0];
            let spring = of_post(&line, s, &s.strings[0]).unwrap().unwrap();
            let (top, force) = on_top(&shape);
            let u = V3::from(top) - V3::from(s.wires[0].position);
            let expected = V3::from(spring.moved(force));
            assert!((u - expected).norm() < 2e-6, "{length} {u} {expected}");
            assert!(u.norm() > least, "{length} {u}");
            let (was, _) = on_top(&bare);
            assert!((V3::from(was) - V3::from(s.wires[0].position)).norm() < 1e-9);
            // Drawn there, rigid.
            let mut drawn = line.clone();
            drawn.structures[0].strings[0].deflection = None;
            drawn.structures[0].wires[0].position = top;
            drawn.structures[0].take_string_geometry();
            let (_, same) = on_top(&jumper(&drawn, &case).unwrap());
            let off = (V3::from(same) - V3::from(force)).norm();
            assert!(off < 1e-6 * V3::from(force).norm().max(1000.0), "{off}");
            // Its loads on the base: with the way of the top.
            let post = &post_loads(&line, &library(), &case, &[])[0];
            let twist = post.clamp_moment;
            let own = V3::from(post.top_force);
            let off = V3::from(twist) - u.cross(&own);
            assert!(
                off.norm() < 1e-5 * own.norm(),
                "{length} {off} {own} {post:?}"
            );
        }
    }
}

/// The ratings take the larger of the post giving way and of it rigid.
#[test]
fn the_ratings_take_the_larger_of_giving_way_and_rigid() {
    let line = with(on_a_post(UPRIGHT, 30.0), given(0.05, 2000.0));
    let bare = with(line.clone(), None);
    for case in [cold(), wind()] {
        let shapes = [solved(&line, &case)];
        let post = post_loads(&line, &library(), &case, &shapes).remove(0);
        let alone = post_loads(&bare, &library(), &case, &[solved(&bare, &case)]).remove(0);
        assert!(alone.rigid.is_none());
        assert_eq!(post.rigid.as_deref(), Some(&alone));
        let way = PostLoad {
            rigid: None,
            ..post.clone()
        };
        for f in [
            PostLoad::cantilever,
            PostLoad::tension,
            PostLoad::compression,
            PostLoad::bending,
        ] {
            assert_eq!(f(&post), f(&way).max(f(&alone)));
        }
        assert!((way.cantilever() - alone.cantilever()).abs() > 1.0);
        assert!(way.clamp_moment != [0.0; 3]);
    }
}

/// Without a value nothing gives way: no second solve, no note. Where a value
/// cannot be taken the post is rigid to the bit, and it is said.
#[test]
fn without_a_value_or_held_rigid_to_the_bit() {
    let bare = on_a_post(UPRIGHT, 30.0);
    assert!(!any(&bare) && rigid(&bare).is_none());
    assert!(notes(&bare, true).is_empty());
    // By the ruling span.
    let mut a = bare.clone();
    a.sections[0].calculation = crate::condition::Calculation::ALL
        .into_iter()
        .find(|c| c.method() == crate::condition::Method::Rs)
        .unwrap();
    // Two sections dead-ending there.
    let mut b = bare.clone();
    let mut second = b.sections[0].clone();
    second.id = "S2".into();
    second.points.remove(0);
    b.sections[0].points.pop();
    let one = |k: usize| crate::Stringing::UnstressedLengths {
        lengths: vec![lengths([300.0, f64::hypot(100.0, 30.0)])[k]],
        temperature: 20.0,
        sagged: None,
    };
    b.sections[0].stringing = one(0);
    second.stringing = one(1);
    b.sections.push(second);
    for (line, words) in [(a, "ruling span"), (b, "S and S2 both end there")] {
        let given = with(line.clone(), given(0.05, 2000.0));
        assert!(!any(&given) && rigid(&given).is_none());
        for case in [cold(), wind()] {
            let of = |l: &Line| -> Vec<SectionShape> {
                let all = solve_line(l, &library(), &case);
                all.into_iter().map(Result::unwrap).collect()
            };
            assert_eq!(of(&given), of(&line));
        }
        let said = notes(&given, true);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("NOT ON THE SAFE SIDE for distances"));
        assert!(said[0].contains(words), "{said:?}");
    }
    // A jumper given by its tension.
    let mut line = jumper_line(3.3, false);
    line.jumpers[0].length = None;
    line.jumpers[0].bending_stiffness = None;
    line.jumpers[0].tension = Some(2000.0);
    line.structures[0].strings[0].deflection = given(0.05, 2000.0);
    line.validate().unwrap();
    assert!(notes(&line, false)[0].contains("given by its tension"));
}

/// Two posts sharing a jumper, and one hanging on its point: one balance; a
/// jumper there that cannot be solved takes the others with it, by name.
#[test]
fn posts_sharing_jumpers_settle_together() {
    let mut line = jumper_line(4.0, false);
    let s = &mut line.structures[0];
    s.points.push(crate::StructurePoint {
        label: "A2".into(),
        position: [3.0, -2.5, 7.5],
        ..Default::default()
    });
    s.strings.push(InsulatorString {
        label: "P2".into(),
        top: "A2".into(),
        wire: "W2".into(),
        weight: 300.0,
        post: true,
        ..Default::default()
    });
    for x in &mut s.strings {
        x.deflection = given(0.1, 100.0);
    }
    s.take_string_geometry();
    line.validate().unwrap();
    let case = at(10.0, 600.0);
    let shape = jumper(&line, &case).unwrap();
    let s = &line.structures[0];
    for (k, (at, f)) in [
        (shape.points[0], shape.end_forces[0]),
        (*shape.points.last().unwrap(), shape.end_forces[1]),
    ]
    .into_iter()
    .enumerate()
    {
        let spring = of_post(&line, s, &s.strings[k]).unwrap().unwrap();
        let u = V3::from(at) - V3::from(s.wires[k].position);
        assert!((u - V3::from(spring.moved(f))).norm() < 2e-6, "{k} {u}");
        assert!(u.norm() > 0.01, "{k} {u}");
    }
    // A second jumper at P1 without a wire type in the library.
    let mut other = line.jumpers[0].clone();
    other.id = "K".into();
    other.cable = "none".into();
    line.jumpers.push(other);
    let all = solve_jumpers(&line, &library(), &case, &[]);
    let why = all[0].as_ref().unwrap_err().to_string();
    assert!(
        why.contains("jumper J: post P1 at T, post P2 at T"),
        "{why}"
    );
    assert!(why.contains("jumper K is not solved"), "{why}");
}

/// One jumper asked for alone comes with the others that move its post: the
/// same shape as in the whole line's solve; from its own shape at the tops
/// where they were, it stays.
#[test]
fn a_jumper_asked_for_alone_is_the_one_of_the_line() {
    use crate::jumper::{solve_jumper_from, solve_one_jumper};
    let mut line = jumper_line(4.0, false);
    let mut other = line.jumpers[0].clone();
    other.id = "K".into();
    other.length = Some(4.6);
    other.bending_stiffness = Some(3.0);
    line.jumpers.push(other);
    line.structures[0].strings[0].deflection = given(0.1, 100.0);
    line.validate().unwrap();
    assert_eq!(sharing(&line), vec![[0, 1].into()]);
    let case = at(10.0, 600.0);
    let all = solve_jumpers(&line, &library(), &case, &[]);
    for (j, whole) in line.jumpers.iter().zip(&all) {
        let whole = whole.as_ref().unwrap();
        let one = solve_one_jumper(&line, &library(), &case, &[], j).unwrap();
        let from = whole.points.clone();
        let kept = solve_jumper_from(&line, &library(), &case, &[], j, from, Some(whole)).unwrap();
        for (a, b) in one.points.iter().zip(&whole.points) {
            assert!((V3::from(*a) - V3::from(*b)).norm() < 1e-5, "{}", j.id);
        }
        for (a, b) in kept.points.iter().zip(&whole.points) {
            assert!((V3::from(*a) - V3::from(*b)).norm() < 1e-4, "{}", j.id);
        }
    }
}
