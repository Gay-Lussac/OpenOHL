// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Each section at a structure under a parameter set of its own
//! ([`crate::each_set`], 2026-12-25; before, all of them under one set at a
//! time, and said to be left out). Every line and value here is INVENTED.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::*;
use crate::capacity::CaseUsage;
use crate::each_set::{MAX_STATES, Run, States, keep_worst, states};
use crate::parameter_sets::load_variants;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&root().join("libraries/cables")).unwrap()
}

/// Two single 300 m spans of drake, S1 and S2, both ending on T2's one wire
/// point; every structure on routes A (the cross-flow law for the wind at an
/// angle to a wire) and B (the line's own, the projected area).
fn two_sections() -> Line {
    Line::load(&two_sections_file()).unwrap()
}

fn two_sections_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/two-sections-two-sets.ohl.json")
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"calm\"\ntemperature = \"15 °C\"\n\
         [[case]]\nname = \"everyday\"\ntemperature = \"15 °C\"\n\
         [[case]]\nname = \"ice\"\ntemperature = \"-5 °C\"\nice_thickness = \"10 mm\"\n\
         [[case]]\nname = \"oblique\"\ntemperature = \"15 °C\"\nwind_pressure = \"1000 Pa\"\n\
         wind_direction = 45\n",
    )
    .unwrap()
    .cases
}

/// The loads of `cases` on `line` as given and under each other set, with the
/// combinations.
struct Computed {
    own: Vec<CaseLoads>,
    others: Vec<(String, BTreeSet<String>, Vec<CaseLoads>)>,
    states: States,
}

fn compute(line: &Line, library: &ohl_cables::Library, cases: &[LoadCase]) -> Computed {
    let budget = ohl_wirefe::default_fe_budget();
    let loads = |l: &Line| structure_loads(l, library, &weather(), cases, &budget).unwrap();
    let own = loads(line);
    let others: Vec<_> = (load_variants(line).into_iter())
        .map(|(words, variant, at)| (words, at, loads(&variant)))
        .collect();
    let runs: Vec<Run> = (others.iter())
        .map(|(words, at, loads)| Run {
            words,
            at,
            loads: loads.iter().collect(),
        })
        .collect();
    let states = states(line, &own.iter().collect::<Vec<_>>(), &runs);
    Computed {
        own,
        others,
        states,
    }
}

/// The load at `structure`'s point `point`.
fn at<'a>(loads: &'a [AttachmentLoad], structure: &str, point: &str) -> &'a AttachmentLoad {
    (loads.iter())
        .find(|l| l.structure == structure && l.point == point)
        .unwrap_or_else(|| panic!("no load at {structure} {point}"))
}

fn oblique() -> LoadCase {
    of_weather("oblique")
}

/// The load case of the weather case `name`, by the same name.
fn of_weather(name: &str) -> LoadCase {
    LoadCase {
        name: name.into(),
        ..LoadCase::from_weather(name)
    }
}

/// The horizontal tension of a level 300 m span of drake strung at 20 kN,
/// loaded to `w` per metre at the same temperature: the parabola's change of
/// state, H²(H − H₀ + EA·w₀²L²/(24 H₀²)) = EA·w²L²/24, by Newton.
fn hand_tension(ea: f64, w0: f64, w: f64) -> f64 {
    let (span, h0) = (300.0f64, 20_000.0f64);
    let a = h0 - ea * w0 * w0 * span * span / (24.0 * h0 * h0);
    let b = ea * w * w * span * span / 24.0;
    let mut h = h0 * w / w0;
    for _ in 0..60 {
        h -= (h * h * (h - a) - b) / (3.0 * h * h - 2.0 * a * h);
    }
    h
}

