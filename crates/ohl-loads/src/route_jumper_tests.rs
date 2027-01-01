// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the routes' own parameters do to the loads beside the sections'
//! (2026-12-28): the breaks shown at calculation level 3 of the set kept, a
//! jumper's own load under its route's parameters, a jumper between two
//! routes under both. Every line and value here is INVENTED.

use std::path::{Path, PathBuf};

use ohl_weather::ObliqueLaw;

use super::*;
use crate::parameter_sets::{keep_worst, load_variants};

fn library() -> ohl_cables::Library {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    ohl_cables::Library::load(&root.join("libraries/cables")).unwrap()
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"calm\"\ntemperature = \"15 °C\"\n\
         [[case]]\nname = \"oblique\"\ntemperature = \"15 °C\"\nwind_pressure = \"800 Pa\"\n\
         wind_direction = 45\n",
    )
    .unwrap()
    .cases
}

fn cases() -> Vec<LoadCase> {
    ["calm", "oblique"]
        .map(|name| LoadCase {
            name: name.into(),
            ..LoadCase::from_weather(name)
        })
        .to_vec()
}

fn loads(line: &Line) -> Vec<CaseLoads> {
    let budget = ohl_wirefe::default_fe_budget();
    structure_loads(line, &library(), &weather(), &cases(), &budget).unwrap()
}

fn at<'a>(loads: &'a [AttachmentLoad], s: &str) -> Vec<&'a AttachmentLoad> {
    loads.iter().filter(|l| l.structure == s).collect()
}

/// With a wire broken in every span at calculation level 3, a structure's
/// loads kept from another route's set have that set's breaks, moves and
/// largest change beside them, not those of the set not kept.
#[test]
fn the_breaks_of_a_flexible_structure_are_of_the_set_kept() {
    let (mut line, library, types, _, _) = crate::level_tests::example();
    line.solver.wind.law = ObliqueLaw::CrossFlow;
    let mut p = line.parameters();
    p.solver.wind.law = ObliqueLaw::Projected;
    line.routes[1].parameters = Some(p);
    let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes.clone_from(&both);
    }
    let mut weather = weather();
    weather.push(weather[0].clone());
    weather[2].name = "everyday".into();
    let cases = [LoadCase {
        name: "broken".into(),
        broken: Some(BrokenWire {
            section: "S1".into(),
            span: BrokenSpan::Every,
            set: None,
            subconductors: None,
        }),
        ..LoadCase::from_weather("oblique")
    }];
    let known = vec!["broken".to_owned()];
    let sections = ohl_sections::SectionLibrary::default();
    let budget = ohl_wirefe::default_fe_budget();
    let compute = |line: &Line| {
        let setup = prepare_structure_loads(
            line, &library, &types, &sections, &weather, &cases, &budget, None, None,
        );
        let loads: Vec<CaseLoads> = structure_loads_at(
            line,
            &library,
            &weather,
            &cases,
            &known,
            &budget,
            Some(&setup),
        )
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
        let usage = capacity::usage(line, &types, &library, &weather, &loads);
        (loads, usage)
    };
    let (mut own, mut usage) = compute(&line);
    let first = own.clone();
    let variants = load_variants(&line);
    assert_eq!(variants.len(), 1);
    let (words, variant, on) = &variants[0];
    let (theirs, their_usage) = compute(variant);
    keep_worst(&mut own, &mut usage, &theirs, their_usage, on, words);
    let l = |c: &[CaseLoads]| c[0].level.clone().unwrap();
    let (kept, base, other) = (l(&own), l(&first), l(&theirs));
    let taken: Vec<&str> = (usage[0].structures.iter())
        .filter(|s| s.under.is_some())
        .map(|s| s.structure.as_str())
        .collect();
    assert!(taken.contains(&"T2"), "{taken:?}");
    let mut wrong = 0;
    for s in line.structures.iter().map(|s| s.id.as_str()) {
        let of = if taken.contains(&s) { &other } else { &base };
        for (a, b, not) in [
            (&kept.rigid_each, &of.rigid_each, &base.rigid_each),
            (&kept.flexible_each, &of.flexible_each, &base.flexible_each),
        ] {
            assert_eq!(a.len(), b.len());
            for ((a, b), not) in a.iter().zip(b).zip(not) {
                let most = |l: &BrokenLoads| crate::parameter_sets::components(&l.loads, s);
                println!(
                    "{s} span {}: shown {:.0?} N, of the set kept {:.0?} N, of the other {:.0?} N",
                    a.span,
                    most(a),
                    most(b),
                    most(not)
                );
                wrong += usize::from(a.span != b.span || at(&a.loads, s) != at(&b.loads, s));
            }
        }
        let shown = |l: &FlexibleLoads| (l.largest_change(s), l.largest_move(s).cloned());
        println!("{s}: {:?}; of the set kept {:?}", shown(&kept), shown(of));
        wrong += usize::from(shown(&kept) != shown(of));
    }
    assert_eq!(wrong, 0);
}

