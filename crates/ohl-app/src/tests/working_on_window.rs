// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: the window Versions › Working on… ([`crate::working_on`]) and
//! the one tick it gives ([`crate::branch_ticks`]): nothing before Apply,
//! changes not committed kept on their branch, routes without the right
//! to edit, the rules of shared towers as with a working set, the choices
//! kept by older builds, the size on small screens; its pictures.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::model::{Model, ViewPrefs};
use crate::working_on::ID;
use ohl_server::Op;
use ohl_session::versions::MAIN;
use ohl_session::{Command, Kind};

fn routes(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

fn op(r: &mut crate::app::Ready, what: &str, op: Op) {
    r.project_op(what, op);
    assert!(!r.status.as_ref().unwrap().1, "{what}: {:?}", r.status);
}

/// The example project with branch *works* over route `branch` (T6 moved on
/// it, not committed) and branch *copy* of every route, main worked on.
fn with_branches(r: &mut crate::app::Ready) {
    op(
        r,
        "committed",
        Op::Commit {
            message: "start".into(),
        },
    );
    op(
        r,
        "works",
        Op::CreateRouteBranch {
            name: "works".into(),
            routes: vec!["branch".into()],
            from: MAIN.into(),
            description: "T6 moved for the new road".into(),
        },
    );
    op(
        r,
        "copy",
        Op::CreateLine {
            name: "copy".into(),
            from: MAIN.into(),
        },
    );
    r.switch_line("works");
    assert!(moved(r, "T6", 1.5));
    r.switch_line(MAIN);
    r.status = None;
}

fn move_command(m: &Model, id: &str, dx: f64) -> Command {
    let p = m.line.structure(id).unwrap().position;
    Command::MoveStructure {
        id: id.into(),
        position: [p[0] + dx, p[1], p[2]],
    }
}

fn moved(r: &mut crate::app::Ready, id: &str, dx: f64) -> bool {
    let command = move_command(&r.model, id, dx);
    r.perform(crate::edit::Action::Command {
        what: format!("{id} moved"),
        command,
    })
}

fn harness(model: Model, size: egui::Vec2) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(size)
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

pub(super) fn open(h: &mut Harness<'_, App>) {
    h.get_by_label("Versions").click();
    h.run_steps(4);
    h.get_by_label("Working on…").click();
    // (What each branch holds not committed is read one branch a frame.)
    h.run_steps(8);
    assert!(h.state_mut().ready().unwrap().working_on.is_some());
}

pub(super) fn rect(h: &Harness<'_, App>) -> egui::Rect {
    egui::AreaState::load(&h.ctx, egui::Id::new(ID))
        .expect("the window is shown")
        .rect()
}

/// The button or row `label` of the window ("route ID": a route's row; the
/// program's tables and menus may name the same).
pub(super) fn in_window<'h>(h: &'h Harness<'_, App>, label: &'h str) -> egui_kittest::Node<'h> {
    let r = rect(h);
    let mut found: Vec<_> = h
        .query_all(egui_kittest::kittest::By::new().predicate(move |n| {
            n.label()
                .or_else(|| n.value())
                .is_some_and(|l| match label.strip_prefix("route ") {
                    Some(id) => l.ends_with(&format!(" ({id})")),
                    None => l == label,
                })
        }))
        .filter(|n| r.expand(1.0).contains_rect(n.rect()))
        .collect();
    assert_eq!(found.len(), 1, "{label:?} in the window");
    found.remove(0)
}

pub(super) fn click(h: &mut Harness<'_, App>, label: &str) {
    in_window(h, label).click();
    h.run_steps(4);
}

