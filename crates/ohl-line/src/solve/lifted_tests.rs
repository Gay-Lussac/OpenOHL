// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of suspension strings the wire lifts (decision 2026-12-17). Every
//! balance is checked outside the solver ([`check_balance`]).

use super::*;
use ohl_core::units::{Length, Stress, Temperature};

/// An invented section: `steep` (3 spans, M2 standing 32 m below M3: from
/// 12 °C up the passes jumped) or `flat` (8 spans: at −20 °C and colder).
fn invented(name: &str) -> (Line, ohl_cables::Library) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("tests/data");
    let mut line = Line::load(&data.join(format!("lifted-string-{name}.ohl.json"))).unwrap();
    let insulators =
        ohl_structures::InsulatorLibrary::load_dir(&root.join("../../libraries/insulators"))
            .unwrap();
    line = line
        .resolve(&ohl_structures::StructureLibrary::default(), &insulators)
        .unwrap();
    let cables = ohl_cables::Library::load(&data.join("lifted-string.ohlw")).unwrap();
    (line, cables)
}

fn still(celsius: f64) -> WeatherCase {
    WeatherCase::still(&format!("{celsius} C"), Temperature::from_celsius(celsius))
}

/// What the program solves in `case`, the section's reference as rolled
/// and its layout.
fn solved(line: &Line, lib: &ohl_cables::Library, case: &WeatherCase) -> SectionShape {
    solve_line(line, lib, case).remove(0).unwrap()
}

/// Wire of `length` (unstressed, as cut at the case's temperature) laid
/// from `from` with the pull `force` there, by integrating its equilibrium
/// \\( dT/ds = -q \\), \\( dr/ds = (1 + |T|/EA)\,T/|T| \\) (Runge–Kutta, 4000
/// steps): where it ends and the tension there.
fn laid(
    from: Vector3<f64>,
    force: Vector3<f64>,
    q: Vector3<f64>,
    ea: f64,
    length: f64,
) -> (Vector3<f64>, Vector3<f64>) {
    let steps = 4000;
    let ds = length / f64::from(steps);
    let way = |t: Vector3<f64>| t / t.norm() * (1.0 + t.norm() / ea);
    let (mut r, mut t) = (from, force);
    for _ in 0..steps {
        let (a, b, c) = (way(t), way(t - q * (ds / 2.0)), way(t - q * ds));
        r += (a + b * 4.0 + c) * (ds / 6.0);
        t -= q * ds;
    }
    (r, t)
}

/// Checks a section solved in the blocks, one wire per phase, still air, no
/// objects on it, against the equations of its balance, with nothing of the
/// solver's: every span's wire, laid from its back clamp with the pull
/// reported there, reaches the clamp ahead with the pull reported there
/// (reversed); at every suspension clamp the wires' pulls, half the
/// string's weight, the counterweight and the string's pull along itself
/// add up to nothing, the string no longer than it is; the wire's tension is
/// equal on both sides; and the spans' lengths add up to `total`.
fn check_balance(line: &Line, cable: &Cable, shape: &SectionShape, lengths: &[f64], total: f64) {
    let ea = cable.axial_stiffness().si();
    assert!(
        (lengths.iter().sum::<f64>() - total).abs() < 1e-8,
        "{} {total}",
        lengths.iter().sum::<f64>()
    );
    let section = &line.sections[0];
    // The wire's weight per metre as cut at the case's temperature: the
    // section's whole weight is kept.
    for (s, span) in shape.spans.iter().enumerate() {
        let q = Vector3::new(0.0, 0.0, -cable.weight().si());
        let (end, pull) = laid(v(shape.clamps[s]), v(span.end_pulls[0]), q, ea, lengths[s]);
        let gap = (end - v(shape.clamps[s + 1])).norm();
        assert!(gap < 2e-5, "span {s}: the wire ends {gap} m off");
        let off = (pull + v(span.end_pulls[1])).norm();
        assert!(off < 1e-2, "span {s}: {off} N");
    }
    for k in 1..shape.clamps.len() - 1 {
        let string = &shape.strings[k][0];
        let structure = line.structure(&section.points[k].structure).unwrap();
        let weight = structure.strings[0].weight;
        let (back, ahead) = (
            v(shape.spans[k - 1].end_pulls[1]),
            v(shape.spans[k].end_pulls[0]),
        );
        let along = v(string.bottom) - v(string.top);
        let hanging = structure.wire_at_set(section.points[k].set).unwrap().weight;
        let left = back + ahead
            - Vector3::new(0.0, 0.0, weight / 2.0 + hanging)
            - along / along.norm() * string.force;
        assert!(left.norm() < 1e-2, "clamp {k}: {} N left", left.norm());
        assert!(string.force >= 0.0 && along.norm() <= string_length(structure) + 1e-3);
        assert!(
            (back.norm() - ahead.norm()).abs() < 1e-2,
            "clamp {k}: tensions {} and {}",
            back.norm(),
            ahead.norm()
        );
    }
}