/// The example line with its jumper at T3 held by a string of its own, and a
/// second one from S3's clamp to a wire point fixed to T3; "main" and "branch"
/// its routes, "branch" with the parameters `p` makes of the line's.
fn held(p: impl Fn(&mut ohl_line::parameters::Parameters)) -> Line {
    let file: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/synthetic-line/synthetic-line.ohl.json");
    let mut line = Line::load(&file).unwrap();
    crate::tests::hold_the_jumper(&mut line, &library());
    let mut own = line.parameters();
    p(&mut own);
    if line.routes.len() < 2 {
        let mut r = line.routes[0].clone();
        r.id = "branch".into();
        line.routes.push(r);
    }
    line.routes[1].parameters = Some(own);
    let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    let from = line.jumpers[0].from.point().unwrap().clone();
    let clamp = t3.wire_at_set(from.set).unwrap().position;
    t3.wires.push(ohl_line::WirePoint {
        description: Default::default(),
        label: "FIX".into(),
        position: [clamp[0], clamp[1] + 3.0, clamp[2] - 1.0],
        set: Some(90),
        weight: 0.0,
    });
    let mut second = line.jumpers[0].clone();
    second.id = "J-fixed".into();
    second.set_supports(Vec::new());
    second.length = None;
    second.sag = Some(0.8);
    second.to = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T3", 90));
    line.jumpers.push(second);
    line.validate().unwrap();
    line
}

fn on_routes(line: &mut Line, of: impl Fn(&str) -> Vec<&'static str>) {
    let ids: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes = (of(&s.id).into_iter())
            .map(|r| ids[usize::from(r == "branch")].clone())
            .collect();
    }
}

