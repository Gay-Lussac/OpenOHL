// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure loads report on the synthetic example and on an invented
//! line of two sections under two parameter sets.

use ohl_loads::{LoadCase, LoadCases, capacity, each_set, parameter_sets};
use ohl_weather::WeatherCase;

use super::*;
use crate::tests::{example, root};

type Computed = (Vec<CaseLoads>, Vec<CaseUsage>);

fn usage_of(
    line: &Line,
    library: &ohl_cables::Library,
    weather: &[WeatherCase],
    loads: &[CaseLoads],
) -> Vec<CaseUsage> {
    capacity::usage(
        line,
        &ohl_structures::StructureLibrary::default(),
        library,
        weather,
        loads,
    )
}

fn loads_of(
    line: &Line,
    library: &ohl_cables::Library,
    weather: &[WeatherCase],
    cases: &[LoadCase],
) -> Computed {
    let budget = ohl_loads::default_budget();
    let loads = ohl_loads::structure_loads(line, library, weather, cases, &budget).unwrap();
    let usage = usage_of(line, library, weather, &loads);
    (loads, usage)
}

fn inputs<'a>(line: &'a Line, c: &'a Computed) -> Inputs<'a> {
    Inputs {
        line,
        loads: Last::Run {
            result: Loads {
                cases: &c.0,
                usage: &c.1,
                failed: &[],
                notes: &[],
            },
            stale: None,
        },
        structures: None,
        source: "Checks › Structure loads",
        run_here: false,
        page_each: false,
    }
}

/// The example with its own load cases, no structure group.
fn synthetic() -> (Line, Computed) {
    let (mut line, library, weather) = example();
    line.structure_groups.clear();
    let cases = LoadCases::load(&root().join("examples/synthetic-line/load-cases.ohllc")).unwrap();
    let c = loads_of(&line, &library, &weather, &cases.cases);
    (line, c)
}

/// Every load of the run once, its numbers those of the run's own file
/// ([`ohl_loads::to_csv`], N) in kN; a drawing per structure and case, its
/// body once per structure; the layer a point per load.
#[test]
fn the_numbers_are_the_runs_own() {
    let (line, c) = synthetic();
    let inp = inputs(&line, &c);
    let r = report(&inp, "Example", "2026-12-25");
    let col = |n: &str| {
        (r.table.columns.iter().position(|c| c.name == n)).unwrap_or_else(|| panic!("no {n}"))
    };
    let own = ohl_loads::to_csv(&c.0);
    // (No comma in a name of the example.)
    let mut own: Vec<Vec<&str>> = own
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    assert_eq!(r.table.rows.len(), own.len());
    assert!(own.len() > 20);
    for (cells, flag) in &r.table.rows {
        assert!(!flag.is_set());
        let close = |name: &str, newton: &str| {
            let (a, b): (f64, f64) = (
                cells[col(name)].parse().unwrap(),
                newton.parse::<f64>().unwrap() / 1000.0,
            );
            (a - b).abs() < 0.0051
        };
        let k = own
            .iter()
            .position(|o| {
                o[0] == cells[col("Load case")]
                    && o[1] == cells[col("Structure")]
                    && o[3] == cells[col("Point")]
                    && close("Transverse (kN)", o[8])
                    && close("Longitudinal (kN)", o[9])
                    && close("Vertical (kN)", o[10])
                    && close("Transverse, factored (kN)", o[11])
                    && close("Longitudinal, factored (kN)", o[12])
                    && close("Vertical, factored (kN)", o[13])
            })
            .unwrap_or_else(|| panic!("{cells:?}"));
        own.swap_remove(k);
    }
    assert!(own.is_empty());

    let html = r.document.html();
    let with: usize = by_structure(&inp).iter().map(|s| s.cases.len()).sum();
    assert_eq!(html.matches("<svg ").count(), with);
    let bodies = html.matches("<path id=\"body-").count();
    assert_eq!(bodies, by_structure(&inp).len());
    assert_eq!(html.matches("<use href=\"#body-").count(), with - bodies);
    assert!(!html.contains("http"), "no address outside the page");
    assert_eq!(
        r.layers.as_ref().unwrap().get()[0].layer.features.len(),
        r.table.rows.len()
    );
    // One set, one solve per case: no such column, no such table.
    assert!(!r.table.columns.iter().any(|c| c.name == "Parameters"));
    assert!(r.others.iter().all(|o| o.0 != "each solve"));
}

