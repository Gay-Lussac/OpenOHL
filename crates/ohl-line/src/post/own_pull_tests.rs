// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A jumper from a section's clamp to a clamp that cannot give way: its own
//! pull on both. The line is INVENTED.

use super::*;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap()
}

fn still() -> WeatherCase {
    WeatherCase::still("still", ohl_core::units::Temperature::from_celsius(10.0))
}

/// A section ending on T2 at the top of post P2 (set 2), a jumper of `length` m
/// from there to the top of post P3 (set 3), 4 m away, where none ends.
fn line(length: f64) -> Line {
    let json = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "own pull", "crs": "local",
          "structures": [
            {{"id": "T1", "position": [-300, 0, 0], "orientation_deg": -90,
              "wires": [{{"label": "W1", "position": [-300, 0, 30], "set": 1}}]}},
            {{"id": "T2", "position": [0, 0, 0], "orientation_deg": -90,
              "points": [{{"label": "A2", "position": [-2, 0, 28.5]}},
                         {{"label": "A3", "position": [2, 0, 28.5]}}],
              "strings": [
                {{"label": "P2", "top": "A2", "wire": "W2", "length": 1.5, "weight": 300,
                  "wind_area": 0.2, "stiffness": 5e7, "post": true, "angle_deg": 180}},
                {{"label": "P3", "top": "A3", "wire": "W3", "length": 1.5, "weight": 300,
                  "wind_area": 0.2, "stiffness": 5e7, "post": true, "angle_deg": 180}}],
              "wires": [{{"label": "W2", "position": [-2, 0, 30], "set": 2}},
                        {{"label": "W3", "position": [2, 0, 30], "set": 3}}]}}],
          "sections": [{{"id": "A", "cable": "acsr-drake-26-7", "bundle": 1,
            "points": [{{"structure": "T1", "set": 1}}, {{"structure": "T2", "set": 2}}],
            "stringing": {{"kind": "tension", "horizontal_tension": 20000.0,
                           "temperature": 10.0}}}}],
          "jumpers": [{{"id": "J", "cable": "acsr-drake-26-7", "length": {length},
            "temperature": 10.0,
            "from": {{"structure": "T2", "set": 2}},
            "to": {{"structure": "T2", "set": 3}}}}]}}"#
    );
    let line = Line::from_json(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    line.validate().unwrap_or_else(|e| panic!("{e}: {json}"));
    line
}

fn solved(line: &Line) -> Vec<SectionShape> {
    let shapes = crate::solve::solve_line(line, &library(), &still());
    shapes.into_iter().map(Result::unwrap).collect()
}

fn tops(line: &Line, shapes: &[SectionShape]) -> [Point; 2] {
    let of = post_loads(line, &library(), &still(), shapes);
    assert!(of.iter().all(|p| p.missing.is_empty()));
    ["P2", "P3"].map(|l| of.iter().find(|p| p.label == l).unwrap().top_force)
}

/// Taut (3.99 m over 4 m: T = EA (c − L)/L by hand), nearly taut and slack: what
/// the jumper puts on the two posts is its weight and nothing across or along,
/// with either option; the section's own pull stays.
#[test]
fn both_posts_have_the_jumpers_own_pull() {
    let library = library();
    let cable = library.get("acsr-drake-26-7").unwrap();
    for length in [3.99, 4.01, 6.0] {
        let line = line(length);
        let mut bare = line.clone();
        bare.jumpers.clear();
        let [a, b] = tops(&line, &solved(&line));
        let [alone, none] = tops(&bare, &solved(&bare));
        assert_eq!(none, [0.0; 3]);
        let on: Point = std::array::from_fn(|c| a[c] - alone[c]);
        if length < 4.0 {
            let t = cable.axial_stiffness().si() * (4.0 - length) / length;
            assert!((on[0] / t - 1.0).abs() < 0.01, "{on:?} {t}");
        }
        assert!((on[0] + b[0]).abs() < 0.5, "{length}: {on:?} {b:?}");
        assert!((on[1] + b[1]).abs() < 0.5, "{length}: {on:?} {b:?}");
        let weight = cable.weight().si() * length;
        assert!(
            (on[2] + b[2] + weight).abs() < 0.5,
            "{length}: {on:?} {b:?}"
        );
        let mut own = line.clone();
        own.solver.jumper_loads = crate::JumperLoads::Pull;
        let own = tops(&own, &solved(&own));
        for (x, y) in [a, b].iter().zip(&own) {
            assert!(norm(sub(*x, *y)) < 1.0 + 1e-3 * norm(*x), "{x:?} {y:?}");
        }
    }
}

/// The structure moved 5 cm (calculation levels 3 and 4): the post keeps the
/// section's force (before 2026-12-29 it was lost from 1 mm on), and the jumper
/// is not stretched by the way to the other post, which moves too.
#[test]
fn a_post_moved_with_its_structure_keeps_its_loads() {
    for length in [4.01, 6.0] {
        let line = line(length);
        let drawn = solved(&line);
        let mut moved = drawn.clone();
        for c in 0..3 {
            let by = [-0.05, 0.02, 0.0][c];
            moved[0].clamps[1][c] += by;
            moved[0].attachment_loads[1][0].at[c] += by;
        }
        let back = as_drawn(&line, &moved);
        assert!(norm(sub(back[0].clamps[1], drawn[0].clamps[1])) < 1e-9);
        assert!(matches!(
            as_drawn(&line, &drawn),
            std::borrow::Cow::Borrowed(_)
        ));
        for (a, b) in tops(&line, &moved).iter().zip(&tops(&line, &drawn)) {
            assert!(norm(sub(*a, *b)) < 0.5, "{a:?} {b:?}");
        }
    }
}

/// Two jumpers between the same clamps weigh twice what one does, on the post where
/// no section ends too (before 2026-12-29 each took the estimate of both there: the
/// post had four halves in the place of two).
#[test]
fn two_jumpers_on_a_post_weigh_twice_one() {
    let one = line(6.0);
    let mut two = one.clone();
    let mut second = two.jumpers[0].clone();
    second.id = "J2".into();
    two.jumpers.push(second);
    two.validate().unwrap();
    let [_, of_one] = tops(&one, &solved(&one));
    let [_, of_two] = tops(&two, &solved(&two));
    let half = library().get("acsr-drake-26-7").unwrap().weight().si() * 3.0;
    assert!((of_one[2] + half).abs() < 1.0, "{of_one:?} {half}");
    for c in 0..3 {
        assert!(
            (of_two[c] - 2.0 * of_one[c]).abs() < 0.5,
            "{of_two:?} {of_one:?}"
        );
    }
}