/// Every structure on the route with its own parameters: the loads are those of
/// the line with these parameters, the jumpers' own ones too (before, these
/// took the line's).
#[test]
fn a_jumpers_own_load_is_under_its_routes_parameters() {
    let mut line = held(|p| {
        p.solver.wind.law = ObliqueLaw::CrossFlow;
        p.defaults.jumper_stiffness_factor *= 0.2;
        p.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    });
    on_routes(&mut line, |_| vec!["branch"]);
    let p = line.routes[1].parameters.clone().unwrap();
    let (own, right) = (loads(&line), loads(&line.with_parameters(&p)));
    let wrong = loads(&line.with_parameters(&line.parameters()));
    let mut most = 0.0f64;
    for ((a, b), c) in own.iter().zip(&right).zip(&wrong) {
        assert_eq!(a.loads.len(), b.loads.len());
        for ((x, y), z) in a.loads.iter().zip(&b.loads).zip(&c.loads) {
            if ["JS", "FIX"].contains(&x.point.as_str()) {
                println!(
                    "{} {} {}: {:.0?} N; the route's {:.0?} N; the line's {:.0?} N",
                    a.case.name, x.structure, x.point, x.factored, y.factored, z.factored
                );
            }
        }
        for (x, y) in a.loads.iter().zip(&b.loads) {
            for k in 0..3 {
                most = most.max((x.factored[k] - y.factored[k]).abs());
            }
        }
    }
    assert!(most < 1e-6, "{most} N");
    // What the run says of the jumpers' pull is of the route's option.
    let said = |c: &[CaseLoads]| {
        (c[0].notes.iter())
            .filter(|n| n.contains("jumper"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(said(&own), said(&right));
}

/// T3 on both routes, S1 on the first and S3 on the second, the jumper between
/// them: its loads under each route's parameters, the worst kept and named.
#[test]
fn a_jumper_between_two_routes_is_taken_under_both() {
    let mut line = held(|p| p.defaults.jumper_stiffness_factor *= 0.2);
    on_routes(&mut line, |s| match s {
        "T3" => vec!["main", "branch"],
        "T6" | "T7" => vec!["branch"],
        _ => vec!["main"],
    });
    let p = line.routes[1].parameters.clone().unwrap();
    let string = |c: &[CaseLoads]| {
        let l = c[1].loads.iter().find(|l| l.point == "JS").unwrap();
        l.factored
    };
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3);
    let mut own = loads(&line);
    let (first, second) = (
        string(&loads(&line.with_parameters(&line.parameters()))),
        string(&loads(&line.with_parameters(&p))),
    );
    println!("JS under the first {first:.1?} N, under the second {second:.1?} N");
    assert!(!near(first, second));
    let variants = load_variants(&line);
    assert_eq!(variants.len(), 1, "one more set");
    let (words, variant, on) = &variants[0];
    assert!(on.contains("T3") && on.len() == 1, "{on:?}");
    let theirs = loads(variant);
    assert!(near(string(&own), first), "{:?}", string(&own));
    assert!(near(string(&theirs), second), "{:?}", string(&theirs));
    // No usage known: the larger load of the two, and a larger component of
    // the other said.
    let types = ohl_structures::StructureLibrary::default();
    let usage = |l: &Line, c: &[CaseLoads]| capacity::usage(l, &types, &library(), &weather(), c);
    let (mut worst, other) = (usage(&line, &own), usage(variant, &theirs));
    keep_worst(&mut own, &mut worst, &theirs, other, on, words);
    let t3 = (worst[1].structures.iter()).find(|s| s.structure == "T3");
    let t3 = t3.unwrap();
    assert!(
        (t3.notes.iter()).any(|n| n.contains("Parameters per route: ")),
        "{:?}",
        t3.notes
    );
    let note = crate::parameter_sets::loads_note(&line, false).unwrap();
    assert!(note.contains("a jumper between"), "{note}");
}

/// Two jumpers between the same two routes at one tower: joined by the section
/// they both hang from, so one set at a time, and said; one alone: every state
/// is one of the two solves, nothing left out.
#[test]
fn two_jumpers_between_two_routes_are_said() {
    let mut line = held(|p| p.defaults.jumper_stiffness_factor *= 0.2);
    line.jumpers.retain(|j| j.id != "J-fixed");
    on_routes(&mut line, |s| match s {
        "T3" => vec!["main", "branch"],
        "T6" | "T7" => vec!["branch"],
        _ => vec!["main"],
    });
    let notes = |line: &Line| crate::each_set::notes(line, &|_| true, false);
    assert_eq!(notes(&line), Vec::<String>::new());
    // (From S2 to the clamp of S3, held by the same string.)
    let mut second = line.jumpers[0].clone();
    second.id = "J2".into();
    second.to = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T3", 11));
    line.jumpers.push(second);
    let said = notes(&line);
    assert!(said.len() == 1, "{said:?}");
    for words in [
        "NOT ON THE SAFE SIDE",
        "jumpers between such routes",
        "(T3)",
    ] {
        assert!(said[0].contains(words), "{said:?}");
    }
}

/// Beside the jumper between the two routes, a section of T3 that can be under
/// both: every combination is taken, the jumper under one set and the section
/// under the other among them, named.
#[test]
fn a_jumper_and_a_section_each_under_its_own_set() {
    let mut line = held(|p| {
        p.defaults.jumper_stiffness_factor *= 0.2;
        p.solver.wind.law = ObliqueLaw::CrossFlow;
    });
    line.jumpers.retain(|j| j.id != "J-fixed");
    let tension = line.sections[0].stringing.clone();
    let s2 = line.sections.iter_mut().find(|s| s.id == "S2").unwrap();
    s2.stringing = tension;
    s2.points
        .retain(|p| ["T3", "T4"].contains(&p.structure.as_str()));
    line.validate().unwrap();
    on_routes(&mut line, |s| match s {
        "T3" | "T4" => vec!["main", "branch"],
        "T6" | "T7" => vec!["branch"],
        _ => vec!["main"],
    });
    assert!(crate::each_set::structures(&line).contains("T3"));
    let notes = crate::each_set::notes(&line, &|s| s == "T3", false);
    assert!(
        notes.len() == 1 && !notes[0].contains("NOT ON THE SAFE SIDE"),
        "{notes:?}"
    );
    let own = loads(&line);
    let variants = load_variants(&line);
    let (words, variant, at) = &variants[0];
    let theirs = loads(variant);
    let run = crate::each_set::Run {
        words,
        at,
        loads: theirs.iter().collect(),
    };
    let states = crate::each_set::states(&line, &own.iter().collect::<Vec<_>>(), &[run]);
    let of = |c: &CaseLoads, point: &str| {
        let l = c.loads.iter();
        let mut l = l.filter(|l| l.structure == "T3" && l.point == point);
        l.next().unwrap().factored
    };
    let s2 = {
        let l = own[1].loads.iter();
        let mut l = l.filter(|l| l.structure == "T3" && l.sections == ["S2"]);
        l.next().unwrap().point.clone()
    };
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6);
    let mixed: Vec<_> = states.at("oblique", "T3").collect();
    assert_eq!(mixed.len(), 2);
    for (words, c) in mixed {
        println!("{words}: {:.0?}, {:.0?}", of(c, "JS"), of(c, &s2));
        let jumper_theirs = near(of(c, "JS"), of(&theirs[1], "JS"));
        assert_ne!(jumper_theirs, near(of(c, "JS"), of(&own[1], "JS")));
        assert_eq!(near(of(c, &s2), of(&own[1], &s2)), jumper_theirs);
        assert_eq!(near(of(c, &s2), of(&theirs[1], &s2)), !jumper_theirs);
        assert!(
            words.contains("jumper J-T3-branch") && words.contains("S2"),
            "{words}"
        );
    }
}

/// The remarks on estimated loads name the jumpers of the routes that take the
/// estimate, whatever the line's own option; none where no route does.
#[test]
fn the_remarks_follow_the_routes_option() {
    use crate::jumper_notes::{Computed, measured_note, wire_note};
    use ohl_line::JumperLoads::{Estimate, Pull};
    let mut line = held(|p| p.solver.jumper_loads = Estimate);
    line.solver.jumper_loads = Pull;
    let ids: Vec<String> = line.jumpers.iter().map(|j| j.id.clone()).collect();
    let jumpers: Vec<&str> = ids.iter().map(String::as_str).collect();
    let notes = |line: &Line| {
        [
            crate::jumper_notes::estimate_note(line, &|_| true),
            wire_note(line, Computed::Distance, &|_, _| true),
            measured_note(line, &[], &jumpers),
        ]
    };
    on_routes(&mut line, |_| vec!["branch"]);
    let right = notes(&line.with_parameters(&line.routes[1].parameters.clone().unwrap()));
    assert!(right.iter().all(Option::is_some));
    assert_eq!(notes(&line), right);
    on_routes(&mut line, |_| vec!["main"]);
    assert_eq!(notes(&line), [None, None, None]);
    // (Trials that solve each section alone take the estimate whatever the
    // route asks for.)
    assert!(wire_note(&line, Computed::Stringing, &|_, _| true).is_some());
}

/// The jumpers solved for a check hang under their own route's parameters
/// (2026-12-29; before, every check beside the drawing solved them under the
/// line's): two at one clamp of a route, one of another route, along the wind
/// as it rises and as it falls, to the bit as all the line's jumpers under that
/// set give them. On a line of one set nothing but the plain solve.
#[test]
fn a_checks_jumpers_hang_under_their_routes_parameters() {
    use crate::jumper_sets::Drawn;
    use ohl_line::jumper::{JumperShape, WindPath, solve_jumpers_on};
    use ohl_line::solve::{SectionShape, solve_line};
    let mut line = held(|p| {
        p.solver.wind.law = ObliqueLaw::CrossFlow;
        p.defaults.jumper_stiffness_factor *= 0.2;
    });
    on_routes(&mut line, |s| match s {
        "T3" | "T6" | "T7" => vec!["branch"],
        _ => vec!["main"],
    });
    // One of the other route's, at T2.
    let mut third = line.jumpers[1].clone();
    third.id = "J-main".into();
    let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
    let clamp = t2.wire_at_set(1).unwrap().position;
    t2.wires.push(ohl_line::WirePoint {
        description: Default::default(),
        label: "FIX".into(),
        position: [clamp[0] + 3.0, clamp[1], clamp[2] - 1.0],
        set: Some(90),
        weight: 0.0,
    });
    third.from = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T2", 1));
    third.to = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T2", 90));
    line.jumpers.push(third);
    line.validate().unwrap();
    let library = library();
    let sets = line.parameter_sets();
    let drawn = crate::jumper_sets::drawn_under(&line, &sets);
    assert_eq!(drawn[0], drawn[1]);
    assert_ne!(drawn[0], drawn[2]);
    let apart = |a: &JumperShape, b: &JumperShape| {
        (a.points.iter().zip(&b.points))
            .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt())
            .fold(0.0, f64::max)
    };
    let mut most = 0.0f64;
    for case in weather() {
        let shapes: Vec<SectionShape> = solve_line(&line, &library, &case)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        for path in [
            WindPath::default(),
            WindPath {
                falling_from: Some(1200.0),
                still_shapes: false,
            },
        ] {
            let got = Drawn::of(&line).solve(&library, &case, &shapes, path, 4);
            let line_own = solve_jumpers_on(&line, &library, &case, &shapes, path);
            assert_eq!(got.len(), line.jumpers.len());
            for (k, j) in got.iter().enumerate() {
                let under = line.preferring(&sets, drawn[k]);
                let right = solve_jumpers_on(&under, &library, &case, &shapes, path);
                assert_eq!(format!("{j:?}"), format!("{:?}", right[k]), "{k}");
                let off = apart(j.as_ref().unwrap(), line_own[k].as_ref().unwrap());
                println!(
                    "{} {}: {off:.3} m from the line's",
                    case.name, line.jumpers[k].id
                );
                most = most.max(off);
            }
        }
    }
    assert!(most > 0.05, "{most} m");
    // One set: the line's own solve, to the bit.
    line.routes[1].parameters = None;
    let case = &weather()[1];
    let shapes: Vec<SectionShape> = solve_line(&line, &library, case)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    let plain = ohl_line::jumper::solve_jumpers(&line, &library, case, &shapes);
    let got = crate::jumper_sets::solve_jumpers(&line, &library, case, &shapes);
    assert_eq!(format!("{got:?}"), format!("{plain:?}"));
    let started = std::time::Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(Drawn::of(&line));
    }
    println!(
        "made ready on a line of one set: {:?} each",
        started.elapsed() / 1000
    );
}