/// By hand: S1 pulls T2 back, S2 ahead. Under one set both pull alike and
/// nothing is left along the line; with the wind from 45° at 1000 Pa S1 under
/// route A's set carries q·d·sin²45° per metre across, S2 under B's q·d·sin 45°,
/// so S2 pulls harder by the difference of the two tensions (parabola). T2
/// withstands 10 kN along the line: the mixed one governs, where every section
/// under one set at a time uses nothing of it.
#[test]
fn the_worst_of_two_sections_is_each_under_its_own_set() {
    let (line, library) = (two_sections(), library());
    let mut c = compute(&line, &library, &[oblique()]);
    let cable = library.get("acsr-drake-26-7").unwrap();
    let (ea, w0, d) = (
        cable.axial_stiffness().si(),
        cable.weight().si(),
        cable.diameter.si(),
    );
    let sine = std::f64::consts::FRAC_1_SQRT_2;
    let (cross, projected) = (1000.0 * d * sine * sine, 1000.0 * d * sine);
    let [low, high] = [cross, projected].map(|p| hand_tension(ea, w0, w0.hypot(p)));
    let hand = high - low;
    assert!(hand > 2_000.0, "{hand}");

    // One set at a time: balanced along the line.
    assert_eq!(c.others.len(), 1);
    for loads in [&c.own, &c.others[0].2] {
        let l = at(&loads[0].loads, "T2", "W1");
        assert!(l.factored[1].abs() < 1.0, "{l:?}");
    }
    // The two others: S1 and S2 each under a set of its own.
    let mixed: Vec<(&str, &CaseLoads)> = c.states.at("oblique", "T2").collect();
    assert_eq!(mixed.len(), 2);
    let mut along = Vec::new();
    for (words, loads) in &mixed {
        assert!(words.contains("(S1)") && words.contains("(S2)"), "{words}");
        let l = at(&loads.loads, "T2", "W1");
        assert!(
            (l.factored[1].abs() - hand).abs() < 0.03 * hand,
            "{} N along the line, by hand {hand} N",
            l.factored[1]
        );
        // Across: half of each span, one with each wind.
        let across = 150.0 * (cross + projected);
        assert!(
            (l.factored[0].abs() - across).abs() < 0.02 * across,
            "{} N across, by hand {across} N",
            l.factored[0]
        );
        along.push(l.factored[1]);
    }
    assert!(along[0] * along[1] < 0.0, "one ahead, one back: {along:?}");
    // T1 and T3 hold one section each: nothing to combine.
    for id in ["T1", "T3"] {
        assert_eq!(c.states.at("oblique", id).count(), 0);
    }

    // The usage: T2's type withstands 10 kN along the line at W1.
    #[derive(serde::Deserialize)]
    struct Doc {
        capacity: ohl_structures::Capacity,
    }
    let dir = root().join("examples/synthetic-line/Structures");
    let example = ohl_structures::StructureLibrary::load_dir(&dir).unwrap();
    let mut tower = example.get("type-01").unwrap().clone();
    tower.id = "tower".into();
    tower.capacity = Some(
        toml::from_str::<Doc>(
            "[[capacity.attachment]]\npoint = \"W1\"\ntransverse = \"1000 kN\"\n\
             longitudinal = \"10 kN\"\nvertical = \"1000 kN\"\nuplift = \"1000 kN\"\n",
        )
        .unwrap()
        .capacity,
    );
    let mut types = ohl_structures::StructureLibrary::default();
    types.insert(Path::new("tower.ohls"), tower).unwrap();
    let mut typed = line.clone();
    for s in &mut typed.structures {
        s.structure_type = Some("tower".into());
    }
    let usage = |loads: &[CaseLoads]| capacity::usage(&typed, &types, &library, &weather(), loads);
    let used = |u: &[CaseUsage]| {
        let t2 = (u[0].structures.iter())
            .find(|s| s.structure == "T2")
            .unwrap();
        (t2.loads.as_ref().unwrap().usage, t2.clone())
    };
    let mut worst = usage(&c.own);
    let (before, t2) = used(&worst);
    assert!(before < 0.02, "{before}");
    assert_eq!(t2.under, None);
    let of_states = usage(&c.states.loads);
    keep_worst(&mut c.own, &mut worst, &c.states, of_states);
    let (now, t2) = used(&worst);
    assert!(
        (now - hand / 10_000.0).abs() < 0.03 * now,
        "{now}, by hand {}",
        hand / 10_000.0
    );
    // Named, as its note says; nothing else kept another combination.
    let under = t2.under.clone().unwrap();
    assert!(under.contains("(S1)") && under.contains("(S2)"), "{under}");
    let note = format!("under {under} — the larger usage");
    assert!(
        (t2.notes.iter()).any(|n| n.contains(&note) && n.contains("kept")),
        "{:?}",
        t2.notes
    );
    for s in &worst[0].structures {
        let kept = (s.notes.iter()).any(|n| n.contains(" — the larger "));
        assert_eq!(s.under.is_some(), kept, "{}", s.structure);
    }
    // The loads shown are those of the usage.
    let kept = at(&c.own[0].loads, "T2", "W1").factored[1].abs();
    assert!((kept - hand).abs() < 0.03 * hand, "{kept}");
    assert!(c.own[0].parts.is_empty());
    // It is said that they are taken, and nothing of it left out.
    let note = crate::parameter_sets::loads_note(&line, false).unwrap();
    assert!(note.contains("a set of its own"), "{note}");
    assert!(!note.contains("NOT ON THE SAFE SIDE"), "{note}");
}

