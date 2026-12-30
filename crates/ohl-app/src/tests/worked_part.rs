// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Only the routes worked on are solved for the display (decided
//! 2026-12-16; [`crate::worked_part`]): their results are the whole line's,
//! bit for bit — a junction, a jumper and a spacer between routes, jumpers
//! that pull, parameters per route, a synthetic country, edits, changes of
//! the routes; the sections not worked on are never taken as solved — the
//! sheets, checks and exports wait for the whole line, the tables and
//! properties say "not calculated: not worked on", the views draw them
//! faded; and which routes a large project opens on.

use super::*;
use crate::model::{Model, Solved};
use crate::worked_part::NOT_CALCULATED;
use std::collections::BTreeSet;

pub(super) fn routes(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

pub(super) fn example() -> ohl_line::Line {
    ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap()
}

/// The example with its branch's section from T6 on and no jumper: nothing
/// of the branch solved with the main route.
pub(super) fn apart(line: &mut ohl_line::Line) {
    line.sections
        .iter_mut()
        .find(|s| s.id == "S3")
        .unwrap()
        .points
        .remove(0);
    line.jumpers.clear();
}

/// The example with a second line of towers (route "twin") 14 m beside its
/// main route, a spacer between its two wires and a jumper from one of
/// them to the main route's wire of the same phase.
pub(super) fn beside(line: &mut ohl_line::Line) {
    let moved = |p: [f64; 3]| [p[0], p[1] - 14.0, p[2]];
    for id in ["T1", "T2", "T3", "T4", "T5"] {
        let mut v = serde_json::to_value(line.structure(id).unwrap()).unwrap();
        v["id"] = format!("U{}", &id[1..]).into();
        v["routes"] = serde_json::json!(["twin"]);
        let shift = |y: &mut serde_json::Value| *y = (y.as_f64().unwrap() - 14.0).into();
        shift(&mut v["position"][1]);
        for list in ["points", "wires"] {
            for p in v[list].as_array_mut().unwrap() {
                shift(&mut p["position"][1]);
            }
        }
        line.structures.push(serde_json::from_value(v).unwrap());
    }
    for (from, id) in [("S1", "U-S1"), ("S2", "U-S2")] {
        let mut s = line.sections.iter().find(|s| s.id == from).unwrap().clone();
        s.id = id.into();
        s.circuit_name = "Twin".into();
        for p in &mut s.points {
            p.structure = format!("U{}", &p.structure[1..]);
        }
        line.sections.push(s);
    }
    line.routes
        .push(serde_json::from_value(serde_json::json!({"id": "twin", "name": "Beside"})).unwrap());
    let ends = [
        line.structure("T1").unwrap().position,
        line.structure("T5").unwrap().position,
    ];
    for (k, p) in ends.into_iter().enumerate() {
        line.alignment_points.push(
            serde_json::from_value(serde_json::json!({
                "id": format!("U{}", k + 1), "position": moved(p)
            }))
            .unwrap(),
        );
    }
    line.alignments.push(
        serde_json::from_value(serde_json::json!({
            "id": "twin", "name": "Beside", "route": "twin", "points": ["U1", "U2"]
        }))
        .unwrap(),
    );
    for id in ["U-S1", "U-S2"] {
        let s = line.sections.iter_mut().find(|s| s.id == id).unwrap();
        s.span_points.push(
            serde_json::from_value(serde_json::json!({
                "label": "M", "span": 0, "at": {"fraction": 0.5}
            }))
            .unwrap(),
        );
    }
    line.spacers.push(
        serde_json::from_value(serde_json::json!({
            "id": "X1", "a": {"section": "U-S1", "point": "M"},
            "b": {"section": "U-S2", "point": "M"}, "weight": 120.0
        }))
        .unwrap(),
    );
    line.jumpers.push(
        serde_json::from_value(serde_json::json!({
            "id": "J-between", "cable": "acsr-drake-26-7",
            "from": {"structure": "U3", "set": 1}, "to": {"structure": "T3", "set": 1},
            "sag": 1.5, "temperature": 15.0
        }))
        .unwrap(),
    );
}

/// [`beside`], the branch apart: the route beside reads the main route's
/// wires, not the branch's.
pub(super) fn beside_only(line: &mut ohl_line::Line) {
    beside(line);
    let jumper = line.jumpers.pop().unwrap();
    apart(line);
    line.jumpers.push(jumper);
}

/// `line` opened (its first case solved whole on the way), then every case
/// not solved again: what is drawn is solved by the tests.
pub(super) fn opened(name: &str, line: &ohl_line::Line) -> Model {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-worked-part-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("line.ohl.json");
    std::fs::write(&file, serde_json::to_string(line).unwrap()).unwrap();
    let mut m = model::load(
        Sources {
            file,
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 0,
            corridor: 60.0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    forget(&mut m);
    m
}

/// No case solved any more.
pub(super) fn forget(m: &mut Model) {
    for c in &mut m.cases {
        *c = Solved::pending(c.case.clone()).into();
    }
}

/// What a section or jumper of `c` is, to the last digit: its shape, else
/// why it failed.
pub(super) fn answers(c: &Solved, id: &str) -> String {
    format!(
        "{:?} {:?} {:?}",
        c.shapes.iter().find(|s| s.section == id),
        c.jumpers.iter().find(|j| j.jumper == id),
        c.failed
            .iter()
            .filter(|f| f.starts_with(&format!("{id}: ")))
            .collect::<Vec<_>>()
    )
}

/// The cases `m` draws solved for its routes worked on only, each equal to
/// the whole line's on what it answers for and silent on everything else;
/// how many sections and jumpers were compared.
fn assert_the_whole_lines(m: &Model, what: &str) -> usize {
    assert_equal_to(m, what, |c| {
        std::rc::Rc::new(Solved::as_shown(&m.line, &m.library, c.case.clone()))
    })
}

/// [`assert_the_whole_lines`], the whole line in a case solved by `whole`.
fn assert_equal_to(m: &Model, what: &str, whole: impl Fn(&Solved) -> std::rc::Rc<Solved>) -> usize {
    let part = m.worked_part().unwrap_or_else(|| panic!("{what}: a part"));
    let scope = m.scope().unwrap();
    assert!(part.sections.is_superset(&scope.sections), "{what}");
    assert!(part.jumpers.is_superset(&scope.jumpers), "{what}");
    let mut compared = 0;
    for c in m.cases.iter().filter(|c| c.answered()) {
        assert!(!c.ready && !c.solved_as_shown(), "{what}: not the whole");
        let whole = whole(c);
        assert!(whole.ready);
        for id in part.sections.iter().chain(&part.jumpers) {
            assert_eq!(
                answers(c, id),
                answers(&whole, id),
                "{what}: {id} in {}",
                c.case.name
            );
            assert!(c.holds(id), "{what}: {id}");
            compared += 1;
        }
        // Nothing of the others can be read from it.
        assert!(c.shapes.iter().all(|s| part.sections.contains(&s.section)));
        assert!(c.jumpers.iter().all(|j| part.jumpers.contains(&j.jumper)));
        let named = |f: &String| {
            let id = f.split(": ").next().unwrap_or_default();
            part.sections.contains(id) || part.jumpers.contains(id)
        };
        assert!(c.failed.iter().all(named), "{what}: {:?}", c.failed);
    }
    for s in &m.line.sections {
        let inside = part.sections.contains(&s.id);
        for k in 0..m.cases.len() {
            assert_eq!(m.not_worked(&s.id, k), !inside, "{what}: {}", s.id);
        }
    }
    compared
}

fn draw_all(m: &mut Model) {
    for k in 0..m.cases.len() {
        m.ensure_drawn(k);
        assert!(m.drawn_up(k));
    }
}

/// Each line with each of its routes worked on alone: bit for bit the whole
/// line's. The jumper between two routes takes the other route's wire at
/// its end too; the others are left out, but at the junction, whose tower
/// carries both routes' wires.
#[test]
fn the_routes_worked_on_are_solved_as_on_the_whole_line() {
    type Case = (&'static str, &'static str, fn(&mut ohl_line::Line));
    let branch = |l: &mut ohl_line::Line| {
        // Not through the junction T3 (its tower would be on the branch,
        // with the main route's wires on it).
        apart(l);
        let a = l.alignments.iter_mut().find(|a| a.id == "branch").unwrap();
        a.points.retain(|p| p != "P2");
    };
    let pull = |l: &mut ohl_line::Line| {
        apart(l);
        l.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    };
    let parameters = |l: &mut ohl_line::Line| {
        beside_only(l);
        let mut p = l.parameters();
        p.defaults.insulator_stiffness *= 0.25;
        l.routes.last_mut().unwrap().parameters = Some(p);
    };
    let cut = |l: &mut ohl_line::Line| {
        // A jumper cut to a length shorter than its clamps' distance may
        // pull: taut.
        beside_only(l);
        let j = l.jumpers.last_mut().unwrap();
        j.length = Some(13.99);
        j.sag = None;
    };
    let cases: [Case; 6] = [
        ("apart", "main", apart),
        ("apart-branch", "branch", branch),
        ("beside", "twin", beside_only),
        ("pull", "main", pull),
        ("parameters", "twin", parameters),
        ("cut", "twin", cut),
    ];
    for (name, route, change) in cases {
        let mut line = example();
        change(&mut line);
        let mut m = opened(name, &line);
        m.set_work_routes(routes(&[route]));
        let part = m.worked_part().unwrap_or_else(|| panic!("{name}: a part"));
        assert!(part.sections.len() < m.line.sections.len(), "{name}");
        match name {
            "apart" | "pull" => assert_eq!(part.sections, routes(&["S1", "S2"])),
            "apart-branch" => assert_eq!(part.sections, routes(&["S3"])),
            // With the wire of the other route at the jumper's other end
            // (solved with the wire beside it on its towers, S2: read, not
            // answered for).
            _ => assert_eq!(part.sections, routes(&["S1", "U-S1", "U-S2"]), "{name}"),
        }
        draw_all(&mut m);
        assert!(assert_the_whole_lines(&m, name) > 0);
    }
    // The example as it is: every section touches the junction T3 of both
    // routes, so either route takes the whole line.
    let mut m = opened("junction", &example());
    m.set_work_routes(routes(&["main"]));
    assert!(m.worked_part().is_none());
    draw_all(&mut m);
    assert!(m.cases.iter().all(|c| c.ready));
}

/// A country of 240 pylons in several routes, towers shared by two of them,
/// jumpers at every strain tower: each route alone, then two, as the whole
/// line; what an edit at a shared tower changes is solved again for the
/// routes worked on only.
#[test]
fn a_country_is_solved_by_its_routes() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let mut m = opened("country", &country.line);
    let ids: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    assert!(ids.len() > 1);
    let of = m.routes_of();
    assert!(
        of.sections.values().any(|r| r.len() > 1),
        "sections shared by two routes"
    );
    let whole = std::rc::Rc::new(Solved::as_shown(
        &m.line,
        &m.library,
        m.cases[0].case.clone(),
    ));
    let mut compared = 0;
    for id in &ids {
        forget(&mut m);
        m.set_work_routes(routes(&[id]));
        if m.worked_part().is_none() {
            continue;
        }
        // What solves sections together kept from the first route
        // (2026-12-18): the part is the one found anew.
        let index = ohl_line::index::LineIndex::of(&m.line);
        let on = m.scope().unwrap();
        let anew = crate::worked_part::WorkedPart::of(&m.line, &index, &on.sections, &on.jumpers);
        assert!(anew.as_ref() == m.worked_part().as_deref(), "{id}");
        // The sections not calculated taken from those drawn for the route
        // before (2026-12-18): as drawn anew.
        let part = m.worked_part().unwrap();
        let drawn = crate::worked_part::not_calculated(&m.line, &index, &m.library, &part.sections);
        assert_eq!(*m.not_calculated(), drawn, "{id}");
        m.ensure_drawn(0);
        compared += assert_equal_to(&m, id, |_| whole.clone());
    }
    assert!(compared > 0);
    // One more route ticked: the first's sections kept, the others solved.
    forget(&mut m);
    m.set_work_routes(routes(&[&ids[0]]));
    m.ensure_drawn(0);
    m.set_work_routes(routes(&[&ids[0], &ids[1]]));
    if m.worked_part().is_some() {
        m.ensure_drawn(0);
        assert_equal_to(&m, "two routes", |_| whole.clone());
    }
    // Back to one: nothing to solve, its sections are there.
    m.set_work_routes(routes(&[&ids[0]]));
    let serial = m.cases[0].serial;
    assert!(m.drawn_up(0));
    m.ensure_drawn(0);
    assert_eq!(m.cases[0].serial, serial);
}

/// Edits with the main route worked on: of its own tower, of the branch's,
/// of one shared, undone; the solution stays the whole line's for the
/// routes worked on. Then every route: the whole line solved.
#[test]
fn edits_solve_the_routes_worked_on() {
    let mut m = synthetic_project_with("worked-part-edits", |l| {
        beside(l);
        apart(l);
        l.spacers.clear();
    });
    m.set_work_routes(routes(&["main"]));
    forget(&mut m);
    draw_all(&mut m);
    let n = m.cases.len();
    assert_the_whole_lines(&m, "before");
    let moved = |m: &mut Model, id: &str| {
        let p = m.line.structure(id).unwrap().position;
        let said = m
            .apply(
                "moved",
                ohl_session::Command::MoveStructure {
                    id: id.into(),
                    position: [p[0] + 1.0, p[1], p[2] + 0.5],
                },
            )
            .unwrap();
        assert!(m.cases.iter().any(|c| c.answered()), "{said}");
        assert!(m.cases.iter().all(|c| !c.ready), "{id}: not the whole line");
        assert_the_whole_lines(m, id);
        draw_all(m);
        assert_the_whole_lines(m, id);
    };
    for id in ["T2", "T7", "U3", "T3"] {
        moved(&mut m, id);
    }
    m.undo().unwrap();
    draw_all(&mut m);
    assert_the_whole_lines(&m, "undone");
    // Another route: none of the first one's sections answered for.
    m.set_work_routes(routes(&["twin"]));
    draw_all(&mut m);
    assert_the_whole_lines(&m, "twin");
    // A check asks for a case: the whole line, which an edit keeps whole
    // no longer than it is wanted.
    m.ensure_solved(1);
    assert!(m.cases[1].ready && !m.not_worked("S1", 1) && m.not_worked("S1", 2));
    session_edits::assert_solved_fully(&m);
    m.set_work_routes(BTreeSet::new());
    assert!(m.worked_part().is_none() && m.not_calculated().is_empty());
    for k in 0..n {
        assert!(!m.drawn_up(k) || m.cases[k].ready);
        m.ensure_drawn(k);
        assert!(m.cases[k].ready);
    }
    session_edits::assert_solved_fully(&m);
}

/// The whole line's answers with the structures of a reference state in
/// use moved (level 3), for the routes worked on; the state itself and the
/// loads at levels 3 and 4 solve the whole line, said.
#[test]
fn the_reference_state_moves_the_routes_worked_on() {
    let m = typed_project("worked-part-reference");
    let (types, sections) = (
        m.types.as_ref().map(|(t, _)| t.clone()).unwrap_or_default(),
        m.section_library().unwrap_or_default(),
    );
    let weather: Vec<_> = m.cases.iter().map(|c| c.case.clone()).collect();
    let solved = ohl_loads::reference::solve_reference(
        &m.line,
        &m.library,
        &types,
        &sections,
        &weather,
        "high wind",
        &ohl_loads::default_budget(),
        None,
        None,
    )
    .unwrap();
    let mut reference = ohl_line::reference::StructureReference::new("high wind");
    reference.state = Some(solved.state);
    let mut stored = m.stored_line().unwrap().clone();
    apart(&mut stored);
    stored.reference = Some(reference);
    let mut m = typed_project_edited("worked-part-reference-2", |_| {}, |l| *l = stored);
    m.set_work_routes(routes(&["main"]));
    assert!(m.line.reference.is_some());
    forget(&mut m);
    draw_all(&mut m);
    assert!(assert_the_whole_lines(&m, "reference") > 0);
    let on = m.scope().unwrap().structures;
    for level in [
        ohl_line::solve::flexible::CalculationLevel::Linear,
        ohl_line::solve::flexible::CalculationLevel::Full,
    ] {
        let (part, words) = crate::loads_plan::worked_part(&m.line, &on, level, "route main");
        assert!(part.is_none());
        assert!(words.contains("solved on the whole line"), "{words}");
    }
    // The lines on the ground from the outermost conductor need every
    // section: the whole line, said.
    m.ground_lines.on = true;
    m.ground_lines.from = crate::ground_lines::From::OutermostConductor;
    assert!(m.ground_lines.reads_wires());
    assert!(m.worked_part().is_none());
}

/// Nothing takes a case solved for the routes worked on as the line's: a
/// sheet waits for the whole line and then draws every wire; the tables,
/// the strings' weights, the cross-section and the profile say "not
/// calculated: not worked on"; the plan's and the 3D view's wires of the
/// other routes are drawn faded, can be clicked, and go with Hide the
/// other routes.
#[test]
fn what_is_not_worked_on_is_said_and_never_taken() {
    use crate::tables::TableKind;
    let ctx = egui::Context::default();
    let mut m = synthetic_project_with("worked-part-readers", |l| {
        beside(l);
        apart(l);
        l.spacers.clear();
    });
    m.set_work_routes(routes(&["main"]));
    forget(&mut m);
    m.ensure_drawn(0);
    assert!(!m.cases[0].ready && m.shape("S1", 0).is_some());
    // No shape, no jumper, no value — and why.
    for id in ["S3", "U-S1", "U-S2"] {
        assert!(m.shape(id, 0).is_none());
        let why = crate::worked_part::why_no_value(&m, id, 0).unwrap();
        assert!(why.starts_with(NOT_CALCULATED), "{why}");
    }
    assert!(crate::worked_part::why_no_value(&m, "S1", 0).is_none());
    // Asked alone: its own solve, the whole line's value, nothing kept.
    let whole = Solved::as_shown(&m.line, &m.library, m.cases[0].case.clone());
    let alone = m.section_solved("S3", 0).unwrap();
    assert_eq!(
        format!("{:?}", Some(&alone)),
        format!("{:?}", whole.shapes.iter().find(|s| s.section == "S3"))
    );
    assert!(m.shape("S3", 0).is_none());
    // The sheets: refused until the whole line is solved, then every wire.
    let w = crate::drawings::DrawingsWindow {
        route: Some(0),
        out: Some(std::env::temp_dir()),
        ..Default::default()
    };
    let refused = crate::drawings::Input::new(&m, 0, &w).err().unwrap();
    assert!(refused.contains("is being solved"), "{refused}");
    m.want_whole(crate::drawings::shown_cases(&m, 0), &ctx);
    let t = std::time::Instant::now();
    while !m.solving.is_empty() {
        m.poll_solving();
        assert!(t.elapsed().as_secs() < 120, "not solved in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(m.cases[0].ready);
    let input = crate::drawings::Input::new(&m, 0, &w).unwrap();
    assert!(input.cases[0].1.iter().any(|s| s.section == "U-S1"));
    drop(input);
    // An edit meanwhile: solved whole again at once (the sheets wanted it).
    assert!(m.not_calculated_shown(0).is_empty(), "all solved");
    // Drawn for the routes worked on again.
    forget(&mut m);
    m.whole_wanted.clear();
    m.ensure_drawn(0);
    let drawn = m.not_calculated_shown(0);
    let ids: Vec<&str> = drawn.iter().map(|d| d.section.as_str()).collect();
    assert_eq!(ids, ["S3", "U-S1", "U-S2"]);
    for d in drawn.iter() {
        assert!(d.words().contains(NOT_CALCULATED), "{}", d.words());
        assert!(d.spans.iter().all(|p| p.len() > 1));
    }
    // Near its place (the stringing data's sag, the wire points where the
    // strings hang): within 2 m of the solved wire at mid-span.
    let s3 = &drawn[0].spans[0];
    let solved = whole.shapes.iter().find(|s| s.section == "S3").unwrap();
    let mid = s3[s3.len() / 2];
    let real = solved.spans[0].mid_point;
    assert!((mid[2] - real[2]).abs() < 2.0, "{mid:?} {real:?}");
    // The 3D view: faded lines, none when the other routes are hidden.
    let faded = |m: &Model| {
        crate::scene::prims(m, crate::scene::Layer::Wires, 0)
            .iter()
            .filter(|p| p.color == crate::scene::FADED)
            .count()
    };
    let spans: usize = drawn.iter().map(|d| d.spans.len()).sum();
    assert_eq!(faded(&m), spans);
    m.hide_other_routes = true;
    assert_eq!(faded(&m), 0);
    m.hide_other_routes = false;
    // Found where it is drawn.
    let sel = Selection::Span {
        section: "S3".into(),
        span: 0,
    };
    assert!(sel.focus(&m, 0).is_some());
    // The cut across the branch: said beside the wires it holds.
    let a = [mid[0] - 30.0, mid[1]];
    let b = [mid[0] + 30.0, mid[1]];
    let cut = crate::profile_cut::cut(&m, 0, a, b);
    assert!(cut.wires.is_empty());
    let said = cut.left_out.unwrap();
    assert!(
        said.contains(NOT_CALCULATED) && said.starts_with("1 wire"),
        "{said}"
    );
    // The tables: the route's rows, none of a section not solved; the
    // strings of a tower shared with a route not worked on say so.
    let rows = TableKind::Sections.rows(&m, 0);
    assert!(
        rows.iter().all(|r| r.key == "S1" || r.key == "S2"),
        "{:?}",
        rows.iter().map(|r| &r.key).collect::<Vec<_>>()
    );
    // Estimates of a field run count the sections a run solves first.
    let spans_of = |m: &Model| -> Vec<(String, String)> {
        m.line.sections[0]
            .points
            .windows(2)
            .map(|w| (w[0].structure.clone(), w[1].structure.clone()))
            .collect()
    };
    let part = crate::magnetic_field::views::piece_stats(&m, &spans_of(&m), 0, true);
    assert_eq!(part.not_worked, 3);
    assert!(part.estimated().contains(NOT_CALCULATED));
    m.ensure_solved(0);
    let all = crate::magnetic_field::views::piece_stats(&m, &spans_of(&m), 0, true);
    assert_eq!((all.not_worked, all.estimated()), (0, String::new()));
    let ratio = part.length / all.length;
    assert!((0.98..1.02).contains(&ratio), "{ratio}");
}

/// The window: the properties of a span not worked on say so, with where
/// to change it; the status bar says the routes the program chose until
/// the user chooses; None ticked is every route on a small line.
#[test]
fn the_window_says_what_is_not_calculated() {
    let mut model = synthetic_project_with("worked-part-window", apart);
    model.set_work_routes(routes(&["main"]));
    forget(&mut model);
    model.routes_chosen_for_you = Some("Working on route main of 2: Versions › Working on…".into());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run_steps(5);
    assert!(
        h.query_by_label("Working on route main of 2: Versions › Working on…")
            .is_some()
    );
    // (Solved beside the window: there first.)
    let t = std::time::Instant::now();
    loop {
        let r = h.state_mut().ready().unwrap();
        if r.model.drawn_up(r.case) {
            break;
        }
        assert!(t.elapsed().as_secs() < 60, "not solved");
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.step();
    }
    {
        let r = h.state_mut().ready().unwrap();
        assert!(!r.model.cases[r.case].ready && r.model.drawn_up(r.case));
        r.select(Selection::Span {
            section: "S3".into(),
            span: 0,
        });
    }
    h.run_steps(5);
    assert!(
        h.query_by_label(
            "S3 not calculated: not worked on: tick its route in Versions › Working on…"
        )
        .is_some()
    );
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.shape("S3", r.case).is_none(), "still not solved");
    r.model.set_work_routes(BTreeSet::new());
    r.refresh_views();
    h.run_steps(5);
    assert!(
        h.query_by_label_contains("Working on route main of 2")
            .is_none()
    );
}

/// Which routes a project opens on: this computer's choice (every route
/// among them, told apart from no choice); a small project every route; a
/// large one the user's working set kept in it, else its first route with
/// wires — never all, said — and only for the window.
#[test]
fn a_large_project_opens_on_one_route() {
    use crate::first_routes::{LARGE, opening};
    use crate::model::ViewPrefs;
    let every = |o: &crate::first_routes::Opening| o.routes.is_empty() && o.said.is_none();
    let small = example();
    assert!(every(&opening(&small, None, None, None, true)));
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 800,
        extent_scale: 0.3,
        ..Default::default()
    })
    .unwrap();
    let line = country.line;
    assert!(line.sections.len() >= LARGE, "{}", line.sections.len());
    let n = line.routes.len();
    assert!(n > 2);
    // No choice yet.
    let first = line.routes[0].id.clone();
    let o = opening(&line, None, None, None, true);
    assert_eq!(o.routes, routes(&[&first]));
    assert_eq!(
        o.said.as_deref(),
        Some(format!("Working on route {first} of {n}: Versions › Working on…").as_str())
    );
    assert!(!o.every);
    // Not for what loads a project without this user's window.
    assert!(every(&opening(&line, None, None, None, false)));
    // The routes the user edits.
    let (a, b) = (line.routes[1].id.clone(), line.routes[2].id.clone());
    let set = routes(&[&a, &b]);
    let o = opening(&line, None, None, Some(&set), true);
    assert_eq!(o.routes, set);
    let said = o.said.unwrap();
    assert!(
        said.contains(&format!("routes {a}, {b} of {n}")) && said.contains("those you edit"),
        "{said}"
    );
    // A working set of routes no longer there: the first route.
    let o = opening(&line, None, None, Some(&routes(&["gone"])), true);
    assert_eq!(o.routes, routes(&[&first]));
    // This computer's choice goes first: a route; every route by hand.
    let prefs = |text: &str| serde_json::from_str::<ViewPrefs>(text).unwrap();
    let o = opening(
        &line,
        None,
        Some(&prefs(&format!(r#"{{"work_routes": ["{b}"]}}"#))),
        Some(&set),
        true,
    );
    assert!(o.routes == routes(&[&b]) && o.said.is_none());
    let o = opening(
        &line,
        None,
        Some(&prefs(r#"{"every_route": true}"#)),
        Some(&set),
        true,
    );
    assert!(every(&o) && o.every);
    // Opened before, no choice of routes made: still none.
    let o = opening(&line, None, Some(&prefs("{}")), None, true);
    assert_eq!(o.routes, routes(&[&first]));
}

/// The choice kept on this computer: every route ticked by hand is kept as
/// such, no choice as none, and a choice of the program as none (said
/// again at the next opening).
#[test]
fn every_route_by_hand_is_not_no_choice() {
    let mut m = synthetic();
    let kept = |m: &Model| serde_json::to_value(m.view_prefs()).unwrap();
    assert!(kept(&m).get("every_route").is_none());
    m.set_work_routes(routes(&["main", "branch"]));
    assert_eq!(kept(&m)["every_route"], true);
    assert!(m.work_routes.is_empty());
    m.set_work_routes(routes(&["main"]));
    assert!(kept(&m).get("every_route").is_none());
    assert_eq!(kept(&m)["work_routes"], serde_json::json!(["main"]));
    m.routes_chosen_for_you = Some("Working on route main of 2: Versions › Working on…".into());
    assert!(
        kept(&m)
            .get("work_routes")
            .is_none_or(|v| v == &serde_json::json!([]))
    );
    assert!(kept(&m).get("every_route").is_none());
}

/// This process' processor time, s (`ps`: to 0.01 s).
fn cpu_seconds() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "cputime=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .split([':', '-'])
        .fold(0.0, |s, x| s * 60.0 + x.parse::<f64>().unwrap_or(0.0))
}

/// Times, on the project `OHL_BENCH_FILE` (a copy: it is edited) with the
/// view of `OHL_BENCH_PREFS` (a JSON file of [`crate::model::ViewPrefs`]:
/// `work_routes`) and the weather cases of `OHL_BENCH_WEATHER`, the opening, the case shown changed, the routes' part
/// made, a tower moved and moved back, each in elapsed and processor
/// seconds (docs/development/performance.md). `OHL_BENCH_CHECK=1`: the
/// routes' results compared with the whole line's, bit for bit.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl OHL_BENCH_PREFS=/path/to/prefs.json \
///   cargo test --release -p ohl-app worked_part_timing -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark: OHL_BENCH_FILE (a copy: it is edited)"]
fn worked_part_timing() {
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    let view = ohl_core::env::var_os("OHL_BENCH_PREFS")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| serde_json::from_str::<crate::model::ViewPrefs>(&t).unwrap());
    let user = ohl_core::env::var("OHL_BENCH_USER").ok();
    let said = std::cell::RefCell::new((std::time::Instant::now(), cpu_seconds()));
    let step = |what: &str| {
        let (t, c) = *said.borrow();
        let now = cpu_seconds();
        println!(
            "{what}: {:.2} s, {:.2} s of processor time",
            t.elapsed().as_secs_f64(),
            now - c
        );
        *said.borrow_mut() = (std::time::Instant::now(), cpu_seconds());
    };
    // The jumpers' cut lengths kept between runs, in a file named only:
    // never this user's own.
    let cuts = ohl_core::env::var_os(ohl_io::cut_file::VARIABLE).is_some();
    if cuts {
        ohl_io::cut_file::begin(None);
    }
    let mut m = model::load(
        Sources {
            file: file.into(),
            point_budget: 0,
            corridor: 60.0,
            view,
            weather: ohl_core::env::var_os("OHL_BENCH_WEATHER").map(Into::into),
            user,
            first_routes: ohl_core::env::var_os("OHL_BENCH_FIRST").is_some(),
            ..Sources::default()
        },
        &|s| eprintln!("  {s}"),
    )
    .unwrap();
    step("opening");
    if cuts {
        ohl_io::cut_file::save();
    }
    println!(
        "{} of {} routes; {:?}",
        m.work_routes.len(),
        m.line.routes.len(),
        m.routes_chosen_for_you
    );
    println!(
        "{} of {} sections calculated, {} in the part",
        m.worked_part()
            .map_or(m.line.sections.len(), |p| p.sections.len()),
        m.line.sections.len(),
        m.worked_part()
            .map_or(m.line.sections.len(), |p| p.line.sections.len()),
    );
    *said.borrow_mut() = (std::time::Instant::now(), cpu_seconds());
    let k = 1.min(m.cases.len() - 1);
    m.ensure_drawn(k);
    step("another weather case");
    m.shown_cases = vec![k];
    if ohl_core::env::var_os("OHL_BENCH_CHECK").is_some() && m.worked_part().is_some() {
        println!("compared: {}", {
            let c = &m.cases[k];
            let part = m.worked_part().unwrap();
            let whole = Solved::as_shown(&m.line, &m.library, c.case.clone());
            for id in part.sections.iter().chain(&part.jumpers) {
                assert_eq!(answers(c, id), answers(&whole, id), "{id}");
            }
            part.sections.len() + part.jumpers.len()
        });
        step("the whole line, compared");
    }
    let scope = m.scope();
    let tower = m
        .line
        .structures
        .iter()
        .find(|s| scope.as_ref().is_none_or(|x| x.structures.contains(&s.id)))
        .unwrap();
    let (id, p) = (tower.id.clone(), tower.position);
    *said.borrow_mut() = (std::time::Instant::now(), cpu_seconds());
    let text = m
        .apply(
            "moved",
            ohl_session::Command::MoveStructure {
                id: id.clone(),
                position: [p[0] + 0.5, p[1], p[2]],
            },
        )
        .unwrap();
    step("an edit (the first)");
    println!("{text}\n{:?}", m.last_edit);
    let part = |m: &Model| m.worked_part().map(|p| p.sections.len());
    part(&m);
    m.preview_move(k, &id, [p[0] + 1.0, p[1], p[2]]);
    step("a step of a drag");
    m.cancel_preview(k, &id);
    step("the drag cancelled");
    let text = m.undo().unwrap();
    step("an edit (undo)");
    println!("{text:?}\n{:?}", m.last_edit);
    let all = m.work_routes.clone();
    if let Some(one) = m.line.routes.iter().find(|r| !all.contains(&r.id)) {
        let mut more = all.clone();
        more.insert(one.id.clone());
        *said.borrow_mut() = (std::time::Instant::now(), cpu_seconds());
        if !all.is_empty() {
            m.set_work_routes(more);
            m.ensure_drawn(k);
            step("one more route ticked");
        }
    }
    let n = m.not_calculated_shown(k).len();
    step("the others' drawing");
    println!("{n} sections drawn as not calculated");
}

/// A country opened on a route worked on keeps what solves its sections
/// together with the part it solved (2026-12-19: before, worked out again
/// at the first route ticked, 0.1 s on a country network): the same as
/// worked out anew, and each other route's part made with it is the one
/// made anew.
#[test]
fn what_is_solved_together_is_kept_from_the_opening() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let ids: Vec<String> = country.line.routes.iter().map(|r| r.id.clone()).collect();
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-worked-part-{}-joined-kept",
        std::process::id()
    )));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("line.ohl.json");
    std::fs::write(&file, serde_json::to_string(&country.line).unwrap()).unwrap();
    let view: crate::model::ViewPrefs =
        serde_json::from_value(serde_json::json!({ "work_routes": [ids[0]] })).unwrap();
    let mut m = model::load(
        Sources {
            file,
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 0,
            corridor: 60.0,
            view: Some(view),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    assert_eq!(m.work_routes, routes(&[&ids[0]]));
    assert!(m.worked_part().is_some());
    let index = ohl_line::index::LineIndex::of(&m.line);
    let kept = m
        .kept
        .worked_joined
        .get(m.line_version, || panic!("not kept from the opening"));
    let anew = crate::worked_part::Joined::of(&m.line, &index);
    assert_eq!(format!("{kept:?}"), format!("{anew:?}"));
    let mut compared = 0;
    for id in &ids[1..] {
        m.set_work_routes(routes(&[id]));
        if let Some(part) = m.worked_part() {
            let on = m.scope().unwrap();
            let anew =
                crate::worked_part::WorkedPart::of(&m.line, &index, &on.sections, &on.jumpers);
            assert!(anew.as_ref() == Some(&*part), "{id}");
            // A check's own part (RunOn) made with what is kept is the
            // one made anew.
            assert!(m.part_for(&index, &m.scope().unwrap()) == anew, "{id}");
            compared += 1;
        }
    }
    assert!(compared > 0);
}

/// The line's lookups kept between the display's scopes
/// ([`Model::line_indexed`], 2026-12-19) answer as the searches through
/// the line after an edit (a section renamed), a structure dragged, an
/// undo and a redo; those of an older version are never used.
#[test]
fn the_kept_lookups_answer_as_the_searches_after_every_change() {
    let mut m = synthetic_project_with("kept-lookups", |_| {});
    // What the line's lookups answer, the objects by their place.
    let answers = |m: &Model| {
        let l = &m.line;
        let place = |p: Option<*const u8>| p.map(|p| p as usize);
        let mut out = String::new();
        for s in &l.structures {
            out += &format!(
                "{:?} {:?}\n",
                place(l.structure(&s.id).map(|x| std::ptr::from_ref(x).cast())),
                l.sections_through(&s.id)
                    .map(|x| std::ptr::from_ref(x) as usize)
                    .collect::<Vec<_>>(),
            );
        }
        for s in &l.sections {
            out += &format!(
                "{:?} {:?}\n",
                place(l.section_by_id(&s.id).map(|x| std::ptr::from_ref(x).cast())),
                s.points
                    .iter()
                    .map(|p| place(l.first_section_at(p).map(|x| std::ptr::from_ref(x).cast())))
                    .collect::<Vec<_>>(),
            );
        }
        for j in &l.jumpers {
            out += &format!(
                "{:?} {:?}\n",
                place(l.jumper_by_id(&j.id).map(|x| std::ptr::from_ref(x).cast())),
                place(l.jumper_section(j).map(|x| std::ptr::from_ref(x).cast())),
            );
        }
        out + &format!("{:?}\n", l.alignment_views())
    };
    let same = |m: &Model, what: &str| {
        let searched = ohl_line::lookups::searched(|| answers(m));
        assert_eq!(m.line_indexed(|| answers(m)), searched, "{what}");
        // Again: from those kept, made at this very version.
        assert_eq!(m.line_indexed(|| answers(m)), searched, "{what} again");
        let (key, kept) = m.kept.lookups.last().unwrap();
        assert_eq!(key.0, m.line_version, "{what}");
        assert!(kept.of(&m.line, m.line_version), "{what}");
        key.0
    };
    let mut versions = vec![same(&m, "opened")];
    let id = m.line.sections[0].id.clone();
    m.apply(
        "renamed",
        ohl_session::Command::Rename {
            kind: ohl_session::Kind::Section,
            new_id: format!("{id}-renamed"),
            id,
        },
    )
    .unwrap();
    versions.push(same(&m, "renamed"));
    let st = m.line.structures[2].id.clone();
    let p = m.line.structure(&st).unwrap().position;
    m.preview_move(0, &st, [p[0] + 30.0, p[1] - 4.0, p[2]]);
    versions.push(same(&m, "dragged"));
    m.undo().unwrap();
    versions.push(same(&m, "undone"));
    m.redo().unwrap();
    versions.push(same(&m, "redone"));
    // A new version at every change: none kept from before is used.
    assert!(versions.windows(2).all(|w| w[1] > w[0]), "{versions:?}");
}
