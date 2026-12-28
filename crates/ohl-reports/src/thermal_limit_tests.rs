// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;
use crate::tests::{example, root, survey};
use ohl_core::units::Temperature;
use ohl_thermal::limit::{Targets, clearance_at, clearance_limits, default_budget};

/// The example line searched with `required` m to the ground.
struct Run {
    line: Line,
    library: Library,
    rules: Vec<Rule>,
    base: WeatherCase,
    options: LimitOptions,
    limits: Vec<SectionLimit>,
    drawn: Vec<Option<Drawn>>,
    ambient: Vec<Ambient>,
}

/// The example line searched with a requirement half a metre below the
/// lowest clearance of its coldest state: every section has a limit above
/// the lowest temperature, the lowest of them in the range.
fn limited() -> Run {
    let cold = run(100.0).limits;
    let lowest = (cold.iter().filter_map(|l| l.governing.as_ref()))
        .map(|g| g.clearance)
        .fold(f64::INFINITY, f64::min);
    run(lowest - 0.5)
}

fn run(required: f64) -> Run {
    let (line, library, _) = example();
    let ground = survey();
    let rules = ohl_clearance::RuleSet::ground(required).rules;
    let base = WeatherCase::still("still air", Temperature::from_celsius(15.0));
    let options = LimitOptions::default();
    let mut targets = Targets {
        ground: Some(&ground),
        surfaces: &[],
        point_classes: &[],
        points: None,
        at_section: None,
        gaps: None,
    };
    let limits = clearance_limits(
        &line,
        &library,
        &base,
        &rules,
        &mut targets,
        &options,
        &default_budget(&options, line.sections.len()),
        &mut |_, _| {},
    )
    .unwrap();
    let drawn = drawn(
        &line,
        &library,
        &base,
        &rules,
        &limits,
        Some(&ground),
        &[],
        &Budget::new(),
    )
    .unwrap();
    let ambient = ohl_thermal::AmbientCases::load(
        &root().join("examples/synthetic-line/thermal-ambient.ohlta"),
    )
    .unwrap()
    .cases;
    Run {
        line,
        library,
        rules,
        base,
        options,
        limits,
        drawn,
        ambient,
    }
}

impl Run {
    fn inputs(&self) -> Inputs<'_> {
        Inputs {
            line: &self.line,
            library: &self.library,
            limits: &self.limits,
            drawn: &self.drawn,
            options: &self.options,
            base: &self.base.name,
            method: Method::default(),
            ambient: &self.ambient,
            notes: &[],
            source: "Checks › Thermal rating",
            stale: None,
        }
    }
}

/// The limits, the clearances and the temperatures are the search's own, a
/// section a row in the line's order; every clearance that fails is drawn
/// on the wire solved at its temperature, the lowest first; and at the
/// limit written the check passes, above it it does not.
#[test]
fn the_report_holds_the_searchs_limits_as_they_are() {
    let r = limited();
    let made = report(&r.inputs(), "Example", "2026-12-26");
    assert_eq!(made.table.rows.len(), r.limits.len());
    let mut failing = Vec::new();
    for ((cells, _), l) in made.table.rows.iter().zip(&r.limits) {
        assert_eq!(cells[0], l.section);
        assert_eq!(cells[5], limit_words(l, &r.options));
        let Some(g) = &l.governing else {
            assert_eq!(cells[1], "");
            continue;
        };
        assert_eq!(cells[11], format!("{:.2}", g.clearance));
        assert_eq!(cells[12], format!("{:.2}", g.required));
        failing.push((l.section.clone(), g.temperature, cells[1].clone()));
    }
    assert!(!failing.is_empty());
    failing.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (k, f) in failing.iter().enumerate() {
        assert_eq!(f.2, (k + 1).to_string(), "the lowest first");
    }
    for (x, l) in r.drawn.iter().zip(&r.limits) {
        let (Some(x), Some(g)) = (x, &l.governing) else {
            assert!(x.is_none() && l.governing.is_none());
            continue;
        };
        let cut = x.finding.cut.as_ref().unwrap();
        assert_eq!(
            (x.finding.distance, x.finding.target),
            (g.clearance, g.target)
        );
        assert!(!cut.ground.is_empty(), "the ground along the plane");
        assert!(!x.to_point);
    }
    let html = made.document.html();
    assert!(html.contains("Not drawn: other wires."));
    assert_eq!(html.matches("<svg ").count(), failing.len());
    assert!(!html.contains("http"), "no external resources");
    assert!(html.contains("NOT ON THE SAFE SIDE"));
    assert_eq!(
        made.layers.unwrap().get()[0].layer.features.len(),
        failing.len()
    );
    // The limit written: the clearance check at it passes.
    let words: Vec<_> = r.limits.iter().map(|l| (&l.section, &l.result)).collect();
    let Some((l, t)) = r.limits.iter().find_map(|l| match l.result {
        Ok(Limit::At(t)) => Some((l, t)),
        _ => None,
    }) else {
        panic!("{words:?}")
    };
    let section = &l.section;
    let ground = survey();
    let passes = |t: f64| {
        let mut targets = Targets {
            ground: Some(&ground),
            surfaces: &[],
            point_classes: &[],
            points: None,
            at_section: None,
            gaps: None,
        };
        let at = [(section.clone(), t)];
        let c = clearance_at(
            &r.line,
            &r.library,
            &r.base,
            &r.rules,
            &mut targets,
            &at,
            &Budget::new(),
            &mut |_, _| {},
        );
        c.unwrap()[0].passes()
    };
    assert_eq!(passes(t), Some(true));
    assert_eq!(
        passes(l.governing.as_ref().unwrap().temperature),
        Some(false)
    );
}

/// Broken at the lowest temperature: beyond a limit; out of date, or a
/// section without a limit: not all checked, said first.
#[test]
fn what_fails_or_is_left_out_is_said() {
    let r = run(100.0);
    assert!(r.limits.iter().any(|l| l.result == Ok(Limit::BelowRange)));
    let made = report(&r.inputs(), "Example", "2026-12-26");
    assert_eq!(made.document.judgement(), Judgement::Over);
    assert!(made.verdict.contains("below a clearance at 0 °C already"));

    let mut r = limited();
    let stale = Inputs {
        stale: Some("the line"),
        ..r.inputs()
    };
    let made = report(&stale, "Example", "2026-12-26");
    let words: Vec<_> = r.limits.iter().map(|l| (&l.section, &l.result)).collect();
    assert_eq!(
        made.document.judgement(),
        Judgement::NotAllChecked,
        "{words:?}"
    );
    assert!(made.not_safe[0].contains("out of date, the line changed since"));
    r.limits[0].result = Err("stopped".into());
    let made = report(&r.inputs(), "Example", "2026-12-26");
    assert_eq!(made.document.judgement(), Judgement::NotAllChecked);
    assert!(made.not_safe[0].contains("its limit was not found: stopped"));
    assert!(made.verdict.contains("1 NOT CHECKED"));
}