/// The background solves asked for so far done.
fn settled(h: &mut Harness<'_, App>) {
    let t = std::time::Instant::now();
    h.run_steps(4);
    while !h.state_mut().ready().unwrap().model.solving.is_empty() {
        assert!(t.elapsed().as_secs() < 120, "not solved in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
}

/// What a window that must change nothing could have changed: the project
/// (its file's tables), the branch, the routes, what is solved and kept.
fn everything(h: &mut Harness<'_, App>) -> String {
    let r = h.state_mut().ready().unwrap();
    let m = &r.model;
    let s = m.session().unwrap();
    let solved: Vec<(bool, usize)> = m.cases.iter().map(|c| (c.ready, c.shapes.len())).collect();
    format!(
        "{:?}",
        (
            m.project_line(),
            s.export(),
            s.lines().unwrap(),
            s.has_uncommitted("works").unwrap(),
            (s.working_sets().clone(), s.stale_routes().unwrap()),
            serde_json::to_string(&m.view_prefs()).unwrap(),
            (m.line_version, m.project_version, solved, m.solving.len()),
            (
                m.other_lines.len(),
                m.other_lines_whole,
                m.hide_other_routes
            ),
        )
    )
}

/// A branch chosen, routes ticked and unticked, branches beside, whole,
/// the others hidden, a route to mark: nothing of it is done before Apply;
/// Escape, Cancel and the cross leave everything as it was.
#[test]
fn nothing_happens_before_apply() {
    let mut h = harness(
        synthetic_project("working-on-nothing"),
        egui::vec2(1400.0, 900.0),
    );
    with_branches(h.state_mut().ready().unwrap());
    {
        let m = &mut h.state_mut().ready().unwrap().model;
        let e = m.editing.as_ref().unwrap();
        e.session
            .mark_stale("tester", &["branch".into()], "T3 moved 1 m")
            .unwrap();
    }
    settled(&mut h);
    let before = everything(&mut h);
    for way in ["Escape", "Cancel", "cross"] {
        open(&mut h);
        // Main: the mark, a route unticked, the copy beside, whole.
        click(&mut h, "Mark up to date");
        click(&mut h, "route main");
        let beside: Vec<egui::Pos2> = h
            .query_all_by_label("show too")
            .map(|n| n.rect().left_center() + egui::vec2(8.0, 0.0))
            .collect();
        // (None on main, the one worked on.)
        assert_eq!(beside.len(), 2);
        h.hover_at(beside[0]);
        h.drag_at(beside[0]);
        h.drop_at(beside[0]);
        h.run_steps(4);
        click(&mut h, "Shown too: whole branches");
        click(&mut h, "Hide the other routes");
        click(&mut h, "works");
        {
            let w = h.state_mut().ready().unwrap().working_on.as_ref().unwrap();
            assert_eq!(w.branch, "works");
            assert_eq!(w.ticks[MAIN], routes(&["branch"]), "main unticked");
            assert_eq!(w.beside.len(), 1);
            assert!(w.whole && w.hide && w.marks.contains_key("branch"));
        }
        assert_eq!(everything(&mut h), before, "{way}: before it");
        match way {
            "Escape" => h.key_press(egui::Key::Escape),
            "Cancel" => in_window(&h, "Cancel").click(),
            _ => h.get_by_label("Close window").click(),
        }
        h.run_steps(4);
        assert!(h.state_mut().ready().unwrap().working_on.is_none(), "{way}");
        assert_eq!(everything(&mut h), before, "{way}: after it");
    }
}

/// Main with a change not committed, another branch chosen: what happens
/// to the change is said before Apply; it stays on main, not committed,
/// and is there again when main is chosen again — as are main's ticks.
#[test]
fn changes_not_committed_stay_on_their_branch() {
    let mut h = harness(
        synthetic_project("working-on-uncommitted"),
        egui::vec2(1400.0, 900.0),
    );
    with_branches(h.state_mut().ready().unwrap());
    assert!(moved(h.state_mut().ready().unwrap(), "T2", 0.7));
    h.run_steps(4);
    let main = h
        .state_mut()
        .ready()
        .unwrap()
        .model
        .session()
        .unwrap()
        .export();
    open(&mut h);
    // Main's ticks: its route main only.
    click(&mut h, "route branch");
    click(&mut h, "works");
    let said = "Apply changes from branch main to works. The 1 change not committed on main stays \
                there.";
    assert!(h.query_by_label(said).is_some());
    click(&mut h, "Apply");
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.working_on.is_none(), "{:?}", r.status);
        let s = r.model.session().unwrap();
        assert_eq!(s.current_line(), "works");
        assert!(s.has_uncommitted(MAIN).unwrap() && s.has_uncommitted("works").unwrap());
        let text = serde_json::to_string(s.line_named(MAIN).unwrap()).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            serde_json::from_str::<serde_json::Value>(&serde_json::to_string(&main).unwrap())
                .unwrap()
        );
        assert_eq!(r.model.branch_ticks[MAIN].routes, routes(&["main"]));
    }
    // Back: the change and the ticks are there.
    open(&mut h);
    click(&mut h, "main");
    assert_eq!(
        h.state_mut()
            .ready()
            .unwrap()
            .working_on
            .as_ref()
            .unwrap()
            .ticks[MAIN],
        routes(&["main"])
    );
    click(&mut h, "Apply");
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.project_line(), MAIN);
    assert_eq!(r.model.work_routes, routes(&["main"]));
    assert_eq!(r.model.working_set(), Some(routes(&["main"])));
    assert_eq!(
        format!("{:?}", r.model.session().unwrap().export()),
        format!("{main:?}")
    );
}

/// A route the user may not edit has a lock and its reason; ticked it is
/// calculated, its edit is refused by the project and not offered.
#[test]
fn a_route_without_the_right_to_edit_is_calculated_only() {
    let mut h = harness(
        synthetic_project("working-on-locks"),
        egui::vec2(1400.0, 900.0),
    );
    with_branches(h.state_mut().ready().unwrap());
    open(&mut h);
    click(&mut h, "works");
    // (Coming with every route worked on: every route ticked.)
    assert!(
        h.query_by_label_contains("2 of 2 routes calculated, 1 of them editable")
            .is_some()
    );
    click(&mut h, "Apply");
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.working_on().is_none(), "both calculated");
    r.model.ensure_drawn(r.case);
    assert!(r.model.shape("S1", r.case).is_some(), "main's section");
    let before = r.model.session().unwrap().export();
    assert!(!moved(r, "T1", 1.0), "main's tower");
    assert!(r.model.route_asked.is_none(), "no tick helps");
    assert_eq!(r.model.session().unwrap().export(), before);
    assert!(moved(r, "T6", 1.0), "{:?}", r.status);
    // Who may edit what, by user.
    op(
        r,
        "designer",
        Op::SetUser {
            name: "dora".into(),
            role: ohl_session::Role::Designer,
        },
    );
    op(
        r,
        "viewer",
        Op::SetUser {
            name: "vic".into(),
            role: ohl_session::Role::Viewer,
        },
    );
    op(
        r,
        "protected",
        Op::ProtectBranch {
            name: MAIN.into(),
            protected: true,
        },
    );
    let may = |r: &crate::app::Ready| -> BTreeMap<String, crate::branch_ticks::MayEdit> {
        r.model
            .session()
            .unwrap()
            .lines()
            .unwrap()
            .iter()
            .map(|l| (l.name.clone(), r.model.may_edit(l)))
            .collect()
    };
    let admin = may(r);
    assert!(admin[MAIN].lock("main").is_none() && admin["works"].lock("branch").is_none());
    assert!(
        admin["works"]
            .lock("main")
            .unwrap()
            .contains("does not cover")
    );
    r.model.editing.as_mut().unwrap().user = "dora".into();
    let dora = may(r);
    assert!(dora[MAIN].lock("main").unwrap().starts_with("protected"));
    assert!(
        dora["works"]
            .lock("branch")
            .unwrap()
            .starts_with("tester's branch")
    );
    assert!(dora["copy"].lock("main").is_none());
    // What is locked is what the project refuses, and nothing is written
    // for her where she cannot edit.
    assert!(!moved(r, "T6", 1.0));
    r.switch_line(MAIN);
    assert!(!moved(r, "T2", 1.0));
    r.model.tick_routes(&routes(&["main"])).unwrap();
    assert_eq!(r.model.work_routes, routes(&["main"]));
    assert!(r.model.session().unwrap().working_set("dora").is_none());
}

