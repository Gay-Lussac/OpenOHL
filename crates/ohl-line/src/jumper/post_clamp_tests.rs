// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A jumper passing through the clamp of a **fixed post insulator**
//! (decided 2026-12-26): held at the post's top in all three directions,
//! whatever way the force points. Checked against statics worked out here
//! on their own ([`statics`]: closed-form catenaries between the ends and
//! the clamps), and against a suspension string whose clamp settles at the
//! same place. (Before, a fixed post was solved as a string about its base:
//! an upright one went slack and the jumper hung past it, its force nought.)

use super::*;
use crate::solve::solve_line;
use crate::{InsulatorString, JumperClamp, Line, StructurePoint, WirePoint};
use ohl_core::units::{Stress, Temperature};
use std::path::Path;

type V3 = Vector3<f64>;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

/// Still air, and 500 Pa from either side, 15 °C (the jumper's own
/// temperature: its length as cut).
fn weather() -> [WeatherCase; 3] {
    let still = WeatherCase::still("still", Temperature::from_celsius(15.0));
    let wind = |from| WeatherCase {
        wind_pressure: Stress::from_pascals(500.0),
        wind_from: from,
        ..still.clone()
    };
    [
        still.clone(),
        wind(ohl_weather::WindSide::Right),
        wind(ohl_weather::WindSide::Left),
    ]
}

fn sections(line: &Line, case: &WeatherCase) -> Vec<SectionShape> {
    solve_line(line, &library(), case)
        .into_iter()
        .map(Result::unwrap)
        .collect()
}

fn try_jumper(line: &Line, case: &WeatherCase) -> Result<JumperShape, LineError> {
    solve_jumpers(line, &library(), case, &sections(line, case)).swap_remove(0)
}

fn jumper(line: &Line, case: &WeatherCase) -> JumperShape {
    try_jumper(line, case).unwrap()
}

/// Where a post stands from its top: under it, beside it (across the
/// jumper), above it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stands {
    Upright,
    Horizontal,
    Hanging,
}

/// The example line, its jumper 13.32 m long and without bending
/// stiffness (`ei`: with), passing through a clamp at each share of
/// `clamps`, on a post 1.5 m long (300 N, 0.2 m²) whose top is 1 m above
/// where the free jumper hangs.
fn on_posts(clamps: &[f64], stands: Stands, ei: Option<f64>) -> Line {
    let mut line = crate::tests::example();
    // Long enough for the wind, which swings its two ends' clamps apart.
    line.jumpers[0].sag = None;
    line.jumpers[0].length = Some(13.32);
    let free = jumper(&line, &weather()[0]);
    let (a, b) = (v(free.points[0]), v(*free.points.last().unwrap()));
    let across = V3::new(a.y - b.y, b.x - a.x, 0.0).normalize();
    let j = &mut line.jumpers[0];
    j.bending_stiffness = ei;
    let base = match stands {
        Stands::Upright => V3::new(0.0, 0.0, -1.5),
        Stands::Horizontal => across * 1.5,
        Stands::Hanging => V3::new(0.0, 0.0, 1.5),
    };
    for (k, &at) in clamps.iter().enumerate() {
        let label = format!("JP{k}");
        let i = ((free.points.len() - 1) as f64 * at).round() as usize;
        let top = v(free.points[i]) + V3::new(0.0, 0.0, 1.0);
        let st = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
        st.wires.push(WirePoint {
            label: label.clone(),
            position: p(top),
            ..Default::default()
        });
        st.points.push(StructurePoint {
            label: format!("{label}-base"),
            position: p(top + base),
            ..Default::default()
        });
        st.strings.push(InsulatorString {
            label: format!("{label}-post"),
            top: format!("{label}-base"),
            wire: label.clone(),
            weight: 300.0,
            wind_area: 0.2,
            post: true,
            ..Default::default()
        });
        line.jumpers[0].edit_supports(|c| c.push(JumperClamp::new(&*label, at)));
    }
    line.validate().unwrap();
    line
}

