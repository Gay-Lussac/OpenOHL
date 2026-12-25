// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;
use crate::in_place_tests::Rng;
use crate::route_branches::{BranchState, Overlap};
use crate::shared_tests::own_structure;
use crate::versions::{Choices, MAIN};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-rbranch-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A project of the line with two routes (`main`, `branch`) sharing T3,
/// committed once.
fn open(name: &str) -> Session {
    let path = dir(name).join("p.ohl");
    for ext in ["", "-wal", "-shm"] {
        std::fs::remove_file(format!("{}{ext}", path.display())).ok();
    }
    let mut s = Session::open(&path).unwrap();
    s.import(&crate::shared_tests::line(), "ana").unwrap();
    s.set_user("ana", "ben", Role::Designer).unwrap();
    s.commit("ana", "as imported").unwrap();
    s
}

fn routes(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|x| (*x).to_owned()).collect()
}

/// Moves structure `id` by `dx` (m) on the line worked on.
fn shift(s: &mut Session, id: &str, dx: f64) {
    let p = s.line().structure(id).expect("there").position;
    s.apply(
        "ana",
        Command::MoveStructure {
            id: id.to_owned(),
            position: [p[0] + dx, p[1], p[2]],
        },
    )
    .unwrap();
}

fn dirty(s: &Session) -> bool {
    s.status().map(|x| !x.changes.is_empty()).unwrap_or(false)
}