/// The jumpers of a line of several sets, each solved for its own set alone
/// (2026-12-29, for speed), are to the bit what a solve of every jumper of the
/// line under that set gives, on one thread and on several: with jumpers that
/// hang on another's point, of their own and of another set, and at a structure
/// whose hinged post turns with its jumper.
#[test]
fn a_sets_jumpers_alone_are_as_among_all() {
    use crate::jumper_sets::{Drawn, solve_these};
    use ohl_line::jumper::{JumperShape, WindPath, solve_jumpers, solve_jumpers_on};
    use ohl_line::solve::{SectionShape, solve_line};
    use ohl_line::{JumperEnd, SectionPoint, Tap};
    // At T3, from a section's clamp each: one of route main's (set 1 there),
    // one of the branch's (set 2), with a point each; and on each point one
    // hanging of its own route and one of the other's.
    let mut hanging = held(|p| {
        p.solver.wind.law = ObliqueLaw::CrossFlow;
        p.defaults.jumper_stiffness_factor *= 0.2;
    });
    on_routes(&mut hanging, |s| match s {
        "T3" => vec!["main", "branch"],
        "T6" | "T7" => vec!["branch"],
        _ => vec!["main"],
    });
    let plain = hanging.jumpers[1].clone();
    let t3 = hanging.structures.iter_mut().find(|s| s.id == "T3");
    t3.unwrap().wires.push(ohl_line::WirePoint {
        description: Default::default(),
        label: "FIX2".into(),
        position: [640.0, -9.5, 522.5],
        set: Some(91),
        weight: 0.0,
    });
    let from = |set: u32| JumperEnd::Wire(SectionPoint::new("T3", set));
    for (host, set, other, to) in [("J-a", 1, 2, 90), ("J-b", 2, 1, 91)] {
        let mut j = plain.clone();
        (j.id, j.from, j.to) = (host.into(), from(set), from(to));
        j.points = vec![ohl_line::JumperPoint {
            label: "K".into(),
            at: ohl_line::JumperPlace::Fraction(0.4),
            description: String::new(),
            object: Some(ohl_line::LineObject::clamp(10.0)),
        }];
        hanging.jumpers.push(j);
        for (n, set) in [("own", set), ("other", other)] {
            let mut j = plain.clone();
            (j.id, j.from) = (format!("{host}-{n}"), from(set));
            j.to = JumperEnd::tap(Tap::Jumper {
                jumper: host.into(),
                point: "K".into(),
            });
            (j.sag, j.length) = (None, Some(8.0));
            // Listed before the one it hangs on.
            hanging.jumpers.insert(0, j);
        }
    }
    hanging.validate().unwrap();
    // A hinged post at T2 turned with its jumper; at T3, on the other route,
    // a jumper of its own between two points no section ends at.
    let mut turning = super::post_tests::with_pivoting_posts();
    let mut own = turning.parameters();
    own.defaults.jumper_exit_angle_deg += 20.0;
    turning.routes = vec![
        ohl_line::Route::new("main", "main"),
        ohl_line::Route::new("branch", "branch"),
    ];
    turning.routes[1].parameters = Some(own);
    on_routes(&mut turning, |s| {
        vec![if s == "T3" { "branch" } else { "main" }]
    });
    let t3 = turning.structures.iter_mut().find(|s| s.id == "T3");
    let t3 = t3.unwrap();
    for (set, y) in [(80, 2.0), (81, 5.0)] {
        t3.wires.push(ohl_line::WirePoint {
            description: Default::default(),
            label: format!("FIX{set}"),
            position: [600.0, y, 28.0],
            set: Some(set),
            weight: 0.0,
        });
    }
    let mut apart = turning.jumpers[0].clone();
    (apart.id, apart.bending_stiffness) = ("J-apart".into(), None);
    (apart.from, apart.to) = (
        JumperEnd::Wire(SectionPoint::new("T3", 80)),
        JumperEnd::Wire(SectionPoint::new("T3", 81)),
    );
    turning.jumpers.push(apart);
    turning.validate().unwrap();
    let library = library();
    for (what, line) in [("hanging", &hanging), ("turning", &turning)] {
        let sets = line.parameter_sets();
        let drawn = crate::jumper_sets::drawn_under(line, &sets);
        assert!(drawn.contains(&0) && drawn.contains(&1), "{what} {drawn:?}");
        for case in weather() {
            let shapes: Vec<SectionShape> = solve_line(line, &library, &case)
                .into_iter()
                .collect::<Result<_, _>>()
                .unwrap();
            for falling_from in [None, Some(1200.0)] {
                let path = WindPath {
                    falling_from,
                    still_shapes: falling_from.is_none(),
                };
                let mut all: Vec<Option<Result<JumperShape, _>>> = vec![None; line.jumpers.len()];
                let ready = Drawn::of(line);
                for (under, on) in ready.lines() {
                    let solved = solve_jumpers_on(under, &library, &case, &shapes, path);
                    for &k in on {
                        all[k] = Some(solved[k].clone());
                    }
                    // As the structure loads take them, one alone too.
                    for on in [on, &on[..1]]
                        .into_iter()
                        .filter(|_| falling_from.is_none())
                    {
                        let still = solve_jumpers(under, &library, &case, &shapes);
                        let these = solve_these(under, &library, &case, &shapes, on);
                        for &k in on {
                            let these = these[k].as_ref().unwrap();
                            assert_eq!(format!("{these:?}"), format!("{:?}", still[k]), "{what}");
                        }
                    }
                }
                for threads in [1, 4] {
                    let got = ready.solve(&library, &case, &shapes, path, threads);
                    assert_eq!(got.len(), all.len());
                    for ((j, got), all) in line.jumpers.iter().zip(&got).zip(&all) {
                        let shape = got
                            .as_ref()
                            .unwrap_or_else(|e| panic!("{what} {}: {e}", j.id));
                        if what == "turning" && j.id == "J" {
                            assert!(!shape.pivots.is_empty());
                        }
                        let all = all.as_ref().unwrap();
                        assert_eq!(format!("{got:?}"), format!("{all:?}"), "{what} {}", j.id);
                    }
                }
            }
        }
    }
}

