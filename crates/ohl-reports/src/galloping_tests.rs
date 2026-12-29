// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;
use crate::tests::{example, root};
use ohl_clearance::galloping::galloping_wires;

/// The example's wires checked by its (invented) parameters in its glaze
/// case, `edit` of the parameters first; and the check's own pairs.
fn run(
    edit: impl Fn(&mut GallopingParams),
    failed: &[String],
) -> (Line, Checked, Vec<galloping::GallopingPair>) {
    let (line, library, cases) = example();
    let mut params =
        GallopingParams::load(&root().join("examples/synthetic-line/galloping-example.ohlg"))
            .unwrap();
    edit(&mut params);
    let case = cases.iter().find(|c| params.applies(&c.name)).unwrap();
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let wires = galloping_wires(&line, &shapes, &library);
    let notes = ohl_clearance::solve_notes::of(
        &line,
        Some(&library),
        &shapes,
        ohl_clearance::solve_notes::Check::BETWEEN,
    );
    let budget = Budget::new();
    let found = galloping::check(&params, &wires, &budget).unwrap();
    let checked = checked(&params, &wires, &case.name, failed, notes, &budget).unwrap();
    (line, checked, found)
}

fn of<'a>(line: &'a Line, cases: &'a [Checked], stale: Option<&'a str>) -> Report {
    let inp = Inputs {
        line,
        cases,
        source: "Checks › Galloping ellipses",
        stale,
    };
    report(&inp, "Example", "2026-12-26")
}

/// That the ellipses are not measured against the structures stands with
/// every result, once in the report, and is no part left unchecked.
#[test]
fn the_structures_not_measured_to_are_said() {
    let none = |p: &mut GallopingParams| {
        p.required = Some(ohl_clearance::rules::Requirement::Fixed(0.0));
    };
    let (line, checked, _) = run(none, &[]);
    assert!(!checked.incomplete());
    assert_eq!(checked.notes[0], galloping::NOT_THE_STRUCTURES);
    let cases = [checked.clone(), checked];
    let report = of(&line, &cases, None);
    let said = |n: &&String| n.contains("not measured against the structures");
    assert_eq!(report.not_safe.iter().filter(said).count(), 1);
    assert!(
        report.verdict.ends_with("not on the safe side: see below"),
        "{}",
        report.verdict
    );
}

/// The pairs, distances and ellipses are the check's own, worst first;
/// every one below its requirement and each method's nearest are drawn;
/// the page needs nothing from outside.
#[test]
fn the_report_holds_the_checks_pairs_as_they_are() {
    let (line, checked, mut found) = run(
        |p| p.required = Some(ohl_clearance::rules::Requirement::Fixed(30.0)),
        &[],
    );
    assert_eq!(checked.rows.len(), found.len());
    assert_eq!(checked.below(), found.len(), "all closer than 30 m");
    found.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    for (r, p) in checked.rows.iter().zip(&found) {
        assert_eq!(r.distance, p.distance);
        assert_eq!(r.required, Some(30.0));
        assert_eq!(r.at, p.at);
        assert_eq!(r.axes, p.axes);
        assert!(r.cut.is_some());
    }
    let cases = [checked];
    let made = of(&line, &cases, None);
    assert_eq!(made.table.rows.len(), found.len());
    for ((cells, flag), p) in made.table.rows.iter().zip(&found) {
        assert!(flag.is_set());
        assert_eq!(cells[11], format!("{:.2}", p.distance));
        assert_eq!(cells[12], "30.00");
    }
    assert_eq!(made.document.judgement(), Judgement::Over);
    let html = made.document.html();
    assert_eq!(html.matches("<svg ").count(), found.len());
    assert!(!html.contains("http"), "no external resources");
    assert!(html.contains("NOT ON THE SAFE SIDE"), "structures rigid");
    let layers = made.layers.unwrap();
    let layers = layers.get();
    assert_eq!(layers[0].layer.features.len(), found.len());
    assert!(layers[0].flagged.iter().all(|f| *f));
}