/// The edits refused and the routes marked out of date with the routes
/// ticked are the working set's of before, for the same reasons: what was View ›
/// Editable routes is this tick.
#[test]
fn the_rules_of_shared_towers_are_the_working_sets() {
    let set = routes(&["main"]);
    let mut kept = synthetic_project("working-on-rules-before");
    kept.set_working_set(Some(set.clone())).unwrap();
    let mut ticked = synthetic_project("working-on-rules-now");
    ticked.tick_routes(&set).unwrap();
    assert_eq!(ticked.working_set(), Some(set));
    let structure = |m: &Model, id: &str, f: &dyn Fn(&mut ohl_line::Structure)| {
        let mut s = m.stored_line().unwrap().structure(id).unwrap().clone();
        f(&mut s);
        Command::Put {
            kind: Kind::Structure,
            value: serde_json::to_value(&s).unwrap(),
            id: id.into(),
            ord: None,
        }
    };
    type Edit = Box<dyn Fn(&Model) -> Command>;
    let edits: Vec<Edit> = vec![
        // The other route's own tower, the shared one, the own.
        Box::new(|m| move_command(m, "T6", 1.0)),
        Box::new(|m| move_command(m, "T3", 1.0)),
        Box::new(|m| move_command(m, "T1", 1.0)),
        Box::new(move |m| structure(m, "T3", &|s| s.position[2] += 0.5)),
        Box::new(move |m| structure(m, "T3", &|s| s.strings.retain(|x| x.label != "SJ"))),
        Box::new(|_| Command::Delete {
            kind: Kind::Section,
            id: "S3".into(),
            confirm: true,
        }),
        Box::new(|_| Command::Delete {
            kind: Kind::Structure,
            id: "T3".into(),
            confirm: true,
        }),
    ];
    let (mut refused, mut made) = (0, 0);
    for (k, edit) in edits.iter().enumerate() {
        let run = |m: &mut Model| {
            let c = edit(m);
            // (The message ends with how long it took.)
            // (A set given without the ticks calls it a route not edited.)
            m.apply("edit", c).map(|_| ()).map_err(|e| {
                e.to_string().replace(
                    "not a route you edit (Versions › Working on…)",
                    "not ticked in Versions › Working on…",
                )
            })
        };
        let (a, b) = (run(&mut kept), run(&mut ticked));
        assert_eq!(a, b, "edit {k}");
        if a.is_ok() {
            made += 1
        } else {
            refused += 1
        }
        let stale = |m: &Model| serde_json::to_string(&m.stale_routes()).unwrap();
        assert_eq!(stale(&kept), stale(&ticked), "edit {k}");
        assert_eq!(
            kept.session().unwrap().export(),
            ticked.session().unwrap().export()
        );
    }
    assert!(refused >= 2 && made >= 2, "{refused} refused, {made} made");
    assert!(kept.stale_routes().contains_key("branch"));
}

/// An edit asked on a route not ticked: not made, the message offers the
/// route; Cancel leaves all, *Work on this route too* ticks it (kept in
/// the project too), and the edit asked again is made.
#[test]
fn an_edit_on_a_route_not_ticked_offers_the_route() {
    let mut h = harness(
        synthetic_project("working-on-asked"),
        egui::vec2(1400.0, 900.0),
    );
    h.state_mut()
        .ready()
        .unwrap()
        .model
        .tick_routes(&routes(&["main"]))
        .unwrap();
    for accept in [false, true] {
        let r = h.state_mut().ready().unwrap();
        let before = r.model.session().unwrap().export();
        assert!(!moved(r, "T6", 1.0));
        h.run_steps(3);
        assert!(
            h.query_by_label("Not done: it belongs to route branch, which you have not ticked.")
                .is_some()
        );
        // Said once: no red line in the status bar while it is open; the
        // message kept has the window's words.
        let said = h.state_mut().ready().unwrap().status.clone().unwrap().0;
        assert!(
            said.starts_with("not done: ")
                && said.contains("not ticked in Versions › Working on…")
                && !said.contains("working set"),
            "{said}"
        );
        assert!(h.query_by_label_contains("not done: ").is_none(), "{said}");
        if accept {
            h.get_by_label("Work on this route too").click();
        } else {
            h.key_press(egui::Key::Escape);
        }
        h.run_steps(4);
        let r = h.state_mut().ready().unwrap();
        assert!(r.model.route_asked.is_none());
        assert!(r.status.as_ref().is_none_or(|(_, error)| !error));
        assert_eq!(
            r.model.session().unwrap().export(),
            before,
            "not made by itself"
        );
        assert_eq!(r.model.working_on().is_none(), accept);
        assert_eq!(r.model.working_set().is_none(), accept);
        assert_eq!(moved(r, "T6", 1.0), accept);
        r.model.route_asked = None;
    }
}