/// A combination is the solve itself: with S1 on route A alone and S2 on B
/// alone each is solved under its own set, and T2's loads are those the
/// combination gives from the two solves of the line with both on both routes —
/// in every kind of case, a wire broken in every span break by break.
#[test]
fn a_combination_is_the_line_solved_so() {
    let library = library();
    let mut line = two_sections();
    let t2 = &mut line.structures[1];
    let mut second = t2.wires[0].clone();
    (second.label, second.set) = ("W2".into(), Some(2));
    t2.wires.push(second);
    line.sections[1].points[0].set = 2;
    // S1 of two spans: with one broken the other still pulls.
    let mut before = line.structures[0].clone();
    before.id = "T0".into();
    before.position[0] = -300.0;
    before.wires[0].position[0] = -300.0;
    line.structures.push(before);
    let start = ohl_line::SectionPoint::new("T0", 1);
    line.sections[0].points.insert(0, start);
    line.validate().unwrap();
    let c = compute(&line, &library, &kinds(&line));
    let mut so = line.clone();
    so.structures[0].routes = vec!["A".into()];
    so.structures[3].routes = vec!["A".into()];
    so.structures[2].routes = vec!["B".into()];
    let direct = compute(&so, &library, &kinds(&line));
    assert!(direct.others.is_empty(), "each section has its one set");
    let mut compared = 0;
    for own in &direct.own {
        let words = "the line's parameters (S2) and route A's parameters (S1)";
        let words = [
            words,
            "route A's parameters (S1) and the line's parameters (S2)",
        ];
        let all: Vec<_> = c.states.at(&own.case.name, "T2").collect();
        let mixed = all.iter().find(|(w, _)| words.contains(w));
        let Some((_, mixed)) = mixed else {
            // (Still air and ice alone: the law of the oblique wind is all the
            // two sets differ in.)
            assert!(["calm", "ice"].contains(&own.case.name.as_str()), "{all:?}");
            continue;
        };
        let two = |a: &[AttachmentLoad], b: &[AttachmentLoad]| {
            let at = |l: &[AttachmentLoad]| sums(l.iter().filter(|l| l.structure == "T2"));
            let (a, b) = (at(a), at(b));
            assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
            for (key, x) in &a {
                for (x, y) in x.iter().zip(&b[key]) {
                    assert!((x - y).abs() < 1e-6 * x.abs().max(1.0), "{key:?}: {x} {y}");
                }
            }
        };
        two(&own.loads, &mixed.loads);
        assert_eq!(own.broken_each.len(), mixed.broken_each.len());
        for (a, b) in own.broken_each.iter().zip(&mixed.broken_each) {
            assert_eq!(a.span, b.span);
            two(&a.loads, &b.loads);
        }
        compared += 1 + own.broken_each.len();
    }
    // The oblique wind, a wire broken once, and in each of two spans.
    assert_eq!(compared, 5);
}

const HELD_WORDS: &str = ", its jumper held up";
/// The first example line with a jumper whose own load T3 carries.
const HELD: &str = "examples/synthetic-line/synthetic-line.ohl.json, its jumper held up";