/// A branch over routes keeps its name (its record, rights and approvals
/// go by it); another line is renamed as before.
#[test]
fn a_branch_over_routes_is_not_renamed() {
    let mut s = open("no-rename");
    s.create_route_branch("ana", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
    let before = s.route_branch("w").unwrap();
    let e = s.rename_line("ana", "w", "v").unwrap_err();
    assert!(e.to_string().contains("keeps its name"), "{e}");
    assert!(s.is_line("w") && !s.is_line("v"));
    assert_eq!(s.route_branch("w").unwrap(), before);
    s.create_line("ana", "plain", MAIN).unwrap();
    s.rename_line("ana", "plain", "plain-2").unwrap();
    assert!(s.is_line("plain-2"));
}

#[test]
fn a_branch_over_one_route_reaches_the_other_through_the_shared_tower() {
    let mut s = open("reach");
    let b = s
        .create_route_branch("ana", "w", &routes(&["main"]), MAIN, "T3 raised")
        .unwrap();
    assert_eq!(b.state, BranchState::Open);
    assert!(b.bases.contains_key("main") && b.bases.contains_key("branch"));
    s.select_line("w").unwrap();
    shift(&mut s, "T3", 0.2);
    s.commit("ana", "T3 moved").unwrap();
    // Nothing stored but rows: the branch's line keeps what it changed
    // over the revision it starts from, no copy of a route.
    assert!(s.store().line_base("w").unwrap().is_some());
    let rows: i64 = rusqlite::Connection::open(dir("reach").join("p.ohl"))
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM model_object WHERE line = 'w'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let objects = s.object_keys().count() as i64;
    assert!(
        rows > 0 && rows < 10 && rows * 4 < objects,
        "{rows} rows of {objects}"
    );
    let work = s.route_branch_work("w").unwrap();
    assert_eq!(
        work.changed_routes(),
        routes(&["main", "branch"]),
        "{work:?}"
    );
    assert_eq!(work.reached, routes(&["branch"]));
    // One object on both: one merge group.
    assert_eq!(work.groups, vec![routes(&["branch", "main"])]);
    // Narrowing a route it changed is refused.
    s.select_line(MAIN).unwrap();
    assert!(s.narrow_route_branch("ana", "w", "main").is_err());
    // Merged by the group of one of its routes alone: refused.
    let err = s
        .merge_route_branch("ana", "w", Some(&routes(&["main"])), None, &Choices::new())
        .unwrap_err()
        .to_string();
    assert!(err.contains("merged together"), "{err}");
    let out = s
        .merge_route_branch("ana", "w", None, None, &Choices::new())
        .unwrap();
    assert!(out.all);
    assert_eq!(s.route_branch("w").unwrap().state, BranchState::Merged);
    // One change: a route revision on both routes, each with the branch's
    // route revision as second parent.
    let change = s.store().change_of(&out.revision.id).unwrap().unwrap();
    let made = s.store().route_revisions_of(&change.id).unwrap();
    let on: BTreeSet<String> = made.iter().map(|r| r.route.clone()).collect();
    assert_eq!(on, routes(&["main", "branch"]));
    for r in &made {
        let parents: Vec<String> = serde_json::from_str(&r.parents).unwrap();
        assert_eq!(parents.len(), 2, "{}", r.route);
    }
    assert!(s.check_route_histories().unwrap().problems.is_empty());
}

#[test]
fn merge_groups_go_one_by_one_and_leave_the_branch() {
    let mut s = open("groups");
    let a = own_structure(&mut s, "main");
    let b = own_structure(&mut s, "branch");
    s.create_route_branch("ana", "w", &routes(&["main", "branch"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    shift(&mut s, &a, 0.3);
    shift(&mut s, &b, -0.3);
    s.commit("ana", "one on each").unwrap();
    let work = s.route_branch_work("w").unwrap();
    assert_eq!(work.groups.len(), 2, "{work:?}");
    s.select_line(MAIN).unwrap();
    // Meanwhile on main: another structure of route main.
    let other = s
        .line()
        .structures
        .iter()
        .map(|t| t.id.clone())
        .find(|id| *id != a && *id != b && *id != "T3")
        .unwrap();
    shift(&mut s, &other, 0.1);
    s.commit("ana", "on main").unwrap();
    let whole = s.merge_plan("w", &Choices::new()).unwrap();
    assert!(whole.unresolved().is_empty() && whole.problem.is_none());
    // Route branch first: only it.
    let out = s
        .merge_route_branch(
            "ana",
            "w",
            Some(&routes(&["branch"])),
            None,
            &Choices::new(),
        )
        .unwrap();
    assert!(!out.all);
    let r = s.route_branch("w").unwrap();
    assert_eq!(r.covered, routes(&["main"]));
    assert_eq!(r.state, BranchState::Open);
    // The whole line's revision has one parent; route branch's revision two.
    assert_eq!(out.revision.parents.len(), 1);
    let change = s.store().change_of(&out.revision.id).unwrap().unwrap();
    let made = s.store().route_revisions_of(&change.id).unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].route, "branch");
    let parents: Vec<String> = serde_json::from_str(&made[0].parents).unwrap();
    assert_eq!(parents.len(), 2);
    // Its changed structure on main now; the other's not yet.
    assert_eq!(
        s.line().structure(&b).unwrap().position,
        s.line_named("w").unwrap().structure(&b).unwrap().position
    );
    assert_ne!(
        s.line().structure(&a).unwrap().position,
        s.line_named("w").unwrap().structure(&a).unwrap().position
    );
    // Then the rest: the state the whole line's merge gives.
    let out = s
        .merge_route_branch("ana", "w", None, None, &Choices::new())
        .unwrap();
    assert!(out.all);
    assert_eq!(s.working_state().unwrap(), whole.merged);
    assert!(s.check_route_histories().unwrap().problems.is_empty());
}

#[test]
fn stages_wait_for_their_parent_and_kept_stages_never_merge() {
    let mut s = open("stages");
    let a = own_structure(&mut s, "main");
    s.create_route_branch("ana", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    shift(&mut s, &a, 0.3);
    s.commit("ana", "on w").unwrap();
    let st = s
        .create_route_branch("ana", "w2", &routes(&["main"]), "w", "a stage")
        .unwrap();
    assert_eq!(st.parent.as_deref(), Some("w"));
    s.select_line("w2").unwrap();
    shift(&mut s, &a, 0.3);
    s.commit("ana", "on w2").unwrap();
    s.select_line(MAIN).unwrap();
    let err = s
        .merge_route_branch("ana", "w2", None, None, &Choices::new())
        .unwrap_err()
        .to_string();
    assert!(err.contains("stage of"), "{err}");
    s.merge_route_branch("ana", "w", None, None, &Choices::new())
        .unwrap();
    s.merge_route_branch("ana", "w2", None, None, &Choices::new())
        .unwrap();
    assert_eq!(
        s.line().structure(&a).unwrap().position,
        s.line_named("w2").unwrap().structure(&a).unwrap().position
    );
    // A stage kept: never merged; closed with a tag.
    s.create_route_branch("ana", "bypass", &routes(&["branch"]), MAIN, "")
        .unwrap();
    s.set_route_branch_state("ana", "bypass", BranchState::Stage)
        .unwrap();
    assert!(s.route_merge_plan("bypass", None, &Choices::new()).is_err());
    s.select_line("bypass").unwrap();
    let b = own_structure(&mut s, "branch");
    shift(&mut s, &b, 1.0);
    s.commit("ana", "by-pass").unwrap();
    s.select_line(MAIN).unwrap();
    s.close_stage("ana", "bypass", "bypass-built").unwrap();
    assert_eq!(
        s.route_branch("bypass").unwrap().state,
        BranchState::Dropped
    );
    assert!(s.resolve_revision("bypass-built").is_ok());
}

#[test]
fn overlaps_and_alternatives_are_told() {
    let mut s = open("overlaps");
    let a = own_structure(&mut s, "main");
    for (name, dx) in [("x", 0.5), ("y", -0.5)] {
        s.create_route_branch("ana", name, &routes(&["main"]), MAIN, "")
            .unwrap();
        s.select_line(name).unwrap();
        shift(&mut s, &a, dx);
        s.commit("ana", name).unwrap();
    }
    s.select_line(MAIN).unwrap();
    let o = s.route_branch_overlaps("x").unwrap();
    assert_eq!(o.len(), 1);
    assert_eq!(o[0].branch, "y");
    assert!(
        o[0].overlaps
            .contains(&Overlap::Same((Kind::Structure, a.clone())))
    );
    let c = s.compare_route_branches("x", "y").unwrap();
    assert_eq!(c.routes.get("main"), Some(&1));
    assert!(!c.diff.is_empty());
    // Widened, then narrowed again (nothing changed on it).
    s.widen_route_branch("ana", "x", "branch").unwrap();
    assert_eq!(
        s.route_branch("x").unwrap().covered,
        routes(&["main", "branch"])
    );
    s.narrow_route_branch("ana", "x", "branch").unwrap();
    // Not the maker: refused.
    assert!(s.widen_route_branch("ben", "x", "branch").is_err());
}

#[test]
fn bringing_in_moves_the_bases() {
    let mut s = open("bring");
    let a = own_structure(&mut s, "main");
    s.create_route_branch("ana", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
    shift(&mut s, &a, 0.4);
    s.commit("ana", "main moved on").unwrap();
    let work = s.route_branch_work("w").unwrap();
    assert!(work.routes.get("main").is_some_and(|w| w.behind));
    s.select_line("w").unwrap();
    s.bring_in_route_branch("ana", "w", &Choices::new())
        .unwrap();
    let r = s.route_branch("w").unwrap();
    assert_eq!(r.from, s.branch_revision(MAIN).unwrap().unwrap());
    let work = s.route_branch_work("w").unwrap();
    assert!(work.routes.values().all(|w| !w.behind), "{work:?}");
}

/// The oracle: on random edits on a branch (covering one route or both)
/// and on main, merging it over routes gives what today's merge of the
/// whole line gives — the same merged state, or the same conflicts; and
/// merging group by group ends where merging all at once does.
#[test]
fn merges_over_routes_give_the_whole_lines_merge() {
    let seeds: u64 = std::env::var("OHL_ROUTES_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6);
    let (mut merged, mut conflicted, mut by_group, mut invalid) = (0, 0, 0, 0);
    for seed in 1..=seeds {
        let at = format!("seed {seed}");
        let mut s = open(&format!("oracle-{seed}"));
        // Flat trees (a project file's) and split ones (a network's model).
        s.set_split_trees(seed % 2 == 0);
        let mut rng = Rng(seed * 7_919 + 3);
        let covered = match seed % 3 {
            0 => routes(&["main"]),
            1 => routes(&["branch"]),
            _ => routes(&["main", "branch"]),
        };
        // Every sixth seed: structures on one route alone moved on both
        // routes (two merge groups, merged one by one).
        let apart = seed % 6 == 2;
        let own: Vec<String> = if apart {
            let ids: Vec<String> = s.line().structures.iter().map(|t| t.id.clone()).collect();
            ids.into_iter()
                .filter(|id| {
                    s.object_routes(&[(Kind::Structure, id.clone())])
                        .remove(0)
                        .len()
                        == 1
                })
                .collect()
        } else {
            Vec::new()
        };
        s.create_route_branch("ana", "w", &covered, MAIN, "")
            .unwrap();
        s.select_line("w").unwrap();
        for _ in 0..12 {
            if apart {
                let id = own[rng.below(own.len())].clone();
                let p = s.line().structure(&id).expect("there").position;
                let dx = rng.f() - 0.5;
                if let Err(e) = s.apply(
                    "ana",
                    Command::MoveStructure {
                        id: id.clone(),
                        position: [p[0] + dx, p[1], p[2]],
                    },
                ) {
                    panic!("{at}: {id} {e} {:?}", s.branch_scope("w"));
                }
                continue;
            }
            let c = crate::in_place_tests::command(&s, &mut rng);
            s.apply("ana", c).ok();
        }
        if !dirty(&s) {
            continue;
        }
        s.commit("ana", "work").unwrap();
        s.select_line(MAIN).unwrap();
        for _ in 0..(seed as usize % 4) * 3 {
            let c = crate::in_place_tests::command(&s, &mut rng);
            s.apply("ana", c).ok();
        }
        if dirty(&s) {
            s.commit("ana", "main").unwrap();
        }
        let whole = s.merge_plan("w", &Choices::new()).unwrap();
        let routed = s.route_merge_plan("w", None, &Choices::new()).unwrap();
        let keys = |c: &[&crate::versions::Conflict]| -> BTreeSet<String> {
            c.iter().map(|x| x.key.clone()).collect()
        };
        assert_eq!(
            keys(&whole.unresolved()),
            keys(&routed.unresolved()),
            "{at}: conflicts"
        );
        if !whole.unresolved().is_empty() {
            conflicted += 1;
            continue;
        }
        // A merged line not valid: the plan says so where it validates the
        // whole line; otherwise the merge itself is refused, as a command
        // making the line not valid is, nothing kept.
        if routed.problem.is_some() {
            assert!(whole.problem.is_some(), "{at}: {:?}", routed.problem);
        }
        if whole.problem.is_some() {
            let before = s.working_state().unwrap();
            let refused = s
                .merge_route_branch("ana", "w", None, None, &Choices::new())
                .is_err();
            assert!(refused, "{at}: {:?} merged", whole.problem);
            assert_eq!(s.working_state().unwrap(), before, "{at}: nothing kept");
            invalid += 1;
            continue;
        }
        assert_eq!(whole.merged, routed.merged, "{at}: merged state");
        let groups = s.route_branch_work("w").unwrap().groups;
        if groups.len() > 1 {
            for g in &groups[..groups.len() - 1] {
                s.merge_route_branch("ana", "w", Some(g), None, &Choices::new())
                    .unwrap();
            }
            by_group += 1;
        }
        let out = match s.merge_route_branch("ana", "w", None, None, &Choices::new()) {
            Ok(o) => o,
            Err(e) => {
                // Refused by the rules of shared towers (an object of a
                // route the branch does not cover changed through it): so
                // is today's merge of the whole line.
                assert!(groups.len() == 1, "{at}: {e}");
                assert!(
                    s.merge("ana", "w", None, &Choices::new()).is_err(),
                    "{at}: {e}, the whole line's merge went"
                );
                invalid += 1;
                continue;
            }
        };
        assert!(out.all, "{at}");
        assert_eq!(s.working_state().unwrap(), whole.merged, "{at}: after");
        assert!(
            s.check_route_histories().unwrap().problems.is_empty(),
            "{at}"
        );
        merged += 1;
    }
    eprintln!(
        "{merged} merged ({by_group} by group), {conflicted} with conflicts, {invalid} refused \
         (the merged line not valid, or by the rules of shared towers)"
    );
    assert!(merged > 0);
}

#[test]
fn a_branch_deleted_goes_with_its_record_unless_a_stage_is_made_from_it() {
    let mut s = open("delete");
    s.create_route_branch("ana", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
    s.create_route_branch("ana", "w2", &routes(&["main"]), "w", "a stage")
        .unwrap();
    let e = s.delete_line("ana", "w").unwrap_err().to_string();
    assert!(e.contains("\"w2\" is made from \"w\""), "{e}");
    s.delete_line("ana", "w2").unwrap();
    s.delete_line("ana", "w").unwrap();
    assert!(s.route_branches().unwrap().is_empty());
    assert!(!s.is_line("w"));
    // The name is free again.
    s.create_route_branch("ana", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
}

/// A change that only moves objects in their lists — the line replaced
/// by itself in another order, as a format may give it — changes no
/// object (decided 2026-12-13): the branch over `main` takes it (route
/// `branch`'s section moved in its list is not refused as a change of
/// another route's object), and having also moved T1 it changed, reaches
/// and shows on its page what a branch moving T1 alone does, though its
/// route trees hold every object of both routes at another place
/// (before: every object moved counted as changed, route `branch`
/// reached).
#[test]
fn order_only_changes_reach_no_route_and_are_not_counted() {
    let mut s = open("order-only");
    for (name, turn) in [("plain", false), ("turned", true)] {
        s.select_line(MAIN).unwrap();
        s.create_route_branch("ana", name, &routes(&["main"]), MAIN, "T1 moved")
            .unwrap();
        s.select_line(name).unwrap();
        if turn {
            turn_line(&mut s);
        }
        shift(&mut s, "T1", 0.2);
        s.commit("ana", &format!("T1 moved ({name})")).unwrap();
    }
    s.select_line(MAIN).unwrap();
    let plain = s.route_branch_work("plain").unwrap();
    let turned = s.route_branch_work("turned").unwrap();
    assert_eq!(plain.changed_routes(), routes(&["main"]), "{plain:?}");
    assert_eq!(
        turned.changed_routes(),
        plain.changed_routes(),
        "{turned:?}"
    );
    assert!(turned.reached.is_empty() && plain.reached.is_empty());
    assert_eq!(turned.groups, plain.groups);
    for r in ["main", "branch"] {
        let w = &turned.routes.get(r);
        let p = &plain.routes.get(r);
        assert_eq!(
            w.map(|w| (&w.added, &w.changed, &w.deleted)),
            p.map(|p| (&p.added, &p.changed, &p.deleted)),
            "{r}"
        );
    }
    let (a, b) = (
        s.branch_page("plain").unwrap(),
        s.branch_page("turned").unwrap(),
    );
    assert!(!a.objects.is_empty());
    assert_eq!(b.objects, a.objects);
    assert_eq!(b.counts, a.counts);
    assert_eq!(b.reached, a.reached);
    // The overlaps worked out and the overlap index agree: T1, changed
    // by both, and nothing only moved.
    let worked = s.route_branch_overlaps("turned").unwrap();
    assert_eq!(s.indexed_overlaps("turned").unwrap(), worked);
    assert_eq!(worked.len(), 1);
}

/// The line worked on replaced by itself with every list reversed (as a
/// format may give it): every object at another place, none changed.
fn turn_line(s: &mut Session) {
    let mut line = s.export();
    line.structures.reverse();
    line.sections.reverse();
    line.alignment_points.reverse();
    line.jumpers.reverse();
    s.apply(
        "ana",
        Command::ReplaceLine {
            line: Box::new(line.clone()),
        },
    )
    .unwrap();
    let ids = |l: &Line| {
        l.structures
            .iter()
            .map(|x| x.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(s.line()), ids(&line));
}

/// Alternatives compared object by object: a branch that only puts its
/// line in another order shows no difference from the main line, one
/// that also moves T1 shows T1 alone (with no change of its place), and
/// two branches moving T1 alike, one of them in another order, show none
/// (before: every object moved in its list counted on its route).
#[test]
fn alternatives_compared_leave_out_objects_only_moved_in_their_lists() {
    let mut s = open("compare-order");
    for (name, turn, dx) in [
        ("turned", true, 0.0),
        ("plain", false, 0.2),
        ("both", true, 0.2),
    ] {
        s.select_line(MAIN).unwrap();
        s.create_route_branch("ana", name, &routes(&["main"]), MAIN, "")
            .unwrap();
        s.select_line(name).unwrap();
        if turn {
            turn_line(&mut s);
        }
        if dx != 0.0 {
            shift(&mut s, "T1", dx);
        }
        s.commit("ana", name).unwrap();
    }
    s.select_line(MAIN).unwrap();
    // The reversed line is stored at other places (else this test shows
    // nothing).
    let whole = s
        .diff_revisions(
            &s.branch_revision("turned").unwrap().unwrap(),
            &s.branch_revision(MAIN).unwrap().unwrap(),
        )
        .unwrap();
    assert!(whole.objects.len() > 2, "{}", whole.summary());
    let c = s.compare_route_branches("turned", MAIN).unwrap();
    assert!(c.diff.is_empty(), "{}", c.diff.summary());
    assert!(c.routes.is_empty(), "{:?}", c.routes);
    let c = s.compare_route_branches("both", MAIN).unwrap();
    assert_eq!(c.diff.keys(), vec![(Kind::Structure, "T1".to_owned())]);
    assert!(
        c.diff.objects[0].fields.iter().all(|f| f.path != "(order)"),
        "{:?}",
        c.diff.objects[0].fields
    );
    assert_eq!(c.routes, BTreeMap::from([("main".to_owned(), 1)]));
    assert_eq!(
        c.routes,
        s.compare_route_branches("plain", MAIN).unwrap().routes
    );
    let c = s.compare_route_branches("both", "plain").unwrap();
    assert!(c.diff.is_empty() && c.routes.is_empty(), "{c:?}");
}
