// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The page *What this branch changes* (R3) against its oracles: the
//! branch's state compared whole with the revision it starts from; the
//! routes read live against a branch made fresh; the overlap index against
//! the overlaps worked out when asked.

use super::*;
use crate::branch_page::How;
use crate::in_place_tests::Rng;
use crate::versions::{Choices, MAIN, State};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ohl-bpage-{}-{name}", std::process::id()));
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

fn seeds() -> u64 {
    std::env::var("OHL_ROUTES_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6)
}

fn dirty(s: &Session) -> bool {
    s.status().map(|x| !x.changes.is_empty()).unwrap_or(false)
}

/// What the branch's state changes against `from`, compared whole (the
/// oracle; library files apart).
fn whole(from: &State, now: &State) -> BTreeMap<(Kind, String), How> {
    let mut out = BTreeMap::new();
    let keys: BTreeSet<&(Kind, String)> = from.objects.keys().chain(now.objects.keys()).collect();
    for k in keys {
        if k.0 == Kind::Library {
            continue;
        }
        let h = match (from.objects.get(k), now.objects.get(k)) {
            (None, Some(_)) => How::Added,
            (Some(_), None) => How::Deleted,
            (Some(a), Some(b)) if a != b => How::Changed,
            _ => continue,
        };
        out.insert(k.clone(), h);
    }
    out
}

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

/// A structure on route `route` alone.
fn own_structure(s: &mut Session, route: &str) -> String {
    let ids: Vec<String> = s.line().structures.iter().map(|t| t.id.clone()).collect();
    ids.into_iter()
        .find(|id| {
            let r = s.object_routes(&[(Kind::Structure, id.clone())]).remove(0);
            r.len() == 1 && r.contains(route)
        })
        .expect("a structure on the route alone")
}

#[test]
fn the_page_is_the_branchs_rows_kept_per_command() {
    let mut kept = 0;
    for seed in 1..=seeds() {
        let at = format!("seed {seed}");
        let mut s = open(&format!("rows-{seed}"));
        s.set_split_trees(seed % 2 == 0);
        let mut rng = Rng(seed * 6_007 + 11);
        let covered = match seed % 3 {
            0 => routes(&["main"]),
            1 => routes(&["branch"]),
            _ => routes(&["main", "branch"]),
        };
        s.create_route_branch("ana", "w", &covered, MAIN, "")
            .unwrap();
        s.select_line("w").unwrap();
        let from = s
            .revision_state(&s.route_branch("w").unwrap().from)
            .unwrap();
        // Made once, then kept per command.
        s.branch_page_refresh("w").unwrap();
        for i in 0..18 {
            let c = crate::in_place_tests::command(&s, &mut rng);
            let applied = s.apply("ana", c).is_ok();
            if i % 7 == 3 {
                s.undo("ana").ok();
            }
            if i % 5 == 4 && dirty(&s) {
                s.commit("ana", "work").unwrap();
            }
            let refreshed = s.branch_page_refresh("w").unwrap();
            if applied && i % 5 != 4 && i % 7 != 3 {
                assert!(refreshed.is_some(), "{at} step {i}: made whole");
                kept += 1;
            }
            let want = whole(&from, &State::of_objects(&s.objects));
            assert_eq!(s.page_keys("w"), want, "{at} step {i}: kept");
            if i % 4 == 0 {
                s.forget_branch_pages();
                assert_eq!(s.page_keys("w"), want, "{at} step {i}: made whole");
            }
        }
        if dirty(&s) {
            s.commit("ana", "work").unwrap();
        }
        // Committed: its routes and groups are those of the route
        // histories.
        let page = s.branch_page("w").unwrap();
        let work = s.route_branch_work("w").unwrap();
        assert_eq!(
            page.reached,
            work.reached.iter().cloned().collect::<Vec<_>>(),
            "{at}"
        );
        let groups: Vec<Vec<String>> = work
            .groups
            .iter()
            .map(|g| g.iter().cloned().collect())
            .collect();
        assert_eq!(page.groups, groups, "{at}");
        // The counts add up to the objects listed.
        let n: usize = page
            .counts
            .iter()
            .map(|c| c.added + c.changed + c.deleted + c.replaced)
            .sum();
        assert_eq!(n, page.objects.len(), "{at}");
        // A user seeing no structure: counted, never named.
        let hidden = s
            .branch_page_for("w", &|k, _| k != Kind::Structure)
            .unwrap();
        assert!(hidden.objects.iter().all(|o| o.kind != "structure"), "{at}");
        assert_eq!(
            hidden.hidden,
            page.objects
                .iter()
                .filter(|o| o.kind == "structure")
                .count(),
            "{at}"
        );
        let html = page.to_html(None, None);
        assert!(html.contains("What branch w changes"), "{at}");
        assert!(!html.contains("<script"), "{at}");
        serde_json::to_string(&page).unwrap();
    }
    assert!(kept > 0, "never kept per command");
}

#[test]
fn routes_not_covered_are_read_live_as_a_fresh_branch_reads_them() {
    let mut s = open("live");
    let a = own_structure(&mut s, "main");
    let b = own_structure(&mut s, "branch");
    s.create_route_branch("ana", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    shift(&mut s, &a, 0.3);
    s.commit("ana", "own work").unwrap();
    // Main moves on, on route `branch` (not covered by w).
    s.select_line(MAIN).unwrap();
    shift(&mut s, &b, 0.4);
    s.commit("ana", "main moved").unwrap();
    let on_main = s.line().structure(&b).unwrap().position;
    assert_eq!(s.branch_page("w").unwrap().reads[0].read, "behind");
    // Worked on: route `branch` read live, no revision.
    let head = s.branch_revision("w").unwrap();
    s.checkout("ana", "w").unwrap();
    assert_eq!(s.line().structure(&b).unwrap().position, on_main);
    assert_eq!(s.branch_revision("w").unwrap(), head, "no revision");
    let page = s.branch_page("w").unwrap();
    assert_eq!(page.reads[0].read, "live");
    assert_eq!(page.reached, Vec::<String>::new(), "{page:?}");
    assert_eq!(page.objects.len(), 1, "only its own work: {page:?}");
    // Undo takes back its own work, never the routes read live.
    s.undo("ana").unwrap();
    assert_eq!(s.line().structure(&b).unwrap().position, on_main);
    s.redo("ana").unwrap();
    // As a branch made fresh now reads it: the same objects, but its own
    // work.
    s.select_line(MAIN).unwrap();
    s.create_route_branch("ana", "fresh", &routes(&["main"]), MAIN, "")
        .unwrap();
    let w = State::of_objects(s.line_objects_named("w").unwrap());
    let fresh = State::of_objects(s.line_objects_named("fresh").unwrap());
    let differ: BTreeSet<(Kind, String)> = whole(&fresh, &w).into_keys().collect();
    assert_eq!(differ, [(Kind::Structure, a.clone())].into());
    assert_ne!(
        s.line_named("fresh")
            .unwrap()
            .structure(&a)
            .unwrap()
            .position,
        s.line_named("w").unwrap().structure(&a).unwrap().position
    );
    // Committed and merged: main keeps its move and takes the branch's.
    s.checkout("ana", "w").unwrap();
    s.commit("ana", "live").unwrap();
    assert!(s.route_branch_work("w").unwrap().reached.is_empty());
    s.checkout("ana", MAIN).unwrap();
    let out = s
        .merge_route_branch("ana", "w", None, None, &Choices::new())
        .unwrap();
    assert!(out.all);
    assert_eq!(s.line().structure(&b).unwrap().position, on_main);
    assert_eq!(
        s.line().structure(&a).unwrap().position,
        s.line_named("w").unwrap().structure(&a).unwrap().position
    );
    assert!(s.check_route_histories().unwrap().problems.is_empty());
}

#[test]
fn a_route_changed_by_the_branch_stays_at_its_base() {
    let mut s = open("held");
    s.create_route_branch("ana", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    // T3 is shared: moving it reaches route `branch`.
    shift(&mut s, "T3", 0.2);
    s.commit("ana", "T3").unwrap();
    s.select_line(MAIN).unwrap();
    let b = own_structure(&mut s, "branch");
    shift(&mut s, &b, 0.4);
    s.commit("ana", "main moved").unwrap();
    let before = s.line_objects_named("w").unwrap()[&(Kind::Structure, b.clone())].clone();
    let l = s.refresh_route_branch("ana", "w").unwrap();
    assert!(l.live.is_empty(), "{l:?}");
    assert_eq!(
        l.held.get("branch").map(String::as_str),
        Some("changed by the branch")
    );
    let after = &s.line_objects_named("w").unwrap()[&(Kind::Structure, b)];
    assert_eq!(after.value, before.value);
    assert_eq!(s.branch_page("w").unwrap().reads[0].read, "changed");
}

/// Overlaps in a comparable form.
fn sorted(list: Vec<crate::route_branches::Overlaps>) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = list
        .into_iter()
        .map(|o| {
            let mut v: Vec<String> = o.overlaps.iter().map(|x| format!("{x:?}")).collect();
            v.sort();
            v.dedup();
            (o.branch, v)
        })
        .filter(|(_, v)| !v.is_empty())
        .collect();
    out.sort();
    out
}

#[test]
fn the_overlap_index_is_the_overlaps_worked_out_when_asked() {
    let mut found = 0;
    for seed in 1..=seeds() {
        let at = format!("seed {seed}");
        let mut s = open(&format!("overlaps-{seed}"));
        s.set_split_trees(seed % 2 == 1);
        let mut rng = Rng(seed * 4_211 + 5);
        let names = ["x", "y", "z"];
        for (i, n) in names.iter().enumerate() {
            let covered = match (seed as usize + i) % 3 {
                0 => routes(&["main"]),
                1 => routes(&["branch"]),
                _ => routes(&["main", "branch"]),
            };
            s.create_route_branch("ana", n, &covered, MAIN, "").unwrap();
            s.select_line(n).unwrap();
            for _ in 0..8 {
                let c = crate::in_place_tests::command(&s, &mut rng);
                s.apply("ana", c).ok();
            }
            if dirty(&s) {
                s.commit("ana", "work").unwrap();
            }
            s.select_line(MAIN).unwrap();
        }
        let check = |s: &Session, step: &str| {
            for n in names {
                let want = sorted(s.route_branch_overlaps(n).unwrap());
                let got = sorted(s.indexed_overlaps(n).unwrap());
                assert_eq!(got, want, "{at} {step}: {n}");
            }
        };
        check(&s, "made");
        // Kept per command: edits on x, each committed.
        s.select_line("x").unwrap();
        for i in 0..8 {
            let c = crate::in_place_tests::command(&s, &mut rng);
            if s.apply("ana", c).is_ok() && dirty(&s) {
                s.commit("ana", "more").unwrap();
                check(&s, &format!("edit {i}"));
            }
        }
        found += names
            .iter()
            .map(|n| s.indexed_overlaps(n).unwrap().len())
            .sum::<usize>();
    }
    assert!(found > 0, "no overlap ever");
}