fn tops(line: &Line) -> Vec<V3> {
    let st = line.structure("T3").unwrap();
    line.jumpers[0]
        .supports()
        .iter()
        .map(|c| v(st.wire(&c.wire).unwrap().position))
        .collect()
}

/// The pulls of an inextensible wire of length `l` under `q` per metre on
/// its two supports, `d` from the first to the second: the catenary in the
/// plane of its chord and its load, \\( \sqrt{l^2 - r^2} = 2a \sinh(h/2a)
/// \\) (h, r: the second support's distance across the load and against
/// it), \\( H = qa \\), the parts along the load \\( \tfrac q2 (l \mp r
/// \coth(h/2a)) \\).
fn catenary(d: V3, l: f64, q: V3) -> [V3; 2] {
    let w = q.norm();
    let down = q / w;
    let r = -d.dot(&down);
    let flat = d + down * r;
    let h = flat.norm();
    let want = (l * l - r * r).sqrt();
    assert!(want > h, "slack");
    // sinh(x)/x = want / h, x = h / 2a: rising in x.
    let (mut lo, mut hi) = (1e-9, 50.0_f64);
    for _ in 0..200 {
        let x = 0.5 * (lo + hi);
        if x.sinh() / x < want / h {
            lo = x;
        } else {
            hi = x;
        }
    }
    let x = 0.5 * (lo + hi);
    let pull = flat / h * (w * h / (2.0 * x));
    let (first, second) = (0.5 * w * (l - r / x.tanh()), 0.5 * w * (l + r / x.tanh()));
    [pull + down * first, -pull + down * second]
}

/// The statics of a jumper without bending stiffness from `a` to `b`, `l`
/// long, `q` per metre, through clamps `c` long whose middles (at the
/// shares `at`) are fixed at `tops` and which turn freely about them: a
/// catenary in each stretch; each clamp turns until its two stretches' pulls
/// have no moment about its middle, so it points along their difference. The
/// force on each end and on each top (with the clamp's own metres).
fn statics(a: V3, b: V3, l: f64, q: V3, c: f64, at: &[f64], tops: &[V3]) -> ([V3; 2], Vec<V3>) {
    let n = at.len();
    let mut turned = vec![(b - a).normalize(); n];
    let mut out = ([V3::zeros(); 2], vec![V3::zeros(); n]);
    for _ in 0..400 {
        let pulls: Vec<[V3; 2]> = (0..=n)
            .map(|k| {
                let (from, s0) = if k == 0 {
                    (a, 0.0)
                } else {
                    (
                        tops[k - 1] + turned[k - 1] * (c / 2.0),
                        at[k - 1] * l + c / 2.0,
                    )
                };
                let (to, s1) = if k == n {
                    (b, l)
                } else {
                    (tops[k] - turned[k] * (c / 2.0), at[k] * l - c / 2.0)
                };
                catenary(to - from, s1 - s0, q)
            })
            .collect();
        out = (
            [pulls[0][0], pulls[n][1]],
            (0..n)
                .map(|k| pulls[k][1] + pulls[k + 1][0] + q * c)
                .collect(),
        );
        for k in 0..n {
            turned[k] = (turned[k] + (pulls[k + 1][0] - pulls[k][1]).normalize()).normalize();
        }
    }
    out
}

/// The load per metre on jumper `j` of the example (no local wind there).
fn load(line: &Line, case: &WeatherCase, a: V3, b: V3) -> V3 {
    let j = &line.jumpers[0];
    let lib = library();
    let cable = cut_cable(lib.get(&j.cable).unwrap(), j);
    let along = line.jumper_direction(j, [0.5 * (a.x + b.x), 0.5 * (a.y + b.y)]);
    wire_load_in_line_wind(case, &cable, b - a, along, &line.solver.wind)
}