/// The example lines, every structure on two routes, the second with a set of
/// its own (`jumpers` say how both solve their jumpers).
fn example_lines(jumpers: ohl_line::JumperLoads) -> Vec<(String, Line)> {
    let mut out = Vec::new();
    for file in [
        "examples/synthetic-line/synthetic-line.ohl.json",
        HELD,
        "examples/lightning/shielded-line.ohl.json",
        "examples/electrical/double-circuit.ohl.json",
    ] {
        let mut line = Line::load(&root().join(file.trim_end_matches(HELD_WORDS))).unwrap();
        if file == HELD {
            crate::tests::hold_the_jumper(&mut line, &library());
            line.jumpers[0].length = None;
            line.jumpers[0].sag = Some(0.8);
        }
        line.solver.jumper_loads = jumpers;
        let mut p = line.parameters();
        p.solver.wind.law = ohl_weather::ObliqueLaw::CrossFlow;
        p.defaults.insulator_stiffness *= 0.25;
        if line.routes.len() < 2 {
            let mut r = line.routes[0].clone();
            r.id = "second".into();
            line.routes.push(r);
        }
        line.routes[1].parameters = Some(p);
        let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        for s in &mut line.structures {
            s.routes = both.clone();
        }
        // Local factors at one structure.
        line.structures[1].local.wind_static = Some(1.3);
        out.push((file.to_owned(), line));
    }
    out
}

/// Of every kind: still, ice, wind, a wire broken in one span, in every span.
fn kinds(line: &Line) -> Vec<LoadCase> {
    let mut cases: Vec<LoadCase> = ["calm", "ice", "oblique"].map(of_weather).to_vec();
    cases[1].vertical = 1.3;
    cases[2].transverse = 1.4;
    for (name, span) in [
        ("broken once", BrokenSpan::One(1)),
        ("broken anywhere", BrokenSpan::Every),
    ] {
        cases.push(LoadCase {
            name: name.into(),
            longitudinal: 1.5,
            broken: Some(BrokenWire {
                section: line.sections[0].id.clone(),
                span,
                set: None,
                subconductors: None,
            }),
            ..LoadCase::from_weather("oblique")
        });
    }
    cases
}

type Sums = BTreeMap<(String, String), [f64; 16]>;

/// Every number of a load, summed by point.
fn sums<'a>(loads: impl IntoIterator<Item = &'a AttachmentLoad>) -> Sums {
    let mut out = Sums::new();
    for l in loads {
        let e = out
            .entry((l.structure.clone(), point_key(&l.point, l.lever)))
            .or_insert([0.0; 16]);
        let all = (l.force.iter().chain(&l.local).chain(&l.factored))
            .chain(&l.couple_factored)
            .chain(&l.pull_back)
            .chain(&l.pull_ahead);
        for (e, x) in e.iter_mut().zip(all) {
            *e += x;
        }
    }
    out
}

/// Adding up the parts gives the load as it is summed for the case, at every
/// structure where sections can be under different sets, on every example line,
/// for every kind of case and under each set; and each combination is, unit by
/// unit, the load of the solve its sections are of: at the points of one
/// section alone, that of the solve under its set.
#[test]
fn the_parts_add_up_to_the_load() {
    let shipped = library();
    // (The double circuit's earth wire is the example's own.)
    let electrical = ohl_cables::Library::load(&root().join("examples/electrical/wires.ohlw"));
    let electrical = electrical.unwrap();
    let (mut points, mut breaks, mut jumpers, mut mixed) = (0, 0, 0, 0);
    for how in [ohl_line::JumperLoads::Estimate, ohl_line::JumperLoads::Pull] {
        for (name, line) in example_lines(how) {
            let on = crate::each_set::structures(&line);
            assert!(on.len() >= 3, "{name}: {on:?}");
            let library = if name.contains("electrical") {
                &electrical
            } else {
                &shipped
            };
            let c = compute(&line, library, &kinds(&line));
            assert!(!c.others.is_empty(), "{name}");
            for case in c.own.iter().chain(c.others.iter().flat_map(|o| &o.2)) {
                assert!(!case.parts.is_empty(), "{name} {}", case.case.name);
                let spans: Vec<(Option<usize>, &[AttachmentLoad])> = if case.broken_each.is_empty()
                {
                    vec![(None, &case.loads)]
                } else {
                    (case.broken_each.iter())
                        .map(|b| (Some(b.span), &b.loads[..]))
                        .collect()
                };
                breaks += case.broken_each.len();
                for (span, loads) in spans {
                    let whole = sums(
                        (loads.iter()).filter(|l| on.contains(&l.structure) && !l.point.is_empty()),
                    );
                    let parts = case.parts.iter().filter(|p| p.span == span);
                    let apart = sums(parts.clone().flat_map(|p| &p.loads));
                    assert_eq!(
                        whole.keys().collect::<Vec<_>>(),
                        apart.keys().collect::<Vec<_>>(),
                        "{name} {}",
                        case.case.name
                    );
                    for (key, x) in &whole {
                        let size = x.iter().fold(1.0f64, |m, v| m.max(v.abs()));
                        for (a, b) in x.iter().zip(&apart[key]) {
                            assert!(
                                (a - b).abs() <= 1e-9 * size,
                                "{name} {} {key:?}: {x:?} against {:?}",
                                case.case.name,
                                apart[key]
                            );
                        }
                        points += 1;
                    }
                    jumpers += parts
                        .filter(|p| matches!(p.source, LoadSource::Jumpers(_)))
                        .count();
                }
            }
            // Each combination's load at a point is one of the solves'.
            for (n, state) in c.states.loads.iter().enumerate() {
                for l in state.loads.iter().filter(|l| l.sections.len() == 1) {
                    let of = state.case.of_set.as_deref().unwrap();
                    let solved = (std::iter::once(&c.own).chain(c.others.iter().map(|o| &o.2)))
                        .flatten()
                        .filter(|k| k.case.name == of)
                        .flat_map(|k| &k.loads)
                        .filter(|k| k.structure == l.structure && k.point == l.point);
                    let near = |k: &AttachmentLoad| {
                        (0..3).all(|i| {
                            (k.force[i] - l.force[i]).abs() < 1e-6 * k.force[i].abs().max(1.0)
                        })
                    };
                    assert!(
                        solved.clone().any(near),
                        "{name} combination {n} of {of}: {l:?} against {:?}",
                        solved.collect::<Vec<_>>()
                    );
                    mixed += 1;
                }
                // (More than are taken, on the double circuit.)
                let split = |(_, c): &(&str, CaseLoads)| {
                    !c.notes.iter().any(|n| n.contains("do not add up"))
                };
                assert!(c.states.cases().iter().all(split));
            }
        }
    }
    assert!(points > 500, "{points}");
    assert!(breaks > 20, "{breaks}");
    assert!(jumpers > 0, "{jumpers}");
    assert!(mixed > 200, "{mixed}");
    eprintln!("{points} points, {breaks} breaks, {jumpers} jumpers' parts, {mixed} mixed");
}

