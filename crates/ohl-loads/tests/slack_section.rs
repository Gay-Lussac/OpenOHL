// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section whose solve lost some of its wire (`ohl_loads::implausible`,
//! 2026-12-29) gives no loads, and the string and tension checks have it as
//! not solved. The lines are the INVENTED example, strung slacker than its
//! suspension clamps can share out.

use std::path::{Path, PathBuf};

use ohl_line::{InTheBlocks, Line, Stringing};
use ohl_loads::{BrokenSpan, BrokenWire, CaseLoads, CheckLevel, LoadCase};
use ohl_weather::WeatherCase;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&root().join("libraries/cables")).unwrap()
}

fn example() -> Line {
    Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap()
}

/// S1 (T1 to T5) strung with 2 000 N: part of its wire is lost.
fn slack() -> Line {
    let mut line = example();
    line.sections[0].stringing = Stringing::tension(2000.0, 15.0);
    line
}

/// S3 (T3, T6, T7) with spans of 60 and 500 m, strung with 3 000 N: it loses
/// wire under ice alone.
fn uneven() -> Line {
    let mut line = example();
    line.sections[2].stringing = Stringing::tension(3000.0, 15.0);
    let t6 = (line.structures.iter_mut()).find(|s| s.id == "T6").unwrap();
    let by = |p: &mut [f64; 3]| {
        p[1] -= 220.0;
        p[2] += 60.0;
    };
    by(&mut t6.position);
    t6.points.iter_mut().for_each(|p| by(&mut p.position));
    t6.wires.iter_mut().for_each(|p| by(&mut p.position));
    line
}

fn weather() -> Vec<WeatherCase> {
    let text = "[[case]]\nname = \"still\"\ntemperature = \"15 °C\"\n\n\
                [[case]]\nname = \"ice\"\ntemperature = \"-5 °C\"\nice_thickness = \"20 mm\"\n";
    ohl_weather::WeatherCases::parse(text).unwrap().cases
}

/// The loads of `line` in still air and under ice, span `broken` of S1
/// broken when given.
fn loads(line: &Line, broken: Option<usize>) -> Vec<CaseLoads> {
    let cases = ["still", "ice"].map(|c| {
        let mut case = LoadCase::from_weather(c);
        let one = |k| BrokenWire {
            section: "S1".into(),
            span: BrokenSpan::One(k),
            set: None,
            subconductors: None,
        };
        case.set_broken(broken.map(one).into_iter().collect());
        case
    });
    let budget = ohl_loads::default_budget();
    ohl_loads::structure_loads(line, &library(), &weather(), &cases, &budget).unwrap()
}

/// Whether section `id` puts any load on a structure.
fn loaded(c: &CaseLoads, id: &str) -> bool {
    (c.loads.iter()).any(|l| l.sections.iter().any(|s| s == id))
}

/// Its loads were those of too little wire (2026-12-29): now none, the
/// five structures it is on incomplete, with the way out, which gives them.
#[test]
fn a_section_that_lost_wire_loads_no_structure() {
    let line = slack();
    for c in loads(&line, None) {
        assert!(!loaded(&c, "S1"), "{}", c.case.name);
        let said = c.failed.iter().find(|f| f.starts_with("S1: ")).unwrap();
        assert!(said.contains(" m of wire are missing in it"), "{said}");
        assert!(said.contains("Simplified (equal H) solves it"), "{said}");
        for t in ["T1", "T2", "T3", "T4", "T5"] {
            let m = c.missing_at(t).find(|m| m.id == "S1").expect(t);
            assert!(m.reason.contains("no usable solution"), "{}", m.reason);
        }
        assert!(
            !c.is_incomplete("T7") && loaded(&c, "S3"),
            "{}",
            c.case.name
        );
    }
    let mut simplified = line;
    simplified.solver.blocks = InTheBlocks::EqualH;
    for c in loads(&simplified, None) {
        assert!(loaded(&c, "S1") && c.failed.is_empty(), "{:?}", c.failed);
    }
}