/// Ticked only (off at opening): the routes ticked; All, None and Invert
/// act on them; one unticked there stays in the list, to be ticked again;
/// another branch chosen shows its own.
#[test]
fn ticked_only_shows_the_choice() {
    let mut h = harness(
        synthetic_project("working-on-ticked-only"),
        egui::vec2(1400.0, 900.0),
    );
    with_branches(h.state_mut().ready().unwrap());
    open(&mut h);
    let listed = |h: &Harness<'_, App>| {
        let window = rect(h);
        ["(main)", "(branch)"].map(|id| {
            h.query_all(egui_kittest::kittest::By::new().predicate(move |n| {
                n.label()
                    .or_else(|| n.value())
                    .is_some_and(|l| l.ends_with(id))
            }))
            .any(|n| window.contains_rect(n.rect()))
        })
    };
    assert_eq!(listed(&h), [true, true]);
    click(&mut h, "route main");
    click(&mut h, "Ticked only");
    assert_eq!(listed(&h), [false, true]);
    assert!(h.query_by_label("1 of 2 shown").is_some());
    let ticked = |h: &mut Harness<'_, App>| {
        let w = h.state_mut().ready().unwrap().working_on.as_ref().unwrap();
        w.ticks[&w.branch].clone()
    };
    for (what, then) in [
        ("None", vec![]),
        ("Invert", vec!["branch"]),
        ("route branch", vec![]),
        ("All", vec!["branch"]),
    ] {
        click(&mut h, what);
        assert_eq!(ticked(&mut h), routes(&then), "{what}");
        assert_eq!(listed(&h), [false, true], "{what}");
    }
    click(&mut h, "Ticked only");
    assert_eq!(listed(&h), [true, true]);
    click(&mut h, "Cancel");
    open(&mut h);
    assert_eq!(listed(&h), [true, true], "off again");
}

/// On a branch over two routes, one ticked: an edit of the other's own
/// tower is asked about by the same rules, though the project would let
/// the branch make it; the project's working set (main's) is not touched.
#[test]
fn a_branch_over_routes_asks_for_a_covered_route_too() {
    let mut h = harness(
        synthetic_project("working-on-covered"),
        egui::vec2(1400.0, 900.0),
    );
    let r = h.state_mut().ready().unwrap();
    r.model.tick_routes(&routes(&["main"])).unwrap();
    op(
        r,
        "committed",
        Op::Commit {
            message: "start".into(),
        },
    );
    op(
        r,
        "both",
        Op::CreateRouteBranch {
            name: "both".into(),
            routes: vec!["main".into(), "branch".into()],
            from: MAIN.into(),
            description: String::new(),
        },
    );
    r.switch_line("both");
    assert!(r.model.working_on().is_none(), "the routes it covers");
    r.model.tick_routes(&routes(&["main"])).unwrap();
    assert!(!moved(r, "T6", 1.0));
    assert_eq!(
        r.model.route_asked.take().unwrap().routes,
        routes(&["branch"])
    );
    assert!(moved(r, "T1", 1.0), "{:?}", r.status);
    r.model.work_on_too(&routes(&["branch"])).unwrap();
    assert!(moved(r, "T6", 1.0), "{:?}", r.status);
    assert_eq!(r.model.working_set(), Some(routes(&["main"])), "main's");
}

/// The edits a route not ticked must refuse, one for each way to change
/// what is on it: a field of the properties or a table (the object put),
/// a move by the window, the mouse or a pasted position, a point of its
/// alignment moved or added, its wire's tension, its tower or wire
/// deleted or renamed, several objects at once of which one is on a ticked
/// route.
fn on_the_other_route(m: &Model) -> Vec<(&'static str, Command)> {
    let line = m.stored_line().unwrap();
    let put = |s: &ohl_line::Structure| Command::Put {
        kind: Kind::Structure,
        id: s.id.clone(),
        value: serde_json::to_value(s).unwrap(),
        ord: None,
    };
    let mut raised = line.structure("T6").unwrap().clone();
    raised.position[2] += 0.5;
    let section = line.section_by_id("S3").unwrap();
    let mut wire = section.clone();
    wire.circuit_name = "renamed".into();
    let at = line.alignment_points.iter().find(|p| p.id == "P5").unwrap();
    vec![
        ("a tower's field", put(&raised)),
        ("a tower moved", move_command(m, "T6", 1.0)),
        (
            "a wire's field",
            Command::Put {
                kind: Kind::Section,
                id: "S3".into(),
                value: serde_json::to_value(&wire).unwrap(),
                ord: None,
            },
        ),
        (
            "a wire's tension",
            Command::SetStringing {
                section: "S3".into(),
                stringing: line.section_by_id("S1").unwrap().stringing.clone(),
            },
        ),
        (
            "an alignment point moved",
            Command::MoveAlignmentPoint {
                route: "branch".into(),
                index: 2,
                position: [at.position[0] + 5.0, at.position[1], at.position[2]],
            },
        ),
        (
            "a tower deleted",
            Command::Delete {
                kind: Kind::Structure,
                id: "T6".into(),
                confirm: true,
            },
        ),
        (
            "a wire deleted",
            Command::Delete {
                kind: Kind::Section,
                id: "S3".into(),
                confirm: true,
            },
        ),
        (
            "a tower renamed",
            Command::Rename {
                kind: Kind::Structure,
                id: "T6".into(),
                new_id: "T60".into(),
            },
        ),
        (
            "several, one of them its own",
            Command::Batch {
                commands: vec![move_command(m, "T1", 1.0), put(&raised)],
            },
        ),
    ]
}