fn string_length(s: &crate::Structure) -> f64 {
    s.string_length(&s.strings[0]).unwrap()
}

/// Solves the line's section in still air at `celsius` and checks its
/// balance; the shape and the reference it rolled to.
fn balanced_at(line: &Line, lib: &ohl_cables::Library, celsius: f64) -> SectionShape {
    let case = still(celsius);
    let shape = solved(line, lib, &case);
    let section = &line.sections[0];
    let budget = default_fe_budget();
    let cable = &*strung_cable(section, lib.get(&section.cable).unwrap()).unwrap();
    let prepared = memo::prepared(line, section, cable, &budget).unwrap();
    let mut reference = prepared.reference.clone();
    reference.loads_per = line.solver.loads_per;
    reference.blocks = line.solver.blocks;
    let r = rolled(
        section,
        &prepared.layout,
        &reference,
        cable,
        Cases::one(&case),
        &budget,
    )
    .unwrap();
    // As cut at the case's temperature; the cable's weight per metre there.
    let thermal = (cable.thermal_expansion() * (celsius - reference.temperature)).exp();
    let lengths: Vec<f64> = r.lengths.iter().map(|l| l * thermal).collect();
    let total = reference.lengths.iter().sum::<f64>() * thermal;
    let lighter = cable.with_mass_at(
        Temperature::from_celsius(reference.temperature),
        1.0 / thermal,
    );
    check_balance(line, &lighter, &shape, &lengths, total);
    shape
}

/// The height of section point `k`'s clamp above its string's top, m.
fn height(shape: &SectionShape, k: usize) -> f64 {
    shape.clamps[k][2] - shape.strings[k][0].top[2]
}

/// Both invented sections solve at every temperature (before: the steep one
/// not from 12 °C up, the flat one not at −20 °C and colder), in balance,
/// the string's place changing steadily with the temperature.
#[test]
fn a_lifted_string_is_solved_in_balance_at_every_temperature() {
    for (name, k, temperatures) in [
        ("steep", 1, [-30.0, 5.0, 10.0, 11.0, 12.0, 15.0, 40.0, 80.0]),
        (
            "flat",
            7,
            [-40.0, -30.0, -20.0, -19.0, -10.0, 10.0, 40.0, 80.0],
        ),
    ] {
        let (line, lib) = invented(name);
        let mut before = f64::INFINITY;
        for t in temperatures {
            let shape = balanced_at(&line, &lib, t);
            let h = height(&shape, k);
            // Down with the temperature until it hangs; then only its slant
            // changes.
            assert!(
                h < before || (h < -2.7 && before < -2.7),
                "{name} at {t}: {h} m, {before} m colder"
            );
            before = h;
            // Every other string hangs.
            for j in (1..shape.clamps.len() - 1).filter(|j| *j != k) {
                assert!(height(&shape, j) < -2.0, "{name} at {t}: {j}");
            }
        }
    }
}

