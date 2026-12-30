// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Several jumpers ending at one point no section ends at: each one's load
//! there once, and that of the string they hang on once. By hand: an end
//! carries half of its jumper's weight and wind; on a post the wires' bending in
//! the clamp counts too. The line is INVENTED.

use super::*;

/// The wind across the line, Pa.
const WIND: f64 = 500.0;
/// The weight, N, and the wind area, m², of the string or the post they are on.
const OWN: (f64, f64) = (500.0, 0.2);

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap()
}

/// What holds the point W5 the jumpers end at.
#[derive(Debug, Clone, Copy, PartialEq)]
enum On {
    /// The structure itself.
    Fixed,
    /// A standing post.
    Post,
    /// A string of the jumpers alone.
    String,
}

/// A jumper from W5 to a point at the same height: 3 m back (`back`), else 4 m
/// ahead; `how` it is given.
fn jumper(id: &str, back: bool, how: &str) -> String {
    let set = if back { 4 } else { 6 };
    format!(
        r#"{{"id": "{id}", "cable": "acsr-drake-26-7", {how}, "temperature": 10.0,
            "from": {{"structure": "T2", "set": 5}}, "to": {{"structure": "T2", "set": {set}}}}}"#
    )
}

/// One of `length` m.
fn slack(id: &str, back: bool, length: f64) -> String {
    jumper(id, back, &format!(r#""length": {length:?}"#))
}

/// Two spans past T2 on an alignment, and T2's own points of the jumpers.
fn line(on: On, jumpers: &[String]) -> Line {
    let (weight, area) = OWN;
    let held = match on {
        On::Fixed => String::new(),
        On::Post => format!(
            r#""points": [{{"label": "A5", "position": [300, 2, 28.5]}}],
               "strings": [{{"label": "P5", "top": "A5", "wire": "W5", "length": 1.5,
                 "angle_deg": 180, "weight": {weight}, "wind_area": {area}, "stiffness": 5e7,
                 "post": true}}],"#
        ),
        On::String => format!(
            r#""points": [{{"label": "A5", "position": [300, 2, 31]}}],
               "strings": [{{"label": "S5", "top": "A5", "wire": "W5", "length": 1.0,
                 "weight": {weight}, "wind_area": {area}, "stiffness": 5e7}}],"#
        ),
    };
    let json = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "two at one point", "crs": "local",
          "routes": [{{"id": "R1", "name": "R1"}}, {{"id": "R2", "name": "R2"}}],
          "alignments": [{{"id": "R1", "route": "R1", "points": ["A", "B"]}}],
          "alignment_points": [{{"id": "A", "position": [0, 0, 0]}},
                               {{"id": "B", "position": [600, 0, 0]}}],
          "structures": [
            {{"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
              "wires": [{{"label": "W1", "position": [0, 0, 30], "set": 1}}]}},
            {{"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
              "routes": ["R1", "R2"], {held}
              "wires": [{{"label": "W1", "position": [300, 0, 30], "set": 1}},
                        {{"label": "W4", "position": [297, 2, 30], "set": 4}},
                        {{"label": "W5", "position": [300, 2, 30], "set": 5}},
                        {{"label": "W6", "position": [304, 2, 30], "set": 6}}]}},
            {{"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
              "wires": [{{"label": "W1", "position": [600, 0, 30], "set": 1}}]}}],
          "sections": [{{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
            "points": [{{"structure": "T1", "set": 1}}, {{"structure": "T2", "set": 1}},
                       {{"structure": "T3", "set": 1}}],
            "stringing": {{"kind": "tension", "horizontal_tension": 20000.0,
                           "temperature": 15.0}}}}],
          "jumpers": [{}]}}"#,
        jumpers.join(",")
    );
    let line = Line::from_json(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    line.validate().unwrap_or_else(|e| panic!("{e}: {json}"));
    line
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(&format!(
        "[[case]]\nname = \"wind\"\ntemperature = \"10 °C\"\nwind_pressure = \"{WIND} Pa\"\n"
    ))
    .unwrap()
    .cases
}