/// A route not ticked stays as it is whatever way an edit starts, with
/// the working set of a branch of every route and with the ticks of a
/// branch over some routes: every command, the undo and the redo of an
/// edit made while it was ticked, and a tower being moved shown back where
/// it stands when the move is refused (before 2026-12-17: on a branch over
/// routes an undo changed the route, and the tower stayed drawn where it
/// was dragged).
#[test]
fn a_route_not_ticked_is_not_changed_by_any_way_round() {
    for over_routes in [false, true] {
        let mut h = harness(
            synthetic_project(&format!("working-on-ways-round-{over_routes}")),
            egui::vec2(1400.0, 900.0),
        );
        let r = h.state_mut().ready().unwrap();
        if over_routes {
            op(
                r,
                "committed",
                Op::Commit {
                    message: "start".into(),
                },
            );
            op(
                r,
                "both",
                Op::CreateRouteBranch {
                    name: "both".into(),
                    routes: vec!["main".into(), "branch".into()],
                    from: MAIN.into(),
                    description: String::new(),
                },
            );
            r.switch_line("both");
        }
        r.model.tick_routes(&routes(&["main", "branch"])).unwrap();
        // Made while it is ticked, then undone: both to be gone back on.
        assert!(moved(r, "T6", 1.0), "{:?}", r.status);
        r.model.tick_routes(&routes(&["main"])).unwrap();
        let kept = |r: &crate::app::Ready| r.model.session().unwrap().export();
        let before = kept(r);
        for (what, command) in on_the_other_route(&r.model) {
            let made = r.perform(crate::edit::Action::Command {
                what: what.into(),
                command,
            });
            assert!(!made, "{what} ({over_routes}): {:?}", r.status);
            assert_eq!(kept(r), before, "{what} ({over_routes})");
            r.model.route_asked = None;
        }
        assert!(
            !r.perform(crate::edit::Action::Undo),
            "{over_routes}: {:?}",
            r.status
        );
        assert_eq!(kept(r), before, "the undo ({over_routes})");
        // Ticked again: undone; not ticked: not redone.
        r.model.tick_routes(&routes(&["main", "branch"])).unwrap();
        assert!(r.perform(crate::edit::Action::Undo), "{:?}", r.status);
        r.model.tick_routes(&routes(&["main"])).unwrap();
        let before = kept(r);
        assert!(
            !r.perform(crate::edit::Action::Redo),
            "{over_routes}: {:?}",
            r.status
        );
        assert_eq!(kept(r), before, "the redo ({over_routes})");
        // Moved by the mouse or the Move window: shown there meanwhile,
        // back when it is refused.
        let at = r.model.line.structure("T6").unwrap().position;
        let there = [at[0] + 3.0, at[1], at[2]];
        r.perform(crate::edit::Action::PreviewMove {
            id: "T6".into(),
            position: there,
        });
        assert!(!r.perform(crate::edit::Action::Move {
            id: "T6".into(),
            position: there,
        }));
        assert_eq!(r.model.line.structure("T6").unwrap().position, at);
        assert_eq!(kept(r), before, "a move refused ({over_routes})");
        // What is ticked is edited as before.
        assert!(moved(r, "T1", 1.0), "{:?}", r.status);
        assert!(r.perform(crate::edit::Action::Undo), "{:?}", r.status);
    }
}

/// What is ticked is not what a check or a sheet covers: each solves the
/// whole line first (the tick here is the window's, edited too).
#[test]
fn a_check_solves_what_it_covers_whatever_is_ticked() {
    let mut h = harness(
        synthetic_project_with("working-on-checks", |l| {
            l.sections
                .iter_mut()
                .find(|s| s.id == "S3")
                .unwrap()
                .points
                .remove(0);
            l.jumpers.clear();
            l.spacers.clear();
        }),
        egui::vec2(1400.0, 900.0),
    );
    open(&mut h);
    click(&mut h, "route branch");
    click(&mut h, "Apply");
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.work_routes, routes(&["main"]));
    assert!(r.model.worked_part().is_some(), "calculated in part");
    let k = 1;
    let case = r.model.cases[k].case.clone();
    r.model.cases[k] = crate::model::Solved::pending(case).into();
    r.model.whole_wanted.clear();
    r.model.ensure_drawn(k);
    assert!(!r.model.cases[k].ready, "calculated in part");
    assert!(r.model.cases[k].shapes.iter().all(|s| s.section != "S3"));
    let w = crate::drawings::DrawingsWindow {
        route: Some(0),
        out: Some(std::env::temp_dir()),
        ..Default::default()
    };
    assert!(
        crate::drawings::Input::new(&r.model, k, &w).is_err(),
        "a sheet waits for the whole line"
    );
    r.model.ensure_solved(k);
    assert!(r.model.cases[k].ready);
    let whole = crate::model::Solved::as_shown(
        &r.model.line,
        &r.model.library,
        r.model.cases[k].case.clone(),
    );
    assert_eq!(
        format!("{:?}", r.model.cases[k].shapes),
        format!("{:?}", whole.shapes)
    );
    assert!(whole.shapes.iter().any(|s| s.section == "S3"));
}

/// The project at `path` opened with `view` kept on this computer.
fn opened_with(path: &std::path::Path, view: Option<ViewPrefs>) -> Model {
    crate::model::load(
        crate::model::Sources {
            file: path.to_owned(),
            library: Some(root().join("libraries/cables")),
            point_budget: 0,
            corridor: 60.0,
            user: Some("tester".into()),
            view,
            first_routes: true,
            ..Default::default()
        },
        &|_| {},
    )
    .unwrap()
}

fn prefs(text: &str) -> ViewPrefs {
    serde_json::from_str(text).unwrap()
}