/// Upright, horizontal and hanging posts, one in the middle, one off it,
/// two: in still air and in the wind from either side the clamp stays at the
/// post's top, and the jumper's force on every post and on both its ends is
/// that of the statics worked out on their own; together they are the
/// jumper's whole load.
#[test]
fn a_fixed_post_holds_the_jumper_as_the_statics_say() {
    for stands in [Stands::Upright, Stands::Horizontal, Stands::Hanging] {
        for clamps in [&[0.5][..], &[0.3], &[0.3, 0.7]] {
            let line = on_posts(clamps, stands, Some(0.0));
            let tops = tops(&line);
            for case in &weather() {
                let what = format!("{stands:?} {clamps:?} {} {:?}", case.name, case.wind_from);
                let j = jumper(&line, case);
                let (a, b) = (v(j.points[0]), v(*j.points.last().unwrap()));
                let (l, q) = (j.unstressed_length, load(&line, case, a, b));
                let c = crate::DEFAULT_CLAMP_LENGTH;
                let (ends, posts) = statics(a, b, l, q, c, clamps, &tops);
                let total = (q * l).norm();
                let near = |x: V3, y: V3, of: &str| {
                    assert!(
                        (x - y).norm() < 0.005 * total,
                        "{what}: {of} {x:?}, by statics {y:?}"
                    );
                };
                assert_eq!(j.supports.len(), clamps.len(), "{what}");
                let mut sum = v(j.end_forces[0]) + v(j.end_forces[1]);
                for (k, s) in j.supports.iter().enumerate() {
                    assert!(
                        (v(s.clamp) - tops[k]).norm() < 1e-6,
                        "{what}: {:?}",
                        s.clamp
                    );
                    let x = &s.strings[0];
                    assert_eq!(x.label, format!("JP{k}-post"));
                    let on = v(x.on_post.expect("a post"));
                    near(on, posts[k], "the post's load");
                    sum += on;
                    // Along it and across it.
                    let axis = (tops[k] - v(x.top)).normalize();
                    assert!((x.force - on.dot(&axis)).abs() < 1e-6, "{what}");
                    let across = (on - axis * on.dot(&axis)).norm();
                    assert!((x.across(s.clamp).unwrap() - across).abs() < 1e-6);
                    if stands == Stands::Upright && case.wind_pressure.si() == 0.0 {
                        assert!(x.force < -20.0, "{what}: pushed, {}", x.force);
                    }
                    assert_eq!(x.swing, crate::Swing::default(), "it does not swing");
                }
                near(v(j.end_forces[0]), ends[0], "the first end's");
                near(v(j.end_forces[1]), ends[1], "the other end's");
                assert!((sum - q * l).norm() < 1e-6 * total, "{what}: {sum:?}");
                let wind = case.wind_pressure.si() > 0.0;
                assert_eq!(q.xy().norm() > 1.0, wind, "{what}: the wind blows on it");
            }
        }
    }
}

/// A suspension string in line with that force, its top where its clamp
/// settles at the post's top, holds the same jumper: the same shape, the
/// string's force the size of the post's — with bending stiffness and
/// without, in still air and in the wind (with a clamp free to turn about
/// it, no moment is passed: the string has none to give).
#[test]
fn a_string_settling_at_the_same_place_gives_the_same_jumper() {
    // (Off the middle only without bending stiffness: a stiff short stretch
    // can bow out to either side, two shapes in balance.)
    for (ei, clamps) in [
        (None, &[0.5][..]),
        (Some(0.0), &[0.5]),
        (Some(0.0), &[0.3]),
        (Some(0.0), &[0.7]),
    ] {
        let line = on_posts(clamps, Stands::Upright, ei);
        let top = tops(&line)[0];
        for case in &weather() {
            let post = jumper(&line, case);
            let on = v(post.supports[0].strings[0].on_post.unwrap());
            let mut hung = line.clone();
            let st = hung.structures.iter_mut().find(|s| s.id == "T3").unwrap();
            let at = st
                .points
                .iter_mut()
                .find(|x| x.label == "JP0-base")
                .unwrap();
            at.position = p(top - on.normalize() * 1.5);
            let x = st
                .strings
                .iter_mut()
                .find(|x| x.label == "JP0-post")
                .unwrap();
            (x.post, x.weight, x.wind_area) = (false, 0.0, 0.0);
            hung.validate().unwrap();
            let string = jumper(&hung, case);
            let x = &string.supports[0].strings[0];
            assert!(x.on_post.is_none() && x.across(string.supports[0].clamp).is_none());
            let what = format!("EI {ei:?} {clamps:?} {} {:?}", case.name, case.wind_from);
            assert!(
                (x.force - on.norm()).abs() < 1e-4 * on.norm(),
                "{what}: {} N, the post's {} N",
                x.force,
                on.norm()
            );
            let apart = post
                .points
                .iter()
                .zip(&string.points)
                .map(|(x, y)| (v(*x) - v(*y)).norm())
                .fold(0.0, f64::max);
            assert!(apart < 1e-4, "{what}: {apart} m apart");
            assert!((post.max_tension - string.max_tension).abs() < 1e-3 * on.norm());
        }
    }
}