/// The loads sorted by structure once give the combinations to the bit that
/// each structure looking through all the loads gives: on the example lines
/// with shared structures, whole and broken wires, and with a wire missing.
#[test]
fn sorted_by_structure_or_read_whole_alike() {
    let shipped = library();
    let electrical = ohl_cables::Library::load(&root().join("examples/electrical/wires.ohlw"));
    let electrical = electrical.unwrap();
    let (mut combinations, mut missing) = (0, 0);
    for (name, line) in example_lines(ohl_line::JumperLoads::Pull) {
        let library = if name.contains("electrical") {
            &electrical
        } else {
            &shipped
        };
        let c = compute(&line, library, &kinds(&line));
        // As solved, then without the last section in the base and in a run.
        for lost in [false, true] {
            let without = |loads: &[CaseLoads]| -> Vec<CaseLoads> {
                let mut loads = loads.to_vec();
                for l in loads.iter_mut().filter(|_| lost) {
                    let s = line.sections.last().unwrap();
                    for p in &s.points {
                        l.missing.push(crate::MissingWire {
                            structure: p.structure.clone(),
                            kind: crate::WireKind::Section,
                            id: s.id.clone(),
                            reason: "a test".into(),
                        });
                    }
                }
                loads
            };
            let base = without(&c.own);
            let others: Vec<Vec<CaseLoads>> = c.others.iter().map(|o| without(&o.2)).collect();
            let runs: Vec<Run> = (c.others.iter().zip(&others))
                .map(|((words, at, _), loads)| Run {
                    words,
                    at,
                    loads: loads.iter().collect(),
                })
                .collect();
            let base: Vec<&CaseLoads> = base.iter().collect();
            let [a, b] = [true, false]
                .map(|sorted| crate::each_set::states_read(&line, &base, &runs, sorted));
            // (A number's shortest text is its own: the same text, the same
            // bits.)
            assert_eq!(format!("{a:?}"), format!("{b:?}"), "{name}, lost {lost}");
            assert_eq!(a.loads, b.loads, "{name}, lost {lost}");
            combinations += a.loads.len();
            missing += a.loads.iter().map(|l| l.missing.len()).sum::<usize>();
        }
    }
    assert!(combinations > 20 && missing > 0, "{combinations} {missing}");
}