/// Two sets kept by an older build — calculated on this computer, edited
/// in the project —: both as they were, said in the window; made one by
/// Apply only. Then kept per branch, read again; a set changed elsewhere
/// since goes first.
#[test]
fn older_choices_are_read_once_and_not_lost() {
    let mut m = synthetic_project("working-on-older");
    let path = m.sources.file.clone();
    m.set_working_set(Some(routes(&["branch"]))).unwrap();
    drop(m);
    let old = prefs(r#"{"work_routes": ["main"], "hide_other_routes": true}"#);
    let m = opened_with(&path, Some(old));
    assert_eq!(m.work_routes, routes(&["main"]));
    assert_eq!(m.working_set(), Some(routes(&["branch"])));
    assert!(m.hide_other_routes && !m.ticks_edit);
    let mut h = harness(m, egui::vec2(1400.0, 900.0));
    open(&mut h);
    assert!(
        h.query_by_label(
            "Until now you edit only branch: Apply makes the ticked routes the ones you edit."
        )
        .is_some()
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    let set = |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().model.working_set();
    assert_eq!(set(&mut h), Some(routes(&["branch"])));
    open(&mut h);
    click(&mut h, "Apply");
    assert_eq!(set(&mut h), Some(routes(&["main"])));
    let kept = h.state_mut().ready().unwrap().model.view_prefs();
    // (The older key is still written: an older build reads it.)
    assert_eq!(kept.work_routes, ["main"]);
    assert!(kept.branch_ticks[MAIN].edit);
    drop(h);
    // As kept; then a working set changed elsewhere.
    let mut m = opened_with(&path, Some(kept.clone()));
    assert!(m.ticks_edit && m.work_routes == routes(&["main"]));
    m.set_working_set(Some(routes(&["branch"]))).unwrap();
    drop(m);
    let mut m = opened_with(&path, Some(kept.clone()));
    assert_eq!(m.work_routes, routes(&["branch"]));
    m.set_working_set(None).unwrap();
    drop(m);
    let m = opened_with(&path, Some(kept));
    assert!(m.working_on().is_none());
    drop(m);
    // No view kept, a working set in the project: it is opened on, said.
    let mut m = opened_with(&path, None);
    assert!(m.working_on().is_none() && m.routes_chosen_for_you.is_none());
    m.set_working_set(Some(routes(&["branch"]))).unwrap();
    drop(m);
    let m = opened_with(&path, None);
    assert_eq!(m.work_routes, routes(&["branch"]));
    assert!(m.routes_chosen_for_you.unwrap().contains("those you edit"));
}

/// One branch, one route: nothing to choose, nothing asked, nothing kept,
/// everything solved and edited as ever.
#[test]
fn one_branch_and_one_route_behave_as_before() {
    let m = synthetic_project_with("working-on-one", |l| {
        l.routes.retain(|r| r.id == "main");
        l.alignments.retain(|a| a.id == "main");
        for s in &mut l.structures {
            s.routes = Vec::new();
        }
    });
    let n = m.line.routes.len();
    assert_eq!(n, 1);
    let mut h = harness(m, egui::vec2(1400.0, 900.0));
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.worked_part().is_none() && r.model.routes_chosen_for_you.is_none());
    let kept = serde_json::to_value(r.model.view_prefs()).unwrap();
    for key in ["branch_ticks", "every_route", "work_routes"] {
        assert!(kept.get(key).is_none(), "{key}");
    }
    assert!(moved(r, "T2", 0.5), "{:?}", r.status);
    assert!(r.model.route_asked.is_none());
    open(&mut h);
    assert!(
        h.query_by_label("One branch and one route: nothing to choose.")
            .is_some()
    );
    // The lines on the ground from the outermost conductors: said that
    // every route is calculated whatever is ticked.
    let whatever = "Every route is calculated whatever is ticked: the lines on the ground follow \
                    the outermost conductors.";
    assert!(h.query_by_label(whatever).is_none());
    let lines = &mut h.state_mut().ready().unwrap().model.ground_lines;
    let before = lines.clone();
    lines.on = true;
    lines.from = crate::ground_lines::From::OutermostConductor;
    h.run_steps(3);
    assert!(h.query_by_label(whatever).is_some());
    h.state_mut().ready().unwrap().model.ground_lines = before;
    click(&mut h, "Apply");
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.working_set().is_none() && r.model.worked_part().is_none());
    assert!(moved(r, "T2", -0.5), "{:?}", r.status);
}

/// Apply: the branches beside, the marks, the others hidden, and no route
/// ticked is refused with its reason.
#[test]
fn apply_does_what_the_window_says() {
    let mut h = harness(
        synthetic_project("working-on-apply"),
        egui::vec2(1400.0, 900.0),
    );
    with_branches(h.state_mut().ready().unwrap());
    {
        let m = &h.state_mut().ready().unwrap().model;
        let e = m.editing.as_ref().unwrap();
        e.session
            .mark_stale("tester", &["branch".into()], "T3 moved 1 m")
            .unwrap();
    }
    open(&mut h);
    click(&mut h, "None");
    click(&mut h, "Apply");
    assert!(
        h.state_mut().ready().unwrap().working_on.is_some(),
        "greyed: no route ticked"
    );
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state_mut().ready().unwrap().working_on.is_some());
    click(&mut h, "All");
    click(&mut h, "Mark up to date");
    click(&mut h, "Hide the other routes");
    h.state_mut()
        .ready()
        .unwrap()
        .working_on
        .as_mut()
        .unwrap()
        .beside
        .insert("works".into());
    h.key_press(egui::Key::Enter);
    // (Looked at frame by frame: a weather case solved meanwhile is said in
    // its place.)
    let mut said = Vec::new();
    for _ in 0..4 {
        h.step();
        said.extend(h.state_mut().ready().unwrap().status.clone());
    }
    let r = h.state_mut().ready().unwrap();
    assert!(r.working_on.is_none());
    let done = ("Working on branch main: 2 of 2 routes".to_owned(), false);
    assert!(said.contains(&done), "{said:?}");
    assert!(r.model.every_route && r.model.hide_other_routes);
    assert!(r.model.stale_routes().is_empty());
    assert_eq!(r.model.other_lines[0].name, "works");
    // Taken away again; while it is open a branch over routes keeps its
    // name, another one is renamed and one deleted.
    open(&mut h);
    let rename = |h: &mut Harness<'_, App>, from: &str, to: &str| {
        h.state_mut().ready().unwrap().lines_window =
            Some(crate::project_lines::LinesWindow::Rename {
                from: from.into(),
                to: to.into(),
            });
        h.run_steps(3);
        h.get_by_label("Rename").click();
        h.run_steps(8);
    };
    rename(&mut h, "works", "works 2");
    let r = h.state_mut().ready().unwrap();
    let (said, refused) = r.status.clone().unwrap();
    assert!(refused && said.contains("keeps its name"), "{said}");
    assert!(r.lines_window.is_some());
    let beside = &mut r.working_on.as_mut().unwrap().beside;
    assert!(beside.contains("works"));
    beside.insert("copy".into());
    rename(&mut h, "copy", "copy 2");
    let r = h.state_mut().ready().unwrap();
    assert!(r.lines_window.is_none(), "back to Working on");
    assert!(r.working_on.as_mut().unwrap().beside.remove("copy 2"));
    r.lines_window = Some(crate::project_lines::LinesWindow::Delete("works".into()));
    h.run_steps(3);
    // Escape closes that window only.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    assert!(r.lines_window.is_none() && r.working_on.is_some());
    r.lines_window = Some(crate::project_lines::LinesWindow::Delete("works".into()));
    h.run_steps(3);
    h.get_by_label("Delete").click();
    h.run_steps(8);
    let r = h.state_mut().ready().unwrap();
    assert!(r.working_on.as_ref().unwrap().beside.is_empty());
    assert!(r.model.other_lines.is_empty());
    click(&mut h, "Apply");
    assert!(h.state_mut().ready().unwrap().working_on.is_none());
}