/// A string standing up where the passes settle (10 °C and colder): the
/// place of before this change, to the last digit printed then, now with a
/// word.
#[test]
fn a_lifted_string_that_settled_stays_and_is_said() {
    let (line, lib) = invented("steep");
    for (t, place) in [
        (-30.0, [-0.2477, -0.1135, 2.5556]),
        (-10.0, [-0.3080, -0.1035, 2.5494]),
        (5.0, [-0.4708, -0.1362, 2.5228]),
        (10.0, [-0.7340, -0.3295, 2.4408]),
    ] {
        let shape = balanced_at(&line, &lib, t);
        let d = v(shape.clamps[1]) - v(shape.strings[1][0].top);
        assert!((d - v(place)).norm() < 2e-4, "{t}: {d:?}");
        assert_eq!(shape.lifted.len(), 1);
        let l = &shape.lifted[0];
        assert_eq!(
            (l.structure.as_str(), l.label().as_str(), l.set),
            ("M2", "S1", 1)
        );
        // Half the string's weight stays on the wire; the tie that keeps it
        // down takes more than the pull left once it has risen.
        assert!(l.up > 225.0, "{t}: {}", l.up);
        assert!(l.to_hang.unwrap() > l.up + 1000.0, "{t}: {l:?}");
        assert_eq!(shape.flags, [l.flag()]);
        assert!(l.flag().contains("NOT ON THE SAFE SIDE") && l.flag().starts_with("M2 string S1"));
    }
}

/// What the message says holds the string down does: a counterweight a
/// little heavier than `to_hang` keeps it hanging, without a warning; with a
/// tenth of it the string is still lifted; and the force needed shrinks as
/// the clamp rises, so that half of it leaves the clamp higher.
#[test]
fn the_force_to_keep_it_hanging_keeps_it_hanging() {
    for (name, k, t) in [("steep", 1, 15.0), ("steep", 1, -10.0), ("flat", 7, -30.0)] {
        let (line, lib) = invented(name);
        let up = balanced_at(&line, &lib, t).lifted[0].to_hang.unwrap();
        let with = |weight: f64| {
            let mut line = line.clone();
            let id = line.sections[0].points[k].structure.clone();
            let m = line.structures.iter_mut().find(|s| s.id == id).unwrap();
            m.wires[0].weight = weight;
            balanced_at(&line, &lib, t)
        };
        let held = with(1.1 * up);
        assert!(height(&held, k) < -2.0, "{name} {t}: {up} N");
        assert!(
            held.lifted.is_empty() && held.flags.is_empty(),
            "{:?}",
            held.flags
        );
        assert!(!with(0.1 * up).lifted.is_empty());
        assert!(height(&with(0.5 * up), k) > height(&held, k) + 0.01);
    }
}

/// A string exactly at its turning point — the clamp level with its top,
/// the wire carrying just half its weight — and with a newton more or less
/// on it: solved in balance, its place changing little.
#[test]
fn a_string_at_its_turning_point() {
    let (line, lib) = invented("steep");
    let with = |weight: f64| {
        let mut line = line.clone();
        let m = line.structures.iter_mut().find(|s| s.id == "M2").unwrap();
        m.wires[0].weight = weight;
        line
    };
    let at = |weight: f64| height(&solved(&with(weight), &lib, &still(40.0)), 1);
    // The counterweight that brings it level.
    let (mut lo, mut hi) = (0.0, 1000.0);
    assert!(at(lo) > 0.0 && at(hi) < 0.0);
    for _ in 0..30 {
        let mid = 0.5 * (lo + hi);
        if at(mid) > 0.0 { lo = mid } else { hi = mid }
    }
    let level = balanced_at(&with(lo), &lib, 40.0);
    assert!(height(&level, 1).abs() < 1e-5, "{}", height(&level, 1));
    let l = &level.lifted[0];
    assert!((l.up - 225.0).abs() < 0.1, "{l:?}");
    for d in [-1.0, -0.01, 0.01, 1.0] {
        let shape = balanced_at(&with(lo + d), &lib, 40.0);
        let moved = (v(shape.clamps[1]) - v(level.clamps[1])).norm();
        assert!(moved < 0.02 * d.abs() + 1e-5, "{d} N: {moved} m");
        assert!(height(&shape, 1) * d < 0.0);
    }
}