/// A load case with wind and a structure whose type gives no wind areas: its
/// body's wind is not among the loads, said; with it, not.
#[test]
fn a_wind_left_out_is_said() {
    let (line, mut c) = synthetic();
    let said = |c: &Computed| {
        let r = report(&inputs(&line, c), "Example", "2026-12-25");
        r.not_safe.join("\n")
    };
    let words = "no wind on the structure's own body among the loads of ";
    assert!(
        said(&c).contains(&format!("{words}T1, T2, T3")),
        "{}",
        said(&c)
    );
    for x in &mut c.0 {
        let mut wind = x.loads[0].clone();
        assert_eq!(wind.structure, "T1");
        wind.point.clear();
        wind.label = "wind on the structure (0–10 m)".into();
        x.loads.insert(0, wind);
    }
    assert!(said(&c).contains(&format!("{words}T2, T3")));
    c.0.retain(|x| x.structure_wind.pressure == 0.0);
    assert!(!c.0.is_empty() && !said(&c).contains(words));
}

/// The moment of a load acting away from its point is that of the run's own
/// file.
#[test]
fn the_moment_of_a_lever_is_the_runs_own() {
    let (line, mut c) = synthetic();
    c.0.truncate(1);
    c.0[0].loads.truncate(1);
    let l = &mut c.0[0].loads[0];
    l.lever = [0.3, 0.1, 2.0];
    l.couple_factored = [100.0, -200.0, 50.0];
    let own = ohl_loads::to_csv(&c.0);
    let own: Vec<f64> = own
        .lines()
        .nth(1)
        .unwrap()
        .split(',')
        .skip(15)
        .map(|v| v.parse().unwrap())
        .collect();
    assert_eq!(own.len(), 3);
    let r = report(&inputs(&line, &c), "Example", "2026-12-25");
    for (axis, own) in ["transverse", "longitudinal", "vertical"].iter().zip(own) {
        let name = format!("Moment about {axis}, factored (kNm)");
        let k = r.table.columns.iter().position(|c| c.name == name).unwrap();
        let v: f64 = r.table.rows[0].0[k].parse().unwrap();
        assert!((v - own / 1000.0).abs() < 0.0051, "{axis}: {v} {own}");
    }
}

/// The largest of a structure are the largest of its rows.
#[test]
fn the_largest_are_those_of_the_rows() {
    let (line, c) = synthetic();
    let found = by_structure(&inputs(&line, &c));
    let t = largest_table(&found);
    assert_eq!(t.rows.len(), found.len());
    for (s, (cells, _)) in found.iter().zip(&t.rows) {
        let all: Vec<&AttachmentLoad> = s
            .cases
            .iter()
            .flat_map(|c| c.loads.iter().copied())
            .collect();
        let most = |k: usize| all.iter().map(|l| l.factored[k].abs()).fold(0.0, f64::max);
        for (k, cell) in [(0, 5), (1, 7)] {
            let v: f64 = cells[cell].parse().unwrap();
            assert!((v.abs() - most(k) / 1000.0).abs() < 0.0051, "{cells:?}");
        }
        let down = all.iter().map(|l| l.factored[2]).fold(0.0, f64::max);
        assert!((cells[9].parse::<f64>().unwrap() - down / 1000.0).abs() < 0.0051);
    }
}