/// The post's own weight and the wind on it are the post's: neither hangs
/// on the jumper nor is in the force on its top. A counterweight on its wire
/// point is.
#[test]
fn a_posts_own_weight_does_not_hang_on_the_jumper() {
    let line = on_posts(&[0.5], Stands::Upright, None);
    let case = &weather()[1];
    let plain = jumper(&line, case);
    let changed = |f: &dyn Fn(&mut crate::Structure)| {
        let mut l = line.clone();
        f(l.structures.iter_mut().find(|s| s.id == "T3").unwrap());
        jumper(&l, case)
    };
    let light = changed(&|s| {
        let x = s.strings.iter_mut().find(|x| x.post).unwrap();
        (x.weight, x.wind_area) = (0.0, 0.0);
    });
    assert_eq!(plain, light);
    let weighted = changed(&|s| {
        s.wires
            .iter_mut()
            .find(|w| w.label == "JP0")
            .unwrap()
            .weight = 80.0;
    });
    let on = |j: &JumperShape| v(j.supports[0].strings[0].on_post.unwrap());
    let more = on(&weighted) - on(&plain);
    assert!((more - V3::new(0.0, 0.0, -80.0)).norm() < 1e-4, "{more:?}");
    assert!(
        weighted
            .points
            .iter()
            .zip(&plain.points)
            .all(|(x, y)| (v(*x) - v(*y)).norm() < 1e-6)
    );
}

/// The post's load for its ratings ([`crate::post::post_loads`]): the
/// jumper's force on its top, its own weight and wind at its middle. By
/// hand for an upright post of height h: the load across it at its top
/// giving its base moment is the jumper's push across plus half its wind;
/// its compression the jumper's weight on it plus its own.
#[test]
fn the_posts_ratings_see_the_jumper() {
    let line = on_posts(&[0.5], Stands::Upright, None);
    for case in &weather() {
        let shapes = sections(&line, case);
        let j = jumper(&line, case);
        let on = v(j.supports[0].strings[0].on_post.unwrap());
        let posts = crate::post::post_loads(&line, &library(), case, &shapes);
        assert_eq!(posts.len(), 1);
        let post = &posts[0];
        assert!(post.missing.is_empty() && post.section.is_none());
        assert_eq!(post.clamp_moment, [0.0; 3], "free to turn");
        assert!((v(post.top_force) - on).norm() < 1e-6);
        let own = v(post.own);
        assert!((own.z + 300.0).abs() < 1e-9);
        assert!((own.xy().norm() - 0.2 * case.wind_pressure.si()).abs() < 1e-6);
        let across = (on.xy() + own.xy() * 0.5).norm();
        assert!((post.cantilever() - across).abs() < 1e-6, "{across}");
        assert!((post.compression() - (300.0 - on.z)).abs() < 1e-6);
    }
}