/// A synthetic network (invented) of 154 routes: the country's lines cut
/// into shorter ones.
fn many_routes(name: &str) -> Model {
    const ROUTES: usize = 154;
    synthetic_project_unsolved(name, |line| {
        let mut country = ohl_synth::country(&ohl_synth::Settings {
            pylons: 2_750,
            extent_scale: 0.48,
            ..Default::default()
        })
        .unwrap()
        .line;
        let on = country.structure_routes();
        let mut of: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for s in &country.structures {
            for r in on.get(&s.id).into_iter().flatten() {
                of.entry(r.clone()).or_default().push(s.id.clone());
            }
        }
        // As many pieces of each line as make the routes asked for.
        let total: usize = of.values().map(Vec::len).sum();
        let (mut seen, mut cut) = (0, 0);
        let mut piece: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut first: BTreeMap<String, String> = BTreeMap::new();
        let mut made = Vec::new();
        for (r, towers) in &of {
            seen += towers.len();
            let pieces = ((seen * ROUTES).div_ceil(total) - cut).max(1);
            cut += pieces;
            for (k, t) in towers.iter().enumerate() {
                let n = made.len() + k * pieces / towers.len();
                piece
                    .entry(t.clone())
                    .or_default()
                    .push(format!("{:03}", n + 1));
            }
            first.insert(r.clone(), format!("{:03}", made.len() + 1));
            for k in 0..pieces {
                let mut x = country.routes.iter().find(|x| &x.id == r).unwrap().clone();
                x.id = format!("{:03}", made.len() + 1);
                x.name = format!("{} part {}", x.name, k + 1);
                made.push(x);
            }
        }
        country.routes = made;
        for s in &mut country.structures {
            s.routes = piece.remove(&s.id).unwrap_or_default();
        }
        for a in &mut country.alignments {
            a.route = first[&a.route].clone();
        }
        *line = country;
    })
}

/// The sizes the window must be usable at, in points: 1280 × 720,
/// 1920 × 1080, and both at a UI scale of 150 %.
const SIZES: [(&str, egui::Vec2, f32); 4] = [
    ("1280x720", egui::vec2(1280.0, 720.0), 1.0),
    ("1920x1080", egui::vec2(1920.0, 1080.0), 1.0),
    (
        "1280x720-at-150",
        egui::vec2(1280.0 / 1.5, 720.0 / 1.5),
        1.5,
    ),
    (
        "1920x1080-at-150",
        egui::vec2(1920.0 / 1.5, 1080.0 / 1.5),
        1.5,
    ),
];

/// Whole on the screen at every size, the foot in it, the routes
/// scrolled.
#[test]
fn the_window_stays_on_the_screen() {
    let mut model = Some(many_routes("working-on-sizes"));
    let path = model.as_ref().unwrap().sources.file.clone();
    for (name, size, _) in SIZES {
        let m = model.take().unwrap_or_else(|| opened_with(&path, None));
        let n = m.line.routes.len();
        assert_eq!(n, 154);
        let mut h = Harness::builder()
            .with_size(size)
            .build_eframe(|_| App::with_model(m, None));
        h.run_steps(5);
        h.state_mut().ready().unwrap().open_working_on();
        h.run_steps(8);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let r = rect(&h);
        assert!(screen.contains_rect(r), "{name}: {r:?} in {screen:?}");
        assert!(
            r.width() >= (size.x * 0.65).min(800.0) && r.height() >= (size.y * 0.6).min(440.0),
            "{name}: big enough, {r:?}"
        );
        for button in ["Apply", "Cancel"] {
            in_window(&h, button);
        }
        let rows = h
            .query_all_by_role(egui::accesskit::Role::CheckBox)
            .filter(|b| r.contains_rect(b.rect()) && b.rect().width() > 200.0)
            .count();
        assert!((8..n).contains(&rows), "{name}: {rows} rows in sight");
    }
}