/// Several strings lifted in one section. By the parabola a clamp between
/// spans of `a` and `b` is lifted once it lies lower than the line between
/// its neighbours by more than `(a + b) / 2 / (C (1 / a + 1 / b))` (about),
/// `C` the horizontal tension over the weight: 23 m at M4 (241 and 340 m),
/// 35 m at M6 (356 and 340 m) with the 1800 m of the stringing.
#[test]
fn several_lifted_strings_in_one_section() {
    let (mut line, lib) = invented("flat");
    for (id, lower) in [("M4", 35.0), ("M6", 50.0)] {
        let s = line.structures.iter_mut().find(|s| s.id == id).unwrap();
        for p in &mut s.points {
            p.position[2] -= lower;
        }
        for w in &mut s.wires {
            w.position[2] -= lower;
        }
    }
    for t in [-30.0, -20.0, 0.0, 20.0] {
        let shape = balanced_at(&line, &lib, t);
        let names: Vec<&str> = shape.lifted.iter().map(|l| l.structure.as_str()).collect();
        assert!(
            names.contains(&"M4") && names.contains(&"M6"),
            "{t}: {names:?}"
        );
        assert!(shape.lifted.iter().all(|l| l.to_hang.unwrap() >= l.up));
    }
}

/// The same numbers bit for bit whichever case came before, with what was
/// solved forgotten or not, on one thread or several.
#[test]
fn neither_the_order_nor_the_threads_change_it() {
    let (line, lib) = invented("steep");
    let cases = [15.0, -10.0, 40.0, 12.0, 80.0];
    let first: Vec<SectionShape> = cases
        .iter()
        .map(|t| solved(&line, &lib, &still(*t)))
        .collect();
    for (t, a) in cases.iter().zip(&first).rev() {
        assert_eq!(&solved(&line, &lib, &still(*t)), a);
    }
    forget_solves();
    std::thread::scope(|scope| {
        for (t, a) in cases.iter().zip(&first).rev() {
            let (line, lib) = (&line, &lib);
            scope.spawn(move || assert_eq!(&solved(line, lib, &still(*t)), a));
        }
    });
}