/// Every pair keeps the requirement: the nearest of each method drawn, the
/// others in the table of every pair; a section not solved or a run out of
/// date: never a pass; no requirement: values only.
#[test]
fn what_is_left_out_is_never_a_pass() {
    let (line, checked, found) = run(
        |p| p.required = Some(ohl_clearance::rules::Requirement::Fixed(0.0)),
        &[],
    );
    let methods = checked.params.methods.len();
    let cases = [checked];
    let made = of(&line, &cases, None);
    assert_eq!(made.document.judgement(), Judgement::Holds);
    assert_eq!(made.table.rows.len(), methods);
    assert_eq!(made.others[0].1.len(), found.len());
    assert_eq!(made.document.html().matches("<svg ").count(), methods);
    // What a drawing leaves out stands under it; of a part of the line more.
    assert!(made.document.html().contains("Not drawn: jumpers."));
    let mut part = cases.clone();
    part[0].part = true;
    assert!(
        (of(&line, &part, None).document.html())
            .contains("Not drawn: jumpers, wires of the routes and circuits not checked.")
    );
    let stale = of(&line, &cases, Some("the line"));
    assert_eq!(stale.document.judgement(), Judgement::NotAllChecked);
    assert!(stale.not_safe[0].contains("out of date, the line changed since"));

    let (_, open, _) = run(
        |p| p.required = Some(ohl_clearance::rules::Requirement::Fixed(0.0)),
        &["S9: no solution".to_owned()],
    );
    assert!(open.incomplete());
    let cases = [open];
    let made = of(&line, &cases, None);
    assert!((made.document.html()).contains("Not drawn: jumpers, wires of sections not solved."));
    assert_eq!(made.document.judgement(), Judgement::NotAllChecked);
    assert!(made.not_safe[0].starts_with("NOT CHECKED: section S9: no solution"));

    let (_, none, _) = run(|p| p.required = None, &[]);
    let cases = [none];
    let made = of(&line, &cases, None);
    assert_eq!(made.document.judgement(), Judgement::ValuesOnly);
    assert!(made.verdict.starts_with("distances only"));
}

/// The ellipse moved outwards keeps its distance from it all round, and the
/// line drawn between two ellipses is as long as the check's distance with
/// the wires' radii.
#[test]
fn the_drawing_is_the_checks_geometry() {
    let e = Ellipse {
        centre: [1.0, 2.0],
        semi_major: 3.0,
        semi_minor: 1.0,
        tilt: 0.3,
    };
    let (own, out) = (outline(&e, 0.0, 720), outline(&e, 0.5, 72));
    for p in out {
        let d = (own.iter())
            .map(|q| (p[0] - q[0]).hypot(p[1] - q[1]))
            .fold(f64::INFINITY, f64::min);
        assert!((d - 0.5).abs() < 1e-3, "{d}");
    }
    let (_, checked, _) = run(|_| (), &[]);
    let mut apart = 0;
    for r in checked.rows.iter().filter(|r| r.distance > 0.0) {
        let [a, b] = nearest(&r.ellipses[0], &r.ellipses[1]).unwrap();
        let d = (a[0] - b[0]).hypot(a[1] - b[1]) - r.radii;
        // (The check's polygons lie round the ellipses: 0.1 % of an axis.)
        assert!(
            (d - r.distance).abs() < 0.01 && d >= r.distance - 1e-9,
            "{d} {}",
            r.distance
        );
        apart += 1;
    }
    assert!(apart > 0);
}

#[test]
fn axes_in_words() {
    let a = AxisFormula {
        sag: 1.25,
        constant: 0.3,
        ..Default::default()
    };
    assert_eq!(axis_words(&a), "1.25 D + 0.3 m");
    assert_eq!(axis_words(&AxisFormula::default()), "0");
    let l = AxisFormula {
        log_factor: 80.0,
        log_scale: 8.0,
        major: 0.4,
        ..Default::default()
    };
    assert_eq!(axis_words(&l), "0.4 A + 80 n d ln(8 D / (n² d))");
}