/// The pictures (`OHL_RENDER_PNG`, a GPU, `USER=tester`): the window with
/// 154 routes and several branches at every size, searched, with changes
/// not committed and a switch; the message on a route not ticked.
#[test]
fn working_on_window_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = std::path::PathBuf::from(dir);
    let mut model = Some(many_routes("working-on-pictures"));
    let path = model.as_ref().unwrap().sources.file.clone();
    let shot = |h: &mut Harness<'_, App>, name: &str| {
        h.run_steps(8);
        let image = h.render().expect("renders");
        crate::write_png(
            &dir.join(format!("{name}.png")),
            image.width(),
            image.height(),
            image.as_raw(),
        )
        .unwrap();
    };
    for (k, (name, size, scale)) in SIZES.into_iter().enumerate() {
        let m = model.take().unwrap_or_else(|| opened_with(&path, None));
        let mut h = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(scale)
            .wgpu()
            .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
        h.run_steps(5);
        if k == 0 {
            let r = h.state_mut().ready().unwrap();
            println!("{} routes", r.model.line.routes.len());
            set_up(r);
        }
        {
            let r = h.state_mut().ready().unwrap();
            let some: BTreeSet<String> =
                route_names(&r.model).into_iter().skip(2).take(12).collect();
            r.model.tick_routes(&some).unwrap();
            r.refresh_views();
        }
        h.run_steps(5);
        h.state_mut().ready().unwrap().open_working_on();
        shot(&mut h, &format!("{}-window-{name}", k + 1));
        if k == 1 {
            // Another branch chosen, a branch beside, a search.
            h.get_by_label("street works").click();
            h.run_steps(3);
            // One of the others ticked: calculated, not edited.
            {
                let r = h.state_mut().ready().unwrap();
                let more: Vec<String> = route_names(&r.model).into_iter().skip(4).take(3).collect();
                let w = r.working_on.as_mut().unwrap();
                w.ticks.get_mut("street works").unwrap().extend(more);
            }
            shot(&mut h, "5-another-branch-chosen");
            h.get_by_label("main").click();
            h.run_steps(3);
            h.get_by_label("Ticked only").click();
            shot(&mut h, "8-ticked-only");
            h.get_by_label("Ticked only").click();
            h.run_steps(3);
            h.state_mut()
                .ready()
                .unwrap()
                .working_on
                .as_mut()
                .unwrap()
                .search = "380".into();
            shot(&mut h, "6-searched");
            h.key_press(egui::Key::Escape);
            h.run_steps(4);
            // An edit on a route not ticked.
            let r = h.state_mut().ready().unwrap();
            let id = own_tower(&r.model, 40);
            assert!(!moved(r, &id, 1.0));
            shot(&mut h, "7-a-route-not-ticked");
        }
    }
}

fn route_names(m: &Model) -> Vec<String> {
    m.line.routes.iter().map(|r| r.id.clone()).collect()
}

/// A tower of one route only, of the routes from the `from`th on.
fn own_tower(m: &Model, from: usize) -> String {
    let names = route_names(m);
    let of = m.routes_of();
    of.structures
        .iter()
        .find(|(_, rs)| rs.len() == 1 && names[from..].contains(&rs[0]))
        .map(|(id, _)| id.clone())
        .unwrap()
}

/// Branches of several kinds, changes not committed, routes out of date.
fn set_up(r: &mut crate::app::Ready) {
    let names = route_names(&r.model);
    op(
        r,
        "committed",
        Op::Commit {
            message: "start".into(),
        },
    );
    for (name, from, n) in [
        ("street works", 2, 2),
        ("new conductor, stage 1", 5, 6),
        ("storm repair", 20, 1),
    ] {
        op(
            r,
            name,
            Op::CreateRouteBranch {
                name: name.into(),
                routes: names[from..from + n].to_vec(),
                from: MAIN.into(),
                description: String::new(),
            },
        );
    }
    op(
        r,
        "copy",
        Op::CreateLine {
            name: "variant of every route".into(),
            from: MAIN.into(),
        },
    );
    let id = own_tower(&r.model, 3);
    assert!(moved(r, &id, 0.5), "{:?}", r.status);
    let e = r.model.editing.as_ref().unwrap();
    e.session
        .mark_stale("ana", &[names[4].clone()], "a tower moved 0.80 m")
        .unwrap();
}

/// On a large line the part of the line the routes ticked need is made
/// off the window's thread after Apply (2026-12-20): Apply waits for it
/// (greyed, said), then is done; the part worked on is the one made on
/// the window's thread, to the bit, and the routes those ticked.
#[test]
fn apply_waits_for_the_part_made_off_the_windows_thread() {
    let m = super::country_view::country("working-on-off-thread", 300);
    let ids: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    let mut h = harness(m, egui::vec2(1400.0, 900.0));
    settled(&mut h);
    crate::off_thread::set_always(true);
    open(&mut h);
    let ticked: BTreeSet<String> = [ids[1].clone(), ids[2].clone()].into();
    {
        let w = h.state_mut().ready().unwrap().working_on.as_mut().unwrap();
        let branch = w.branch.clone();
        w.ticks.insert(branch, ticked.clone());
    }
    h.run_steps(2);
    in_window(&h, "Apply").click();
    h.step();
    let mut waited = 0;
    let t = std::time::Instant::now();
    while let Some(w) = &h.state_mut().ready().unwrap().working_on {
        assert!(w.preparing(), "Apply waits for the part only");
        assert!(t.elapsed().as_secs() < 60, "not applied");
        waited += 1;
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.step();
    }
    crate::off_thread::set_always(false);
    assert!(waited > 0, "{waited}");
    let m = &h.state_mut().ready().unwrap().model;
    assert_eq!(m.work_routes, ticked);
    let kept = m.worked_part().expect("a part of the line");
    let anew = m.worked_part_made().expect("a part of the line");
    assert!(!std::sync::Arc::ptr_eq(&kept, &anew));
    assert!(*kept == *anew, "the same part");
}