/// The force of the wind case at T2 where W5 is held.
fn force(line: &Line, on: On) -> [f64; 3] {
    let cases = [LoadCase::from_weather("wind")];
    let r = structure_loads(line, &library(), &weather(), &cases, &default_budget()).unwrap();
    assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
    let point = if on == On::Fixed { "W5" } else { "A5" };
    let there = (r[0].loads.iter()).filter(|l| l.structure == "T2" && l.point == point);
    there.fold([0.0; 3], |f, l| [0, 1, 2].map(|k| f[k] + l.force[k]))
}

/// What `metres` of jumper weigh and what the wind on them is, N.
fn of_wire(metres: f64) -> (f64, f64) {
    let library = library();
    let c = library.get("acsr-drake-26-7").unwrap();
    (c.weight().si() * metres, WIND * c.diameter.si() * metres)
}

/// `force` carries `metres` of jumper and, held by something, that once.
#[track_caller]
fn carries(force: [f64; 3], metres: f64, held: bool) {
    let (weight, area) = if held { OWN } else { (0.0, 0.0) };
    let (down, across) = of_wire(metres);
    let near = |got: f64, by_hand: f64| (got - by_hand).abs() < 0.005 * by_hand;
    assert!(
        near(-force[2], down + weight),
        "{force:?}: {down} + {weight} N down"
    );
    let wind = area * WIND;
    assert!(
        near(force[1], across + wind),
        "{force:?}: {across} + {wind} N across"
    );
}

/// `a` is the sum of `of`, to 0.1 N.
#[track_caller]
fn is_the_sum(a: [f64; 3], of: &[[f64; 3]]) {
    let sum = of
        .iter()
        .fold([0.0; 3], |s, f| [0, 1, 2].map(|k| s[k] + f[k]));
    assert!(
        (0..3).all(|k| (a[k] - sum[k]).abs() < 0.1),
        "{a:?}: {sum:?}"
    );
}

/// Two jumpers of 4 m and 6 m, and a third of 5 m, between points of one height:
/// half of each, 5 m and 7.5 m of wire (before, twice and three times that), at
/// a point fixed to the structure and on a string of their own. Of the two of
/// 4 m and 6 m 79.8 N down and 70.4 N across (before, 159.7 N and 140.7 N).
#[test]
fn several_jumpers_at_one_point_load_it_once_each() {
    let (down, across) = of_wire(5.0);
    assert!((down - 79.8).abs() < 0.05 && (across - 70.4).abs() < 0.05);
    let two = [slack("J1", true, 4.0), slack("J2", false, 6.0)];
    let three = [&two[..], &[slack("J3", false, 5.0)]].concat();
    for on in [On::Fixed, On::String] {
        carries(force(&line(on, &two[..1]), on), 2.0, on != On::Fixed);
        carries(force(&line(on, &two), on), 5.0, on != On::Fixed);
        carries(force(&line(on, &three), on), 7.5, on != On::Fixed);
    }
}

/// On a post, whose clamp holds the wires in their direction (their bending puts
/// more on one end and less on the other): together what each puts there alone,
/// the post's own load once.
#[test]
fn several_jumpers_on_a_post_add_up() {
    let three = [
        slack("J1", true, 4.0),
        slack("J2", false, 6.0),
        slack("J3", false, 5.0),
    ];
    let on = |j: &[String]| force(&line(On::Post, j), On::Post);
    let own = [0.0, OWN.1 * WIND, -OWN.0];
    let less = own.map(|f| -f);
    let alone: Vec<[f64; 3]> = three.iter().map(|j| on(std::slice::from_ref(j))).collect();
    is_the_sum(on(&three[..2]), &[alone[0], alone[1], less]);
    is_the_sum(on(&three), &[alone[0], alone[1], alone[2], less, less]);
}