/// Under ice alone: in still air its loads stand.
#[test]
fn wire_lost_in_one_case_alone_leaves_the_others_their_loads() {
    let r = loads(&uneven(), None);
    assert!(
        loaded(&r[0], "S3") && r[0].failed.is_empty(),
        "{:?}",
        r[0].failed
    );
    assert!(!loaded(&r[1], "S3") && r[1].is_incomplete("T6"));
}

/// With a wire broken too, and a sound section with one is not taken for one
/// that lost wire.
#[test]
fn a_broken_wire_is_no_lost_wire() {
    for c in loads(&slack(), Some(2)) {
        assert!(!loaded(&c, "S1") && c.is_incomplete("T3"), "{:?}", c.failed);
    }
    let mut line = example();
    for pull in [3300.0, 25_000.0] {
        line.sections[0].stringing = Stringing::tension(pull, 15.0);
        for c in loads(&line, Some(2)) {
            assert!(loaded(&c, "S1") && c.failed.is_empty(), "{:?}", c.failed);
        }
    }
}

/// A wire broken in a section that hangs by more than a tenth of its spans'
/// lengths (2026-12-30: nothing was said): whether that solve lost wire is not
/// looked at, NOT ON THE SAFE SIDE in that case, one span broken or each in
/// turn, once for the section and for its structures alone. Not without a
/// break, not of a tighter wire, not by the simplified model.
#[test]
fn a_broken_wire_in_a_slack_section_is_said() {
    use ohl_loads::broken_slack::is_note;
    let said = |line: &Line, broken: Option<usize>| -> Vec<Option<String>> {
        (loads(line, broken).into_iter())
            .map(|c| {
                assert!(c.failed.is_empty(), "{:?}", c.failed);
                let note = c.broken_slack.note();
                let notes: Vec<_> = c.notes.into_iter().filter(|n| is_note(n)).collect();
                assert_eq!(notes, Vec::from_iter(note.clone()));
                let of = |t: &str| c.broken_slack.at(t).note().is_some();
                assert_eq!([of("T1"), of("T5")], [note.is_some(); 2]);
                assert!(!of("T7"));
                note
            })
            .collect()
    };
    let mut line = example();
    line.sections[0].stringing = Stringing::tension(3500.0, 15.0);
    for note in said(&line, Some(1)) {
        let note = note.expect("said");
        assert!(note.starts_with("NOT ON THE SAFE SIDE"), "{note}");
        assert!(
            note.contains(" S1 (span ") && !note.contains("S2"),
            "{note}"
        );
        let short = ohl_document::notes::short(&note);
        assert!(
            short.contains("a very slack section lost some of its wire"),
            "{short}"
        );
        for part in ["Left out: ", "Unsafe: ", "Safe: "] {
            assert!(note.contains(part), "{note}");
        }
    }
    assert_eq!(said(&line, None), [None, None]);
    let mut each = LoadCase::from_weather("still");
    each.set_broken(vec![BrokenWire {
        section: "S1".into(),
        span: BrokenSpan::Every,
        set: None,
        subconductors: None,
    }]);
    let budget = ohl_loads::default_budget();
    let r = ohl_loads::structure_loads(&line, &library(), &weather(), &[each], &budget).unwrap();
    assert_eq!(r[0].notes.iter().filter(|n| is_note(n)).count(), 1);
    line.solver.blocks = InTheBlocks::EqualH;
    assert_eq!(said(&line, Some(1)), [None, None]);
    assert_eq!(said(&example(), Some(1)), [None, None]);
}

/// The solves of the string and tension checks.
#[test]
fn the_checks_solves_have_it_as_not_solved() {
    let (library, budget) = (library(), ohl_loads::default_budget());
    let solve = |line: &Line, case: &WeatherCase| {
        CheckLevel::rigid_on(line).solve(line, &library, case, &budget)
    };
    let cases = weather();
    let e = solve(&slack(), &cases[0]).rigid[0]
        .clone()
        .expect_err("lost wire");
    assert!(e.to_string().contains("no usable solution"), "{e}");
    assert!(solve(&uneven(), &cases[0]).rigid.iter().all(Result::is_ok));
    let ice = solve(&uneven(), &cases[1]).rigid;
    let failed: Vec<bool> = ice.iter().map(Result::is_err).collect();
    assert_eq!(failed, [false, false, true]);
}