/// The loads on a fixed post with a jumper (one ending in its clamp, one
/// passing through it) on a route with parameters of its own are those of the
/// line with these parameters, to the bit (2026-12-29; before, the string check
/// took them under the line's).
#[test]
fn a_posts_jumpers_are_under_their_routes_parameters() {
    let library = library();
    for (what, mut line) in [
        ("ending", super::post_tests::with_a_jumper(true)),
        (
            "through",
            super::post_tests::with_a_jumper_through_a_post(true),
        ),
    ] {
        line.jumpers[0].bending_stiffness = None;
        line.routes = vec![
            ohl_line::Route::new("main", "main"),
            ohl_line::Route::new("branch", "branch"),
        ];
        let mut p = line.parameters();
        p.defaults.jumper_exit_angle_deg = 80.0;
        p.defaults.jumper_stiffness_factor *= 0.3;
        line.routes[1].parameters = Some(p.clone());
        on_routes(&mut line, |_| vec!["branch"]);
        for case in weather() {
            let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
                .into_iter()
                .collect::<Result<_, _>>()
                .unwrap();
            let of = |l: &Line| ohl_line::post::post_loads(l, &library, &case, &shapes);
            let got = crate::post_sets::post_loads(&line, &library, &case, &shapes);
            let (right, before) = (of(&line.with_parameters(&p)), of(&line));
            for ((g, r), b) in got.iter().zip(&right).zip(&before) {
                println!(
                    "{what} {}: {} across its axis {:.1} N, by the route's parameters {:.1} N, \
                     by the line's {:.1} N",
                    case.name,
                    g.label,
                    g.cantilever(),
                    r.cantilever(),
                    b.cantilever()
                );
            }
            assert_eq!(format!("{got:?}"), format!("{right:?}"));
            assert_ne!(format!("{got:?}"), format!("{before:?}"));
        }
        // One set: the plain function's.
        line.routes[1].parameters = None;
        let case = &weather()[1];
        let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, case)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            crate::post_sets::post_loads(&line, &library, case, &shapes),
            ohl_line::post::post_loads(&line, &library, case, &shapes)
        );
    }
}