/// With wind, ice, and the simplified sharing (one horizontal tension, the
/// strings plumb along the line): solved, at rest, and the same place from
/// the passes' own equations where a pass starts at it.
#[test]
fn a_lifted_string_in_wind_and_ice_and_with_the_simplified_sharing() {
    let (mut line, lib) = invented("steep");
    let mut wind = still(15.0);
    wind.name = "wind".into();
    wind.wind_pressure = Stress::from_pascals(300.0);
    let mut light = wind.clone();
    light.wind_pressure = Stress::from_pascals(20.0);
    let mut ice = still(-5.0);
    ice.ice_thickness = Length::from_si(0.005);
    for blocks in [crate::InTheBlocks::Sheaves, crate::InTheBlocks::EqualH] {
        line.solver.blocks = blocks;
        for case in [
            still(12.0),
            still(15.0),
            still(60.0),
            light.clone(),
            wind.clone(),
            ice.clone(),
        ] {
            let shape = solved(&line, &lib, &case);
            // One more pass from there, by the passes' own rule, leaves the
            // clamps where they are.
            let section = &line.sections[0];
            let budget = default_fe_budget();
            let cable = &*strung_cable(section, lib.get(&section.cable).unwrap()).unwrap();
            let prepared = memo::prepared(&line, section, cable, &budget).unwrap();
            let layout = &prepared.layout;
            let mut reference = prepared.reference.clone();
            reference.loads_per = line.solver.loads_per;
            reference.blocks = blocks;
            let cases = Cases::one(&case);
            let r = rolled(section, layout, &reference, cable, cases, &budget).unwrap();
            let (again, _, pulls) = shared_out(
                section, &reference, &r.clamps, cable, cases, 20_000.0, &budget,
            )
            .unwrap();
            let (built, at) =
                solve_built(section, layout, &r, cable, cases, &budget, None).unwrap();
            let clamps = match &pulls {
                None => settled(layout, &r.clamps, &built, &at),
                Some(p) => settled_over_sheaves(layout, &r.clamps, &built, &at, p),
            };
            for (a, b) in r.clamps.iter().zip(&clamps) {
                let apart = (a - b).norm();
                assert!(apart < 1e-5, "{blocks:?} {}: {apart} m", case.name);
            }
            // The shape shown is those lengths with the clamps free along
            // the line too: the same over sheaves; simplified, a wind moves
            // them along it by under a millimetre, lifted string or not.
            let free = if blocks == crate::InTheBlocks::EqualH {
                1e-3
            } else {
                1e-5
            };
            for (a, b) in r.clamps.iter().zip(&shape.clamps) {
                let apart = (a - v(*b)).norm();
                assert!(apart < free, "{blocks:?} {}: {apart} m", case.name);
            }
            // And sharing the length between them where they are gives
            // those lengths.
            for (a, b) in again.lengths.iter().zip(&r.lengths) {
                assert!((a - b).abs() < 1e-6, "{blocks:?} {}: {a} {b}", case.name);
            }
        }
    }
}

/// Strings that may take compression hold the clamp down while they push:
/// three legs from three points are not a lifted string, and their pushes
/// balance the wires' pull. A V of two such legs can still be swung up about
/// its points: there it is lifted like one whose legs take none.
#[test]
fn an_assembly_that_pushes_is_not_lifted_until_it_swings_up() {
    // The legs' tops at M2: across the line and along it, m.
    let legs_at_m2 = |tops: &[[f64; 2]], compression: Option<f64>| {
        let (mut line, lib) = invented("steep");
        let m = line.structures.iter_mut().find(|s| s.id == "M2").unwrap();
        let top = m.points[0].clone();
        let string = m.strings.remove(0);
        let (sin, cos) = m.orientation_deg.to_radians().sin_cos();
        for (i, [x, y]) in tops.iter().enumerate() {
            m.points.push(crate::StructurePoint {
                label: format!("A{i}"),
                position: [
                    top.position[0] + x * cos - y * sin,
                    top.position[1] + x * sin + y * cos,
                    top.position[2],
                ],
                ..top.clone()
            });
            m.strings.push(crate::InsulatorString {
                label: format!("L{i}"),
                top: format!("A{i}"),
                length: 0.0,
                compression,
                ..string.clone()
            });
        }
        (solved(&line, &lib, &still(-10.0)), 3.0 * string.weight)
    };
    let two = [[-2.0, 0.0], [2.0, 0.0]];
    let three = [[-2.0, -1.5], [2.0, -1.5], [0.0, 2.0]];
    for compression in [None, Some(50_000.0)] {
        let (shape, _) = legs_at_m2(&two, compression);
        assert!(height(&shape, 1) > 0.0);
        assert_eq!(shape.lifted.len(), 1, "{compression:?}");
        assert_eq!(shape.lifted[0].label(), "L0+L1");
        assert_eq!(shape.flags, [shape.lifted[0].flag()]);
    }
    assert_eq!(legs_at_m2(&three, None).0.lifted.len(), 1);
    let (braced, weight) = legs_at_m2(&three, Some(50_000.0));
    assert!(
        braced.lifted.is_empty() && braced.flags.is_empty(),
        "{:?}",
        braced.flags
    );
    assert!(height(&braced, 1) < -1.0);
    let pull = v(braced.spans[0].end_pulls[1]) + v(braced.spans[1].end_pulls[0]);
    assert!(pull.z > weight, "{pull:?}");
    let left = braced.strings[1]
        .iter()
        .fold(pull - Vector3::new(0.0, 0.0, weight / 2.0), |left, s| {
            left - (v(s.bottom) - v(s.top)).normalize() * s.force
        });
    assert!(left.norm() < 1e-1, "{left:?}");
}