/// Posts too far for the jumper's length: said so, with how far and where,
/// never a jumper beside its post.
#[test]
fn a_jumper_too_short_for_its_post_says_so() {
    // One top out of reach; two, each within reach alone, too far apart.
    let mut one = on_posts(&[0.5], Stands::Upright, None);
    let mut two = on_posts(&[0.45, 0.55], Stands::Upright, None);
    let lift = |line: &mut Line, wire: &str, by: f64| {
        let st = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
        st.wires
            .iter_mut()
            .find(|w| w.label == wire)
            .unwrap()
            .position[2] += by;
    };
    lift(&mut one, "JP0", 30.0);
    lift(&mut two, "JP0", 2.0);
    for line in [one, two] {
        let e = try_jumper(&line, &weather()[0]).unwrap_err().to_string();
        assert!(
            e.contains("too short to reach the post insulator it passes through"),
            "{e}"
        );
        assert!(e.contains("mm beyond the reach"), "{e}");
    }
}

/// A jumper through a post's clamp and a suspension string's: both hold
/// it, the string at its length, the post's clamp at the post's top.
#[test]
fn a_post_and_a_string_hold_one_jumper() {
    let mut line = on_posts(&[0.3, 0.7], Stands::Upright, None);
    let st = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    let top = st.wire("JP1").unwrap().position;
    let base = st
        .points
        .iter_mut()
        .find(|x| x.label == "JP1-base")
        .unwrap();
    base.position = [top[0], top[1], top[2] + 1.5];
    let x = st
        .strings
        .iter_mut()
        .find(|x| x.label == "JP1-post")
        .unwrap();
    x.post = false;
    line.validate().unwrap();
    for case in &weather() {
        let j = jumper(&line, case);
        let (post, string) = (&j.supports[0], &j.supports[1]);
        assert!((v(post.clamp) - tops(&line)[0]).norm() < 1e-6);
        assert!(post.strings[0].on_post.is_some());
        let x = &string.strings[0];
        assert!(x.on_post.is_none() && x.force > 0.0);
        assert!(((v(x.top) - v(string.clamp)).norm() - 1.5).abs() < 1e-6);
    }
}

/// The post's clamp held in the direction `plan` (from ahead, to the right)
/// and `up`, degrees.
fn held(mut line: Line, plan: Option<f64>, up: Option<f64>) -> Line {
    let st = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    for x in st.strings.iter_mut().filter(|x| x.post) {
        (x.exit_direction_deg, x.exit_angle_deg) = (plan, up);
    }
    line.validate().unwrap();
    line
}

/// A clamp held in one direction (2026-12-28), by statics worked out here:
/// a catenary on each side of it, between the end and the clamp's own end at
/// half its length along that direction; the post takes both pulls and the
/// clamp's own metres, and their moment about the clamp's middle. Either way
/// round of the direction is the same line; the jumper goes through it from
/// its first end to its second.
#[test]
fn a_clamp_held_in_one_direction_as_the_statics_say() {
    let free = on_posts(&[0.4], Stands::Upright, Some(0.0));
    let top = tops(&free)[0];
    let st = free.structure("T3").unwrap().orientation_deg;
    for (plan, up) in [(0.0, 0.0), (0.0, 20.0), (25.0, -15.0), (90.0, 10.0)] {
        let line = held(free.clone(), Some(plan), Some(up));
        let turned = held(free.clone(), Some(plan + 180.0), Some(-up));
        for case in &weather() {
            let what = format!("{plan} {up} {} {:?}", case.name, case.wind_from);
            let j = jumper(&line, case);
            let (a, b) = (v(j.points[0]), v(*j.points.last().unwrap()));
            let (l, q) = (j.unstressed_length, load(&line, case, a, b));
            let c = crate::DEFAULT_CLAMP_LENGTH;
            let (p, u) = (f64::to_radians(plan), f64::to_radians(up));
            let level = crate::links::from_structure_axes(st, [p.sin(), p.cos(), 0.0]);
            let mut e = v(level) * u.cos() + V3::z() * u.sin();
            if e.dot(&(b - a)) < 0.0 {
                e = -e;
            }
            let first = catenary(top - e * (c / 2.0) - a, 0.4 * l - c / 2.0, q);
            let second = catenary(b - top - e * (c / 2.0), 0.6 * l - c / 2.0, q);
            let total = (q * l).norm();
            let s = &j.supports[0];
            assert!((v(s.clamp) - top).norm() < 1e-6, "{what}");
            assert!(
                (v(s.direction) - e).norm() < 1e-3,
                "{what}: {:?}",
                s.direction
            );
            let on = v(s.strings[0].on_post.unwrap());
            let by_hand = first[1] + second[0] + q * c;
            assert!(
                (on - by_hand).norm() < 0.005 * total,
                "{what}: {on} {by_hand}"
            );
            let moment = v(s.strings[0].on_post_moment);
            let by_hand = (e * (c / 2.0)).cross(&(second[0] - first[1]));
            assert!(
                (moment - by_hand).norm() < 0.005 * total * c,
                "{what}: {moment} {by_hand}"
            );
            assert!(by_hand.norm() > 0.01 * total * c, "{what}: {by_hand}");
            // The other way round.
            let o = jumper(&turned, case);
            for (x, y) in j.points.iter().zip(&o.points) {
                assert!((v(*x) - v(*y)).norm() < 1e-6, "{what}");
            }
        }
    }
}

