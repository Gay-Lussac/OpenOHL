// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: View › Display weather cases draws each case only as it is
//! given (decided 2026-12-15; both sides from 2026-11-16 until then), on
//! the line worked on and on the project lines shown next to it.

use super::*;
use crate::model::{Model, Solved};

/// The synthetic project with a line "phase 1" made from main and one of
/// its structures moved there (it differs in it and its sections), main
/// worked on.
fn with_phase_line(name: &str) -> Model {
    let mut m = synthetic_project(name);
    m.project_op(
        "phase",
        ohl_server::Op::CreateLine {
            name: "phase 1".into(),
            from: "main".into(),
        },
    )
    .unwrap();
    switch(&mut m, "phase 1");
    let id = m.line.structures[1].id.clone();
    let p = m.line.structure(&id).unwrap().position;
    m.apply(
        "shift",
        ohl_session::Command::MoveStructure {
            id,
            position: [p[0] + 3.0, p[1], p[2]],
        },
    )
    .unwrap();
    switch(&mut m, "main");
    m
}

/// The cases `shown` shown for the line, solved (the line worked on at
/// once, the project lines shown in the background as the application
/// does, each frame's `want_others` and `poll_others`) until each line
/// shown holds every case drawn (exit clause: a minute).
fn show(m: &mut Model, shown: &[usize]) {
    m.shown_cases = shown.to_vec();
    for &k in shown {
        m.ensure_solved(k);
    }
    let ctx = egui::Context::default();
    let start = std::time::Instant::now();
    loop {
        m.want_others(shown, &ctx);
        m.poll_others();
        let done = m
            .other_lines
            .iter()
            .all(|o| o.solving.is_empty() && shown.iter().all(|&k| o.cases[k].solved_as_shown()));
        if done {
            break;
        }
        assert!(start.elapsed().as_secs() < 60, "not solved in a minute");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Weather cases with winds of every kind: still air, the two directed
/// copies of one source wind (90°, 270°), along the line (0°), at an
/// angle (30°); the model's cases and the project line "phase 1" shown in
/// them.
fn with_winds(name: &str) -> Model {
    let mut m = with_phase_line(name);
    let file = ohl_weather::WeatherCases::parse(
        "format = \"ohl-weather-cases\"\nversion = 2\n\
         [[case]]\nname = \"calm\"\ntemperature = \"15 °C\"\n\
         [[case]]\nname = \"storm — from the right (90°)\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"600 Pa\"\nwind_direction = 90\n\
         [[case]]\nname = \"storm — from the left (270°)\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"600 Pa\"\nwind_direction = 270\n\
         [[case]]\nname = \"ahead\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n\
         wind_direction = 0\n\
         [[case]]\nname = \"gust\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n\
         wind_direction = 30\n",
    )
    .unwrap()
    .cases;
    m.cases = file.into_iter().map(Solved::pending).collect();
    m.show_line("phase 1").unwrap();
    m
}

const CALM: usize = 0;
const RIGHT: usize = 1;
const LEFT: usize = 2;
const AHEAD: usize = 3;
const GUST: usize = 4;

/// The sections drawn in the cases shown, as the views draw them
/// ([`Model::shapes_shown`]).
fn drawn(m: &Model) -> Vec<ohl_line::solve::SectionShape> {
    m.shapes_shown(m.shown_cases[0])
}

/// Every section of `line` solved in `case` alone (one solve).
fn alone(
    line: &ohl_line::Line,
    m: &Model,
    case: &ohl_weather::WeatherCase,
) -> Vec<ohl_line::solve::SectionShape> {
    Solved::new(line, &m.library, case.clone()).shapes
}

/// A case from 270° shown alone draws only the 270° shapes (one solve,
/// no mirror from 90°), on the line worked on and on the project line
/// shown: what a solve of that case alone gives.
#[test]
fn a_case_from_270_alone_draws_only_270() {
    let mut m = with_winds("display-270");
    show(&mut m, &[LEFT]);
    let n = m.line.sections.len();
    let shapes = drawn(&m);
    assert_eq!(shapes.len(), n, "each section once");
    assert_eq!(m.cases[LEFT].case.wind_from, ohl_weather::WindSide::Left);
    assert_eq!(shapes, alone(&m.line, &m, &m.cases[LEFT].case));
    let right = alone(&m.line, &m, &m.cases[RIGHT].case);
    assert_ne!(shapes, right, "not the 90° side");
    assert_eq!(m.cases[LEFT].drawn().count(), 1);
    let o = &m.other_lines[0];
    assert_eq!(o.cases[LEFT].drawn().count(), 1);
    assert_eq!(
        o.cases[LEFT].shapes,
        alone(&o.line, &m, &m.cases[LEFT].case)
    );
    // The other cases, not shown: not solved.
    assert!(!o.cases[RIGHT].ready && !m.cases[RIGHT].ready);
}

/// The 90° and 270° copies of one wind shown together: both drawn, each
/// once; whole project lines drawn copy for copy as the line worked on.
#[test]
fn the_90_and_270_copies_together_draw_each_once() {
    let mut m = with_winds("display-pair");
    show(&mut m, &[RIGHT, LEFT]);
    let n = m.line.sections.len();
    let shapes = drawn(&m);
    assert_eq!(shapes.len(), 2 * n);
    let right = alone(&m.line, &m, &m.cases[RIGHT].case);
    let left = alone(&m.line, &m, &m.cases[LEFT].case);
    assert_ne!(right, left);
    for s in right.iter().chain(&left) {
        let copies = shapes.iter().filter(|x| *x == s).count();
        assert_eq!(copies, 1, "{}", s.section);
    }
    let o = &m.other_lines[0];
    for k in [RIGHT, LEFT] {
        assert_eq!(o.cases[k].drawn().count(), 1);
        assert_eq!(o.cases[k].shapes, alone(&o.line, &m, &m.cases[k].case));
    }
    m.other_lines_whole = true;
    let count = |m: &Model, l: crate::scene::Layer| {
        crate::scene::layer(m, l, RIGHT, &Selection::None)
            .counts()
            .0
    };
    let working =
        count(&m, crate::scene::Layer::Structures) + count(&m, crate::scene::Layer::Wires);
    assert_eq!(count(&m, crate::scene::Layer::OtherLines), working);
}

/// A case at an angle (30°) draws only that wind, not its mirror (330°);
/// a wind along the line (0°) and still air once.
#[test]
fn an_angled_case_draws_only_its_angle() {
    let mut m = with_winds("display-angle");
    show(&mut m, &[GUST]);
    assert_eq!(
        m.cases[GUST].case.wind_direction,
        Some(ohl_weather::WindDirection::Angle(30.0))
    );
    let shapes = drawn(&m);
    assert_eq!(shapes.len(), m.line.sections.len());
    assert_eq!(shapes, alone(&m.line, &m, &m.cases[GUST].case));
    let mirror = crate::model::mirror_case(&m.cases[GUST].case);
    assert_ne!(shapes, alone(&m.line, &m, &mirror), "not its mirror");
    assert_eq!(m.other_lines[0].cases[GUST].drawn().count(), 1);
    for k in [AHEAD, CALM] {
        show(&mut m, &[k]);
        assert_eq!(drawn(&m).len(), m.line.sections.len());
    }
}

/// A project saved before (its weather cases without directions, the old
/// wind choice still in this user's view) opens with the lines it showed,
/// nothing solved of them until shown; a case without a direction drawn
/// from the right (90°) only, as before 2026-11-16 by default, equal to a
/// full solve.
#[test]
fn an_old_project_opens_with_its_lines_shown_unchanged() {
    let m = with_phase_line("other-old");
    let mut sources = m.sources.clone();
    drop(m);
    let prefs: model::ViewPrefs =
        serde_json::from_str(r#"{"wind": "left", "line": "main", "shown_lines": ["phase 1"]}"#)
            .unwrap();
    sources.view = Some(prefs);
    let mut m = model::load(sources, &|_| {}).unwrap();
    assert_eq!(m.project_line(), "main");
    assert_eq!(m.other_lines.len(), 1);
    assert!(m.other_lines[0].cases.iter().all(|c| !c.ready));
    let k = |m: &Model, name: &str| m.cases.iter().position(|c| c.case.name == name).unwrap();
    let (everyday, wind) = (k(&m, "everyday"), k(&m, "high wind"));
    show(&mut m, &[everyday]);
    let o = &m.other_lines[0];
    let c = &o.cases[everyday];
    assert_eq!(c.drawn().count(), 1);
    let full = Solved::new(&o.line, &m.library, m.cases[everyday].case.clone());
    assert_eq!(c.shapes, full.shapes);
    show(&mut m, &[wind]);
    assert_eq!(m.cases[wind].case.wind_from, ohl_weather::WindSide::Right);
    assert_eq!(m.cases[wind].case.wind_direction, None);
    let shapes = drawn(&m);
    assert_eq!(shapes.len(), m.line.sections.len(), "from the right only");
    assert_eq!(shapes, alone(&m.line, &m, &m.cases[wind].case));
    let o = &m.other_lines[0];
    let c = &o.cases[wind];
    assert_eq!(c.case.wind_from, ohl_weather::WindSide::Right);
    assert_eq!(c.drawn().count(), 1);
    assert_eq!(c.shapes, alone(&o.line, &m, &c.case));
}

/// The checks keep both sides whatever is drawn (2026-12-15): the case
/// the danger trees and safety volumes take from the model, drawn from
/// the right only, gives blowouts to both sides.
#[test]
fn the_checks_keep_both_sides() {
    use ohl_clearance::positions::{PositionKind, PositionOptions, solve_positions};
    let m = synthetic();
    let k = m
        .cases
        .iter()
        .position(|c| c.case.name == "high wind")
        .unwrap();
    assert_eq!(m.cases[k].drawn().count(), 1);
    let cases = vec![m.cases[k].case.clone()];
    let options = PositionOptions {
        swing_arc: true,
        ..PositionOptions::default()
    };
    let budget = ohl_core::budget::Budget::new();
    let p = solve_positions(&m.line, &m.library, &cases, options, &budget).unwrap();
    for kind in [PositionKind::Left, PositionKind::Right, PositionKind::Arc] {
        assert!(p.positions.iter().any(|x| x.kind == kind), "{kind:?}");
    }
}