/// Two jumpers between two routes through one post: its loads for every
/// combination of the sets they may be under, those with both under one set as
/// the line with it gives them.
#[test]
fn a_post_with_jumpers_between_two_routes_is_loaded_under_each_combination() {
    let library = library();
    let mut line = held(|p| p.defaults.jumper_exit_angle_deg = 80.0);
    line.jumpers.retain(|j| j.id != "J-fixed");
    let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    let post = t3.strings.iter_mut().find(|s| s.label == "JI").unwrap();
    post.post = true;
    on_routes(&mut line, |s| match s {
        "T3" => vec!["main", "branch"],
        "T6" | "T7" => vec!["branch"],
        _ => vec!["main"],
    });
    let sets = line.parameter_sets();
    let case = &weather()[1];
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, case)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    let top = |l: &ohl_line::post::PostLoad| {
        assert!(l.missing.is_empty(), "{:?}", l.missing);
        l.top_force
    };
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6);
    for jumpers in [1, 2, 7] {
        while line.jumpers.len() < jumpers {
            let mut next = line.jumpers[0].clone();
            next.id = format!("J{}", line.jumpers.len() + 1);
            std::mem::swap(&mut next.from, &mut next.to);
            next.length = next.length.map(|l| l + 0.5);
            line.jumpers.push(next);
        }
        line.validate().unwrap();
        let of = |k: usize| {
            let l = line.preferring(&sets, k);
            top(&ohl_line::post::post_loads(&l, &library, case, &shapes)[0])
        };
        let (first, second) = (of(0), of(1));
        assert!(!near(first, second), "{first:?} {second:?}");
        let got = crate::post_sets::post_loads(&line, &library, case, &shapes);
        let got: Vec<[f64; 3]> = got.iter().map(top).collect();
        let more = crate::post_sets::more(&line);
        if jumpers == 7 {
            // Of 128 as many as the limit, those with all under one set first;
            // each once.
            assert_eq!(more, [("T3".to_owned(), "JI".to_owned(), 128)]);
            assert_eq!(got.len(), crate::each_set::MAX_STATES);
            assert!(near(got[0], first) && near(got[1], second));
            assert!(
                got[2..]
                    .iter()
                    .all(|g| !near(*g, first) && !near(*g, second))
            );
            continue;
        }
        assert!(more.is_empty(), "{more:?}");
        println!("{jumpers} jumper(s): {got:.1?}; both under one set {first:.1?}, {second:.1?}");
        assert_eq!(got.len(), 1 << jumpers);
        assert!(near(got[0], first) && near(got[got.len() - 1], second));
        if jumpers == 2 {
            // One under each: what the two share is counted once.
            let sum = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] + b[k]);
            assert!(!near(got[1], first) && !near(got[1], got[2]));
            assert!(near(sum(got[1], got[2]), sum(first, second)));
        }
    }
}