/// The ruling-span method has no strings; it says of the wires' pull up.
#[test]
fn the_ruling_span_says_it_too() {
    let (mut line, lib) = invented("steep");
    line.sections[0].calculation = crate::condition::Calculation::ALL
        .into_iter()
        .find(|c| {
            c.method() == crate::condition::Method::Rs
                && c.condition() == crate::condition::Condition::Initial
        })
        .unwrap();
    let shape = solved(&line, &lib, &still(-10.0));
    assert_eq!(shape.lifted.len(), 1);
    assert_eq!(shape.lifted[0].structure, "M2");
    assert!(shape.lifted[0].to_hang.is_none() && shape.lifted[0].up > 500.0);
    assert!(shape.flags.iter().any(|f| f.contains("M2 string S1")));
}

/// A section that neither settles nor balances: the error names the string,
/// its load, the case and what helps.
#[test]
fn the_error_names_the_string() {
    let (line, lib) = invented("steep");
    let section = &line.sections[0];
    let budget = default_fe_budget();
    let cable = &*strung_cable(section, lib.get(&section.cable).unwrap()).unwrap();
    let prepared = memo::prepared(&line, section, cable, &budget).unwrap();
    let case = still(15.0);
    let cases = Cases::one(&case);
    let mut reference = prepared.reference.clone();
    reference.blocks = line.solver.blocks;
    let layout = &prepared.layout;
    let (built, solved) =
        solve_built(section, layout, &reference, cable, cases, &budget, None).unwrap();
    let last = lifted::LastPass {
        built,
        solved,
        moved: vec![0.0, 2.5, 0.01, 0.0],
    };
    let said = lifted::unsettled(section, layout, cases, &budget, &last, "no reason").to_string();
    for words in [
        "section S1: rolling did not settle in 20 passes in \"15 C\"",
        "the wire lifts string S1 at M2, ",
        " up (",
        "string S1 at M3 carries 7.",
        "A counterweight",
    ] {
        assert!(said.contains(words), "{said}");
    }
}

/// One note for a run: each string once, at its worst, with the number of
/// its cases; a long list shortened with a count; whatever the order.
#[test]
fn a_run_says_each_lifted_string_once() {
    let (line, lib) = invented("steep");
    let shapes: Vec<(String, SectionShape)> = [-10.0, 10.0, 15.0]
        .map(|t| (format!("{t} C"), solved(&line, &lib, &still(t))))
        .into();
    let mut run = LiftedStrings::default();
    assert!(run.is_empty() && run.notes().is_empty());
    for (case, shape) in &shapes {
        run.add(case, shape);
    }
    let mut back = LiftedStrings::default();
    for (case, shape) in shapes.iter().rev() {
        let mut one = LiftedStrings::default();
        one.add(case, shape);
        back.merge(&one);
    }
    assert_eq!(run, back);
    let notes = run.notes();
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].starts_with("NOT ON THE SAFE SIDE: the wire lifts 1 suspension string(s): M2 S1 ")
    );
    assert!(
        notes[0].contains("in \"-10 C\" and 2 more case(s)"),
        "{}",
        notes[0]
    );
    // A long list.
    for i in 0..14 {
        run.add_called("x", &shapes[0].1, &|s| format!("{s}-{i}"));
    }
    let note = run.notes().remove(0);
    assert!(
        note.contains("lifts 15 suspension") && note.contains("; and 5 more. "),
        "{note}"
    );
}