/// The usual line, one set: nothing kept by section and nothing to combine,
/// and the loads to the bit those of the same line with a second set beside
/// them that its sections do not take first.
#[test]
fn a_line_of_one_set_is_as_before() {
    let library = library();
    let line = Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
    assert!(crate::each_set::structures(&line).is_empty());
    assert!(crate::each_set::notes(&line, &|_| true, false).is_empty());
    let one = compute(&line, &library, &kinds(&line));
    assert!(one.others.is_empty() && one.states.loads.is_empty());
    assert!(one.own.iter().all(|c| c.parts.is_empty()));
    let mut two = line.clone();
    let both: Vec<String> = two.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut two.structures {
        s.routes = both.clone();
    }
    let single = compute(&two, &library, &kinds(&two));
    let mut p = two.parameters();
    p.solver.wind.law = ohl_weather::ObliqueLaw::CrossFlow;
    two.routes[1].parameters = Some(p);
    let sets = two.parameter_sets();
    assert!((0..two.sections.len()).any(|k| sets.governing(k) == 0));
    let apart = compute(&two, &library, &kinds(&two));
    for (a, b) in single.own.iter().zip(&apart.own) {
        assert_eq!(a.loads, b.loads);
        assert_eq!(a.broken_each, b.broken_each);
        assert!(!b.parts.is_empty());
    }
}

/// `n` sections side by side over one 200 m span and the next, every structure
/// on two routes of different sets.
fn side_by_side(n: u32) -> Line {
    let mut line = two_sections();
    for s in &mut line.structures {
        let first = s.wires[0].clone();
        s.wires = (1..=n)
            .map(|k| {
                let mut w = first.clone();
                w.label = format!("W{k}");
                w.set = Some(k);
                w.position[1] = f64::from(k) * 4.0;
                w
            })
            .collect();
    }
    let first = line.sections[0].clone();
    line.sections = (1..=n)
        .map(|k| {
            let mut s = first.clone();
            s.id = format!("S{k}");
            for p in &mut s.points {
                p.set = k;
            }
            s
        })
        .collect();
    line.validate().unwrap();
    line
}

/// Six sections of two sets make 64 combinations: all taken. Seven make 128:
/// 64 with those solved, the number said at the structure and in the case.
#[test]
fn as_many_combinations_as_the_limit_and_the_number_said() {
    let library = library();
    let all = compute(&side_by_side(6), &library, &[oblique()]);
    assert_eq!(all.states.at("oblique", "T2").count(), MAX_STATES - 2);
    assert_eq!(all.states.more("oblique", "T2"), None);
    assert!(all.states.left_out("oblique", "T2").is_empty());

    let line = side_by_side(7);
    let mut more = compute(&line, &library, &[oblique()]);
    assert_eq!(more.states.at("oblique", "T2").count(), MAX_STATES - 2);
    assert_eq!(more.states.more("oblique", "T2"), Some(128));
    let said = more.states.left_out("oblique", "T2");
    assert!(
        said.len() == 1 && said[0].contains("NOT ALL CHECKED") && said[0].contains("128"),
        "{said:?}"
    );
    let types = ohl_structures::StructureLibrary::default();
    let usage = |loads: &[CaseLoads]| capacity::usage(&line, &types, &library, &weather(), loads);
    let (mut worst, of_states) = (usage(&more.own), usage(&more.states.loads));
    keep_worst(&mut more.own, &mut worst, &more.states, of_states);
    assert!((more.own[0].notes.iter()).any(|n| n.starts_with("T2: NOT ALL CHECKED")));
    // Each combination once, and none of those solved.
    let own = &more.own[0];
    let names: BTreeSet<&str> = more.states.at("oblique", "T2").map(|s| s.0).collect();
    assert_eq!(names.len(), MAX_STATES - 2);
    assert!(own.parts.is_empty());
}

#[test]
fn every_combination_once() {
    let all: Vec<_> = crate::each_set::combinations(&[2, 1, 3]).collect();
    assert_eq!(all.len(), 6);
    assert_eq!(all[0], [0, 0, 0]);
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), 6);
    assert_eq!(crate::each_set::combinations(&[]).count(), 1);
    assert_eq!(crate::each_set::combinations(&[2, 0]).count(), 0);
    // (Not all of them made to take the first few.)
    assert_eq!(crate::each_set::combinations(&[9; 40]).take(3).count(), 3);
}