/// Every route on a heavier version of the wire: the jumpers given by their sag
/// are cut and hang as on the line read alone with that wire, bit for bit
/// (before 2027-01-01, their lengths were cut between spans of the model's
/// version), and so are their loads.
#[test]
fn a_jumper_hangs_between_spans_of_its_routes_wire() {
    use ohl_line::jumper::JumperShape;
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    const WIRE: &str = "acsr-drake-26-7";
    const OWN: &str = "acsr-drake-26-7__v2";
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../libraries/cables")
        .join("acsr-examples.ohlw");
    let text = std::fs::read_to_string(shipped).unwrap();
    let mut library = library();
    for (weight, moved) in [("1.3675 lbm/ft", "heavier"), ("0.8205 lbm/ft", "lighter")] {
        let own = format!("{OWN}{moved}");
        // (The other wires of the file are in the library already.)
        let start = text.find(&format!("id = \"{WIRE}\"")).unwrap();
        let end = text[start..].find("\n[[").map_or(text.len(), |n| start + n);
        let head = &text[..text.find("[[").unwrap()];
        let entry = text[start..end]
            .replace(WIRE, &own)
            .replace("\"1.094 lbm/ft\"", &format!("{weight:?}"));
        let table = text[..start].rfind("[[").unwrap();
        let file = format!("{head}{}{entry}", &text[table..start]);
        library.add_toml(Path::new(moved), &file).unwrap();
        let mut line = held(|_| {});
        line.routes[1].parameters = None;
        on_routes(&mut line, |_| vec!["branch"]);
        assert!(line.jumpers.iter().any(|j| j.sag.is_some()));
        let mut alone = line.clone();
        for wire in (alone.sections.iter_mut().map(|s| &mut s.cable))
            .chain(alone.jumpers.iter_mut().map(|j| &mut j.cable))
        {
            assert_eq!(wire, WIRE);
            wire.clone_from(&own);
        }
        let mut pinned = line.clone();
        pinned.route_libraries = std::sync::Arc::new(RouteLibraries {
            sets: vec![RouteLibrary {
                routes: line.routes.iter().map(|r| r.id.clone()).collect(),
                entries: [("cables".into(), [(WIRE.into(), own.clone())].into())].into(),
                words: String::new(),
            }],
            ..RouteLibraries::default()
        });
        for case in &weather() {
            let shapes = |l: &Line| -> Vec<_> {
                (ohl_line::solve::solve_line(l, &library, case).into_iter())
                    .map(Result::unwrap)
                    .collect()
            };
            let spans = shapes(&alone);
            assert_eq!(spans, shapes(&pinned));
            let hang = |l: &Line| -> Vec<JumperShape> {
                (jumper_sets::solve_jumpers(l, &library, case, &spans).into_iter())
                    .map(Result::unwrap)
                    .collect()
            };
            let (own, right, before) = (hang(&pinned), hang(&alone), hang(&line));
            let off = |a: &[JumperShape], b: &[JumperShape]| {
                (a.iter().zip(b))
                    .flat_map(|(a, b)| a.points.iter().zip(&b.points))
                    .map(|(p, q)| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt())
                    .fold(0.0, f64::max)
            };
            println!(
                "{moved}, {}: {:.4} m from the line read alone; the model's wire {:.4} m",
                case.name,
                off(&own, &right),
                off(&before, &right)
            );
            assert_eq!(own, right);
        }
        let budget = ohl_wirefe::default_fe_budget();
        let of = |l: &Line| structure_loads(l, &library, &weather(), &cases(), &budget).unwrap();
        for (a, b) in of(&pinned).iter().zip(&of(&alone)) {
            assert_eq!(a.loads.len(), b.loads.len());
            for (x, y) in a.loads.iter().zip(&b.loads) {
                assert_eq!(x.factored, y.factored, "{} {}", x.structure, x.point);
            }
        }
    }
}