/// The arrows point as the loads act: 10 kN to the right and 20 kN down is
/// drawn right and down in the view along the line, twice as far down; 5 kN
/// ahead to the right in the view from the right of the line.
#[test]
fn the_arrows_point_as_the_loads_act() {
    let (line, mut c) = synthetic();
    c.0.truncate(1);
    let mut l = c.0[0].loads[0].clone();
    l.factored = [10_000.0, 5_000.0, 20_000.0];
    let id = l.structure.clone();
    c.0[0].loads = vec![l];
    let found = by_structure(&inputs(&line, &c));
    let s = found.iter().find(|s| s.structure.id == id).unwrap();
    let d = Drawing::of(s);
    let load = s.cases[0].loads[0];
    let p = local(s.structure, load.at);
    let of = |k: usize| {
        let (a, b) = (d.px(k, [p[k], p[2]]), d.px(k, tip(p, load, k, d.per_n)));
        [b[0] - a[0], b[1] - a[1]]
    };
    let [front, side] = [of(0), of(1)];
    assert!(front[0] > 5.0 && (front[1] - 2.0 * front[0]).abs() < 1e-6);
    assert!((side[0] - 0.5 * front[0]).abs() < 1e-6 && (side[1] - front[1]).abs() < 1e-6);
    // Within the drawing, and its scale is a round one.
    let svg = d.svg(s.structure, &s.cases[0], true);
    assert!(svg.contains(">20 kN</text>"), "{svg}");
    // A second load ending at the same place: one label with both numbers.
    let mut two = c.0[0].loads[0].clone();
    two.label = "beside".into();
    c.0[0].loads.push(two);
    let found = by_structure(&inputs(&line, &c));
    let s = found.iter().find(|s| s.structure.id == id).unwrap();
    let svg = Drawing::of(s).svg(s.structure, &s.cases[0], true);
    assert_eq!(svg.matches(">1, 2</text>").count(), 2, "{svg}");
}

/// Two sections under two sets: the combination kept is named at the
/// structure's load case, in the table and in the layer; what it leaves out
/// is said with the result.
#[test]
fn the_combination_kept_is_named() {
    let file = root().join("crates/ohl-loads/tests/data/two-sections-two-sets.ohl.json");
    let line = Line::load(&file).unwrap();
    let library = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"oblique\"\ntemperature = \"15 °C\"\nwind_pressure = \"1000 Pa\"\n\
         wind_direction = 45\n",
    )
    .unwrap()
    .cases;
    let cases = [LoadCase {
        name: "oblique".into(),
        ..LoadCase::from_weather("oblique")
    }];
    let (mut loads, mut usage) = loads_of(&line, &library, &weather, &cases);
    let others: Vec<_> = (parameter_sets::load_variants(&line).into_iter())
        .map(|(words, l, at)| (words, at, loads_of(&l, &library, &weather, &cases)))
        .collect();
    let runs: Vec<each_set::Run> = (others.iter())
        .map(|(words, at, c)| each_set::Run {
            words,
            at,
            loads: c.0.iter().collect(),
        })
        .collect();
    let states = each_set::states(&line, &loads.iter().collect::<Vec<_>>(), &runs);
    let of_states = usage_of(&line, &library, &weather, &states.loads);
    let words: Vec<String> = (states.at("oblique", "T2"))
        .map(|(words, _)| words.to_owned())
        .collect();
    for (words, at, (l, u)) in others {
        parameter_sets::keep_worst(&mut loads, &mut usage, &l, u, &at, &words);
    }
    each_set::keep_worst(&mut loads, &mut usage, &states, of_states);

    let c = (loads, usage);
    let r = report(&inputs(&line, &c), "Two", "2026-12-25");
    let col = |n: &str| r.table.columns.iter().position(|c| c.name == n).unwrap();
    let of = |id: &str| {
        let row = r.table.rows.iter().find(|r| r.0[0] == id).unwrap();
        row.0[col("Parameters")].clone()
    };
    assert!(words.contains(&of("T2")), "{} of {words:?}", of("T2"));
    let html = r.document.html();
    assert!(
        html.contains("Parameters per route: "),
        "the run's own words"
    );
    let layer = &r.layers.as_ref().unwrap().get()[0].layer;
    let cell = layer.columns.iter().position(|c| c.0 == "under").unwrap();
    assert!((layer.features.iter()).any(|f| f.1[cell] == of("T2").as_str().into()));
    // T2's type gives nothing to compare the loads with: the other
    // combination's larger component is said with the result.
    let noted: Vec<&String> = (c.1[0].structures.iter())
        .filter(|s| s.structure == "T2")
        .flat_map(|s| &s.notes)
        .filter(|n| n.starts_with("NOT ON THE SAFE SIDE: with"))
        .collect();
    for n in &noted {
        assert!(r.not_safe.iter().any(|x| x.starts_with(n.as_str())), "{n}");
    }
}