/// With bending stiffness: nothing is lost between the jumper's loads, its
/// forces and moments on its ends and on the post, about the post's top. The
/// post's ratings take that moment; a clamp free to turn passes none.
#[test]
fn a_clamp_held_in_one_direction_passes_the_bending_to_the_post() {
    let free = on_posts(&[0.4], Stands::Upright, None);
    let top = tops(&free)[0];
    let line = held(free.clone(), Some(0.0), Some(20.0));
    for case in &weather() {
        let j = jumper(&line, case);
        let (a, b) = (v(j.points[0]), v(*j.points.last().unwrap()));
        let q = load(&line, case, a, b);
        let x = &j.supports[0].strings[0];
        let moment = v(x.on_post_moment);
        let mut left = moment + v(j.end_moments[0]) + v(j.end_moments[1]);
        left += (a - top).cross(&v(j.end_forces[0])) + (b - top).cross(&v(j.end_forces[1]));
        for w in j.points.windows(2) {
            let (from, to) = (v(w[0]), v(w[1]));
            left -= ((from + to) * 0.5 - top).cross(&(q * (to - from).norm()));
        }
        assert!(left.norm() < 1e-2, "{left}");
        assert!(moment.norm() > 5.0, "{moment}");
        let posts = crate::post::post_loads(&line, &library(), case, &sections(&line, case));
        assert!((v(posts[0].clamp_moment) - moment).norm() < 1e-6);
        assert!(crate::post::turning_clamp_note(&line).is_none());
        let bare = jumper(&free, case);
        assert_eq!(bare.supports[0].strings[0].on_post_moment, [0.0; 3]);
    }
    assert!(crate::post::turning_clamp_note(&free).is_some());
}

/// A level clamp without a direction lies along the jumper's ends; an angle
/// alone holds nothing (which side goes down?), and is said to turn.
#[test]
fn what_an_exit_angle_alone_holds() {
    let free = on_posts(&[0.4], Stands::Upright, None);
    let level = held(free.clone(), None, Some(0.0));
    let j = jumper(&level, &weather()[0]);
    let d = v(j.supports[0].direction);
    // (As the ends are given, in still air some millimetres off.)
    let at = |end: &crate::JumperEnd| {
        let p = end.point().unwrap();
        let s = level.structure(&p.structure).unwrap();
        v(s.wire_at_set(p.set).unwrap().position)
    };
    let on = at(&level.jumpers[0].to) - at(&level.jumpers[0].from);
    let on = V3::new(on.x, on.y, 0.0).normalize();
    assert!((d - on).norm() < 1e-3, "{d} {on}");
    assert!(crate::post::turning_clamp_note(&level).is_none());
    let angle = held(free.clone(), None, Some(-15.0));
    let (x, y) = (jumper(&angle, &weather()[0]), jumper(&free, &weather()[0]));
    assert_eq!(x, y);
    assert!(crate::post::turning_clamp_note(&angle).is_some());
}