/// Beside a riser the other jumper's own load alone (before, the riser's half
/// too): half of it at a point fixed to the structure.
#[test]
fn a_jumper_beside_a_riser_loads_the_point_by_itself() {
    let riser = jumper("R", true, r#""tension": 500.0"#);
    let other = slack("J2", false, 6.0);
    for on in [On::Fixed, On::Post] {
        let at = |j: &[String]| force(&line(on, j), on);
        let alone = at(std::slice::from_ref(&riser));
        let both = at(&[riser.clone(), other.clone()]);
        let more = [0, 1, 2].map(|k| both[k] - alone[k]);
        if on == On::Fixed {
            carries(more, 3.0, false);
        } else {
            let own = [0.0, OWN.1 * WIND, -OWN.0];
            let by_itself = at(std::slice::from_ref(&other));
            is_the_sum(by_itself, &[more, own]);
        }
    }
}

/// With the option of the jumpers' own pull the string they hang on is there once too
/// (before, once for each).
#[test]
fn the_string_of_several_jumpers_loads_its_point_once() {
    let two = [slack("J1", true, 4.0), slack("J2", false, 6.0)];
    let mut line = line(On::String, &two);
    line.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    carries(force(&line, On::String), 5.0, true);
}

/// The post's own check ([`post_sets::post_loads`]): on its top what each puts
/// there alone, on a line of one parameter set and where the routes there have
/// two (a jumper there is a little stiffer: 1.1 times).
#[test]
fn a_post_is_checked_with_each_jumper_once() {
    let two = [slack("J1", true, 4.0), slack("J2", false, 6.0)];
    let w = &weather()[0];
    for sets in [1, 2] {
        let tops = |jumpers: &[String]| -> Vec<[f64; 3]> {
            let mut line = line(On::Post, jumpers);
            if sets == 2 {
                let mut own = line.parameters();
                own.defaults.jumper_stiffness_factor *= 1.1;
                line.routes[1].parameters = Some(own);
            }
            let shapes: Vec<_> = (ohl_line::solve::solve_line(&line, &library(), w).into_iter())
                .map(Result::unwrap)
                .collect();
            let loads = post_sets::post_loads(&line, &library(), w, &shapes);
            assert!(loads.iter().all(|l| l.missing.is_empty()));
            loads.iter().map(|l| l.top_force).collect()
        };
        let (first, second) = (tops(&two[..1]), tops(&two[1..]));
        assert_eq!((first.len(), second.len()), (sets, sets));
        // (Every set of the one with every set of the other.)
        let both = tops(&two);
        assert_eq!(both.len(), sets * sets);
        for (n, top) in both.into_iter().enumerate() {
            is_the_sum(top, &[first[n % sets], second[n / sets]]);
        }
    }
}

/// Two jumpers on a post that gives way: one of them solved by itself is solved
/// with the other, on the top where both hold it; and where the routes there
/// have two parameter sets, the post's check under the line's own is that of a
/// line without the other set, given way and rigid.
#[test]
fn a_post_that_gives_way_is_checked_under_each_set() {
    let two = [slack("J1", true, 4.0), slack("J2", false, 6.0)];
    let mut line = line(On::Post, &two);
    let (by, under) = (0.05, 100.0);
    let post = &mut line.structures[1].strings[0];
    post.deflection = Some(ohl_structures::insulators::PostDeflection { by, under });
    let (w, library) = (&weather()[0], library());
    let shapes: Vec<_> = (ohl_line::solve::solve_line(&line, &library, w).into_iter())
        .map(Result::unwrap)
        .collect();
    let all = ohl_line::jumper::solve_jumpers(&line, &library, w, &shapes);
    let these = jumper_sets::solve_these(&line, &library, w, &shapes, &[1]);
    let first = |s: &ohl_line::jumper::JumperShape| s.points[0];
    let (all, own) = (
        all[1].as_ref().unwrap(),
        these[1].as_ref().unwrap().as_ref().unwrap(),
    );
    assert_eq!(first(all), first(own));
    assert!((first(all)[1] - 2.0).abs() > 0.02, "{:?}", first(all));

    let plain = post_sets::post_loads(&line, &library, w, &shapes);
    let mut own = line.parameters();
    own.defaults.jumper_stiffness_factor *= 1.1;
    line.routes[1].parameters = Some(own);
    let sets = post_sets::post_loads(&line, &library, w, &shapes);
    assert_eq!((plain.len(), sets.len()), (1, 4));
    let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    let (a, b) = (&plain[0], &sets[0]);
    let (stiff, rigid) = (a.rigid.as_ref().unwrap(), b.rigid.as_ref().unwrap());
    for (a, b) in [(a, b), (stiff, rigid)] {
        assert!(near(a.top_force, b.top_force), "{a:?} {b:?}");
        assert!(near(a.clamp_moment, b.clamp_moment), "{a:?} {b:?}");
    }
    // The force at the top where it is: a moment more than on the rigid post.
    assert!(!near(a.clamp_moment, stiff.clamp_moment), "{a:?}");
    assert!(sets.iter().all(|l| l.rigid.is_some()));
}