/// Not run, not finished, out of date, a case not computed, a wire not
/// solved, a structure without loads: said first, before any table; never
/// judged in full.
#[test]
fn what_was_not_computed_is_said_first() {
    let (line, mut c) = synthetic();
    let source = "Checks › Structure loads";
    for (loads, words) in [
        (Last::None, "not computed"),
        (Last::Failed("no weather case".into()), "no weather case"),
    ] {
        let inp = Inputs {
            loads,
            source,
            ..inputs(&line, &c)
        };
        let r = report(&inp, "Example", "2026-12-25");
        assert!(r.not_safe[0].starts_with("NOT CHECKED") && r.not_safe[0].contains(words));
        assert_eq!(r.document.judgement(), Judgement::NotAllChecked);
        assert!(r.table.rows.is_empty());
    }
    let missing = c.0[0].loads[0].structure.clone();
    let gone = c.0[0].loads.last().unwrap().structure.clone();
    assert_ne!(missing, gone);
    c.0[0].missing.push(ohl_loads::MissingWire {
        structure: missing.clone(),
        kind: ohl_loads::WireKind::Section,
        id: "S9".into(),
        reason: "no solution".into(),
    });
    for x in &mut c.0 {
        x.loads.retain(|l| l.structure != gone);
    }
    let failed = [(
        "storm".to_owned(),
        "no weather case".to_owned(),
        vec![gone.clone()],
    )];
    let mut inp = inputs(&line, &c);
    inp.loads = Last::Run {
        result: Loads {
            cases: &c.0,
            usage: &c.1,
            failed: &failed,
            notes: &[],
        },
        stale: Some("the line".into()),
    };
    let r = report(&inp, "Example", "2026-12-25");
    let said = r.not_safe.join("\n");
    for words in [
        "out of date, the line changed",
        "load case storm, not computed: no weather case",
        &format!("{missing} in {} (S9 not solved)", c.0[0].case.name),
        &format!("1 structure(s) without loads: {gone}"),
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    assert_eq!(r.document.judgement(), Judgement::NotAllChecked);
    let html = r.document.html();
    assert!(html.find("class=\"notsafe\">NOT CHECKED").unwrap() < html.find("<table").unwrap());
    let flagged: Vec<&Vec<String>> = (r.table.rows.iter())
        .filter(|r| r.1 == Flag::NotChecked)
        .map(|r| &r.0)
        .collect();
    assert!(!flagged.is_empty());
    assert!(
        flagged
            .iter()
            .all(|r| r[0] == missing && r[1] == c.0[0].case.name)
    );
    // Only the structures asked: the others are not missed.
    let one = BTreeSet::from([missing.clone()]);
    inp.structures = Some(&one);
    let r = report(&inp, "Example", "2026-12-25");
    assert!(r.table.rows.iter().all(|r| r.0[0] == missing));
    assert!(!r.not_safe.join("\n").contains("without loads"));
}

/// A wire broken in every span: the loads are the largest over the breaks,
/// said NOT ON THE SAFE SIDE as one load; the table of each solve holds every
/// break, and per component its largest is the one given.
#[test]
fn an_envelope_is_said_and_each_solve_listed() {
    let (mut line, library, weather) = example();
    line.structure_groups.clear();
    let section = &line.sections[0].id;
    let cases = LoadCases::parse(&format!(
        "format = \"ohl-load-cases\"\nversion = 3\n[[case]]\nname = \"broken\"\n\
         weather = \"everyday\"\n[case.broken]\nsection = \"{section}\"\nspan = \"every\"\n"
    ))
    .unwrap();
    let c = loads_of(&line, &library, &weather, &cases.cases);
    let breaks = c.0[0].broken_each.len();
    assert!(breaks > 1);
    let r = report(&inputs(&line, &c), "Example", "2026-12-25");
    assert!(
        r.not_safe
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE as one load"))
    );
    let each = &r.others.iter().find(|o| o.0 == "each solve").unwrap().1;
    let each = each.held().unwrap();
    let single: usize = c.0[0].broken_each.iter().map(|b| b.loads.len()).sum();
    assert_eq!(each.rows.len(), single);
    let col = |t: &Table, n: &str| t.columns.iter().position(|c| c.name == n).unwrap();
    let (name, l) = ("Longitudinal, factored (kN)", c.0[0].loads[0].clone());
    let of = |t: &Table| -> f64 {
        (t.rows.iter())
            .filter(|r| r.0[0] == l.structure && r.0[col(t, "Point")] == l.label)
            .map(|r| r.0[col(t, name)].parse::<f64>().unwrap().abs())
            .fold(0.0, f64::max)
    };
    assert!((of(each) - of(&r.table)).abs() < 0.0051);
}

/// At calculation level 3 the breaks of a structure whose loads are under another
/// route's parameters are listed as every other's; where the run does not hold
/// them (that set at another level) it is said, NOT ALL CHECKED.
#[test]
fn each_solve_of_another_set_is_listed() {
    let (mut line, library, weather) = example();
    line.structure_groups.clear();
    let section = &line.sections[0].id;
    let cases = LoadCases::parse(&format!(
        "format = \"ohl-load-cases\"\nversion = 3\n[[case]]\nname = \"broken\"\n\
         weather = \"everyday\"\n[case.broken]\nsection = \"{section}\"\nspan = \"every\"\n"
    ))
    .unwrap();
    let mut c = loads_of(&line, &library, &weather, &cases.cases);
    let each = c.0[0].broken_each.clone();
    c.0[0].level = Some(ohl_loads::FlexibleLoads {
        level: 3,
        rigid: Vec::new(),
        flexible: Vec::new(),
        rigid_each: each.clone(),
        flexible_each: each,
        moves: Vec::new(),
        rigid_structures: Vec::new(),
        passes: 1,
        elapsed: Default::default(),
        failed: None,
        full_failed: Vec::new(),
    });
    let id = line.sections[0].points[1].structure.clone();
    let of = c.1[0].structures.iter_mut().find(|s| s.structure == id);
    of.unwrap().under = Some("route B's parameters".into());
    let solves = |c: &(Vec<CaseLoads>, Vec<CaseUsage>)| {
        let r = report(&inputs(&line, c), "Example", "2026-12-28");
        let each = &r.others.iter().find(|o| o.0 == "each solve").unwrap().1;
        let rows = each
            .held()
            .unwrap()
            .rows
            .iter()
            .filter(|r| r.0[0] == id)
            .count();
        let said = |n: &String| n.starts_with("NOT ALL CHECKED") && n.contains("each solve");
        (rows, r.not_safe.iter().any(said))
    };
    let level = c.0[0].level.as_ref().unwrap();
    let held: usize = (level.rigid_each.iter().chain(&level.flexible_each))
        .map(|b| b.loads.iter().filter(|l| l.structure == id).count())
        .sum();
    assert!(held > 0);
    assert_eq!(solves(&c), (held, false));
    let level = c.0[0].level.as_mut().unwrap();
    for b in level.rigid_each.iter_mut().chain(&mut level.flexible_each) {
        b.loads.retain(|l| l.structure != id);
    }
    assert_eq!(solves(&c), (0, true));
}

/// More load cases than drawings: every structure's with its largest load
/// first, said; the tables whole.
#[test]
fn the_drawings_are_limited_and_said() {
    let (line, c) = synthetic();
    let inp = inputs(&line, &c);
    let found = by_structure(&inp);
    let r = made(&inp, "Example", "2026-12-25", found.len());
    assert_eq!(r.document.html().matches("<svg ").count(), found.len());
    assert!(
        r.notes
            .iter()
            .any(|n| n.starts_with(&format!("Drawings for {} of", found.len())))
    );
    for (i, k) in drawn(&found, found.len()) {
        let most = |k: usize| {
            found[i].cases[k]
                .loads
                .iter()
                .map(|l| size(l))
                .fold(0.0, f64::max)
        };
        assert!((0..found[i].cases.len()).all(|j| most(j) <= most(k)));
    }
}