/// What cannot be taken apart stays under one set at a time, said with what
/// is left out, why it can be unsafe and what makes it safe: two sections
/// joined by a spacer or by a jumper that pulls on them, and calculation
/// levels 3 and 4. A jumper whose load the wires only estimate does not join
/// them.
#[test]
fn sections_solved_together_stay_together() {
    let library = library();
    let marked = |line: &Line, flexible: bool| {
        let n = crate::each_set::notes(line, &|_| true, flexible);
        let n: Vec<String> = (n.into_iter())
            .filter(|n| n.contains("NOT ON THE SAFE SIDE"))
            .collect();
        for n in &n {
            for words in ["left out", "unsafe", "what makes it safe"] {
                assert!(n.contains(words), "{n}");
            }
        }
        n
    };
    // Apart: nothing left out; at levels 3 and 4 all of it.
    let line = side_by_side(2);
    assert_eq!(marked(&line, false), Vec::<String>::new());
    let flexible = marked(&line, true);
    assert!(
        flexible.len() == 1 && flexible[0].contains("calculation levels 3 and 4"),
        "{flexible:?}"
    );

    // A spacer between them.
    let clamp: ohl_line::LineObject = toml::from_str("kind = \"clamp\"\nweight = 50.0\n").unwrap();
    let mut joined = side_by_side(2);
    for s in &mut joined.sections {
        s.span_points = vec![ohl_line::SpanPoint {
            label: "P".into(),
            at: ohl_line::SpanPlace::Fraction(0.5),
            object: Some(clamp.clone()),
            ..Default::default()
        }];
    }
    let end = |section: &str| ohl_line::SpanPointRef {
        section: section.into(),
        point: "P".into(),
    };
    joined.spacers = vec![ohl_line::Spacer {
        id: "X".into(),
        a: end("S1"),
        b: end("S2"),
        weight: 100.0,
        ..Default::default()
    }];
    joined.validate().unwrap();
    let said = marked(&joined, false);
    assert!(said.len() == 1 && said[0].contains("a spacer"), "{said:?}");
    let c = compute(&joined, &library, &[oblique()]);
    assert!(!c.others.is_empty());
    assert_eq!(c.states.loads.len(), 0);

    // One wire point, hanging on a string: the two swing together. (Fixed to
    // the structure it does not move: taken apart, by hand above.)
    let text = std::fs::read_to_string(two_sections_file()).unwrap();
    let wire = "\"wires\": [{\"label\": \"W1\", \"position\": [300,";
    assert_eq!(text.matches(wire).count(), 1);
    let on_string = format!(
        "\"points\": [{{\"label\": \"A1\", \"position\": [300, 0, 30]}}],\n\
         \"strings\": [{{\"label\": \"P1\", \"top\": \"A1\", \"wire\": \"W1\", \"length\": 3.0,\
         \"weight\": 800.0, \"stiffness\": 5e7}}],\n{wire}"
    );
    let hung = Line::from_json(&text.replace(wire, &on_string)).unwrap();
    hung.validate().unwrap();
    let said = marked(&hung, false);
    assert!(said.len() == 1 && said[0].contains("(T2)"), "{said:?}");
    assert_eq!(compute(&hung, &library, &[oblique()]).states.loads.len(), 0);

    // The example's jumper at T3: it joins S1 and S3 only when it pulls.
    let [estimate, pull] = [ohl_line::JumperLoads::Estimate, ohl_line::JumperLoads::Pull]
        .map(|how| example_lines(how).remove(0).1);
    assert_eq!(marked(&estimate, false), Vec::<String>::new());
    let said = marked(&pull, false);
    assert!(said.len() == 1 && said[0].contains("(T3)"), "{said:?}");
    let count = |line: &Line| {
        let c = compute(line, &library, &[oblique()]);
        c.states.at("oblique", "T3").count()
    };
    // Three sections of two sets: 8 with 2 solved; two of them as one: 4.
    assert_eq!((count(&estimate), count(&pull)), (6, 2));
    // Held up by a string of T3's: its load there depends on both.
    let held = example_lines(ohl_line::JumperLoads::Estimate).remove(1).1;
    let said = marked(&held, false);
    assert!(said.len() == 1 && said[0].contains("(T3)"), "{said:?}");
    assert_eq!(count(&held), 2);
}
