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
use crate::route_histories::MODEL;
use crate::shared_tests::own_structure;
use crate::versions::{Choices, MAIN, State};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-bpage-{}-{name}", std::process::id())),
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
            // The branches' list counts as the pages do, whatever is shown.
            let some = |k: Kind, id: &str| k != Kind::Structure || id.len().is_multiple_of(2);
            assert_eq!(s.read_branches(std::time::Duration::ZERO).unwrap(), 0);
            let all = s.branches_counted(&|_, _, _, _| true).unwrap();
            let part = s.branches_counted(&|_, k, id, _| some(k, id)).unwrap();
            for n in names {
                for (got, p) in [
                    (&all[n], s.branch_page(n).unwrap()),
                    (&part[n], s.branch_page_for(n, &some).unwrap()),
                ] {
                    assert_eq!(got.objects, p.objects.len(), "{at} {step}: {n}");
                    assert!(got.reached.iter().eq(&p.reached), "{at} {step}: {n}");
                    let over: Vec<_> = p
                        .overlaps
                        .iter()
                        .filter(|o| !o.objects.is_empty())
                        .map(|o| o.branch.clone())
                        .collect();
                    assert_eq!(got.overlaps, over, "{at} {step}: {n}");
                }
            }
        };
        // Read one branch at a time: each step one, then the index.
        s.forget_branch_pages();
        let none = std::time::Duration::ZERO;
        assert_eq!(s.read_branches(none).unwrap(), 2, "{at}");
        assert_eq!(s.branches_counted(&|_, _, _, _| true).unwrap().len(), 1);
        assert_eq!(s.read_branches(none).unwrap(), 1, "{at}");
        assert_eq!(s.read_branches(none).unwrap(), 0, "{at}");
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

/// Puts `kind` object `id` with `value` on the line worked on.
fn put(s: &mut Session, kind: Kind, id: &str, value: serde_json::Value) {
    s.apply(
        "ana",
        Command::Put {
            kind,
            id: id.to_owned(),
            value,
            ord: None,
        },
    )
    .unwrap();
}

/// Deletes `kind` object `id` (with what it takes along) on the line
/// worked on.
fn delete(s: &mut Session, kind: Kind, id: &str) {
    s.apply(
        "ana",
        Command::Delete {
            kind,
            id: id.to_owned(),
            confirm: true,
        },
    )
    .unwrap();
}

/// Structure `id` of the line worked on, renamed `to` and moved by `dx` m.
fn structure_as(s: &Session, id: &str, to: &str, dx: f64) -> serde_json::Value {
    let mut t = s.line().structure(id).unwrap().clone();
    t.id = to.to_owned();
    t.position[0] += dx;
    serde_json::to_value(&t).unwrap()
}

/// Section `id` as `to`, structure `old` named `new` in its points.
fn section_as(s: &Session, id: &str, to: &str, old: &str, new: &str) -> serde_json::Value {
    let mut x = s.line().section_by_id(id).unwrap().clone();
    x.id = to.to_owned();
    for p in &mut x.points {
        if p.structure == old {
            p.structure = new.to_owned();
        }
    }
    serde_json::to_value(&x).unwrap()
}

/// "Replaced" counted by place alone (2026-12-12): a structure added
/// within 1 m of one deleted replaces it, whether its sections were
/// changed to name it (listed) or made again under new ids, as an import
/// makes them (none listed); each deleted one paired once, the nearest
/// first, so a second structure added nearby stays added.
#[test]
fn a_structure_replaced_in_place_is_counted_replaced() {
    let mut s = open("replaced");
    s.create_route_branch("ana", "w", &routes(&["main", "branch"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    // T2 by T2a, its sections changed to name it.
    let v = structure_as(&s, "T2", "T2a", 0.0);
    put(&mut s, Kind::Structure, "T2a", v);
    for id in ["S1", "S2"] {
        let v = section_as(&s, id, id, "T2", "T2a");
        put(&mut s, Kind::Section, id, v);
    }
    delete(&mut s, Kind::Structure, "T2");
    // T6 by T6a, its section made again under a new id; T6b 0.5 m away.
    for (id, dx) in [("T6a", 0.0), ("T6b", 0.5)] {
        let v = structure_as(&s, "T6", id, dx);
        put(&mut s, Kind::Structure, id, v);
    }
    let v = section_as(&s, "S3", "S3-new", "T6", "T6a");
    delete(&mut s, Kind::Section, "S3");
    put(&mut s, Kind::Section, "S3-new", v);
    delete(&mut s, Kind::Structure, "T6");
    s.commit("ana", "replaced in place").unwrap();
    let page = s.branch_page("w").unwrap();
    let got: Vec<(&str, &str, Vec<String>)> = page
        .replaced
        .iter()
        .map(|r| (r.old.as_str(), r.new.as_str(), r.sections.clone()))
        .collect();
    assert_eq!(
        got,
        [
            ("T2", "T2a", vec!["S1".to_owned(), "S2".to_owned()]),
            ("T6", "T6a", vec![])
        ]
    );
    assert!(page.replaced.iter().all(|r| r.distance < 1e-9));
    let how = |id: &str| {
        page.objects
            .iter()
            .find(|o| o.kind == "structure" && o.id == id)
            .map(|o| o.how)
    };
    for id in ["T2", "T2a", "T6", "T6a"] {
        assert_eq!(how(id), Some(How::Replaced), "{id}");
    }
    assert_eq!(how("T6b"), Some(How::Added));
    let structures = page.counts.iter().find(|c| c.kind == "structure").unwrap();
    assert_eq!(
        (structures.replaced, structures.added, structures.deleted),
        (4, 1, 0)
    );
    let html = page.to_html(None, None);
    assert!(
        html.contains("Structure T6 replaced by T6a (0.00 m away)."),
        "{html}"
    );
    assert!(html.contains("Structure T2 replaced by T2a (0.00 m away; sections S1, S2)."));
}

/// Two branches' objects added under one id (fresh ids given by separate
/// imports) compared by place (2026-12-12): told as changed by both only
/// at one place (structures within 1 m, sections on the same structures);
/// the overlap index the same as the overlaps worked out when asked.
#[test]
fn objects_added_under_one_id_overlap_only_at_one_place() {
    let mut s = open("added-by-place");
    for (name, dx, strung_as) in [("x", 0.0, "S1"), ("y", 0.0, "S3"), ("z", 5.0, "S1")] {
        s.create_route_branch("ana", name, &routes(&["main", "branch"]), MAIN, "")
            .unwrap();
        s.select_line(name).unwrap();
        // N1 at one place on every branch, N2 5 m apart on z.
        for (id, at) in [("N1", 30.0), ("N2", 60.0 + dx)] {
            let v = structure_as(&s, "T7", id, at);
            put(&mut s, Kind::Structure, id, v);
        }
        // S9: on x and z strung as S1, on y as S3.
        let v = section_as(&s, strung_as, "S9", "", "");
        put(&mut s, Kind::Section, "S9", v);
        // Each its own message: the same message, author and change of a
        // route on two branches from one base make one route revision
        // (asked: the second branch's route then misses the change).
        s.commit("ana", &format!("added on {name}")).unwrap();
        s.select_line(MAIN).unwrap();
    }
    let same = |s: &Session, a: &str, b: &str| -> BTreeSet<String> {
        let found = s.route_branch_overlaps(a).unwrap();
        assert_eq!(
            sorted(s.indexed_overlaps(a).unwrap()),
            sorted(found.clone()),
            "{a}"
        );
        found
            .into_iter()
            .filter(|o| o.branch == b)
            .flat_map(|o| o.overlaps)
            .filter_map(|o| match o {
                crate::route_branches::Overlap::Same((_, id)) => Some(id),
                _ => None,
            })
            .collect()
    };
    // x and y: N1 and N2 at one place; S9 on other structures.
    assert_eq!(same(&s, "x", "y"), routes(&["N1", "N2"]));
    assert_eq!(same(&s, "y", "x"), routes(&["N1", "N2"]));
    // x and z: N1 and S9 at one place; N2 5 m apart.
    assert_eq!(same(&s, "x", "z"), routes(&["N1", "S9"]));
    assert_eq!(same(&s, "z", "x"), routes(&["N1", "S9"]));
}

/// Two branches made from one base by one user, each making the same
/// change of a route under the same message (2026-12-12): each branch's
/// change has its own route revision on the route (its id holds the
/// revision of the whole line it records), so neither misses the route's
/// change, the route histories rebuild every revision to the bit and the
/// second branch merges its objects into the mains.
#[test]
fn the_same_change_on_two_branches_makes_two_route_revisions() {
    for (dx, same_msg) in [(0.0, true), (0.0, false), (0.01, true)] {
        let mut s = open(&format!("same-change-{dx}-{same_msg}"));
        let mut heads = Vec::new();
        for (name, d, of) in [("a", 0.0, "S1"), ("b", dx, "S3")] {
            s.create_route_branch("ana", name, &routes(&["main", "branch"]), MAIN, "")
                .unwrap();
            s.select_line(name).unwrap();
            let v = structure_as(&s, "T7", "N1", 30.0 + d);
            put(&mut s, Kind::Structure, "N1", v);
            let v = section_as(&s, of, "S9", "", "");
            put(&mut s, Kind::Section, "S9", v);
            let msg = if same_msg {
                "added".to_owned()
            } else {
                format!("added on {name}")
            };
            s.commit("ana", &msg).unwrap();
            heads.push(s.route_branch_work(name).unwrap().head.unwrap());
            s.select_line(MAIN).unwrap();
        }
        let case = format!("dx {dx}, same message {same_msg}");
        let a = s.route_branch_work("a").unwrap();
        let b = s.route_branch_work("b").unwrap();
        // N1 (near no alignment) in the model's own history on both, the
        // same there when dx is 0; S9 on `main` on a, on `branch` on b.
        let n1 = (Kind::Structure, "N1".to_owned());
        let s9 = (Kind::Section, "S9".to_owned());
        for (w, on) in [(&a, "main"), (&b, "branch")] {
            let added = |route: &str| w.routes.get(route).map(|r| r.added.clone());
            assert_eq!(added(MODEL), Some(vec![n1.clone()]), "{case}");
            assert_eq!(added(on), Some(vec![s9.clone()]), "{case}");
        }
        // Every route revision its own change's.
        let mut ids = BTreeSet::new();
        for h in &heads {
            for (route, id) in s.route_heads(h).unwrap() {
                let r = s.route_revision(&id).unwrap();
                if r.revision == *h {
                    assert!(ids.insert(id), "{case}: {route} shared");
                }
            }
        }
        let check = s.check_route_histories().unwrap();
        assert!(check.problems.is_empty(), "{case}: {:?}", check.problems);
        for h in &heads {
            let rebuilt = s.rebuild_revision(h).unwrap();
            assert!(
                rebuilt
                    .objects
                    .contains_key(&(Kind::Structure, "N1".to_owned())),
                "{case}"
            );
        }
        // The second branch merged: its objects in the mains.
        s.merge_route_branch("ana", "b", None, Some("b in"), &Choices::default())
            .unwrap();
        assert!(s.line().structure("N1").is_some(), "{case}");
        assert!(s.line().section_by_id("S9").is_some(), "{case}");
        let check = s.check_route_histories().unwrap();
        assert!(check.problems.is_empty(), "{case}: {:?}", check.problems);
    }
}

/// The impact of a branch whose route is on a wire release of its own, asked
/// for from another branch (2026-12-31; before, with the releases of the line
/// worked on): as from the branch itself.
#[test]
fn a_branchs_impact_takes_its_own_releases() {
    let mut s = open("impact-releases");
    s.create_route_branch("ana", "w", &routes(&["branch"]), MAIN, "")
        .unwrap();
    let wires = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
    let text = std::fs::read_to_string(wires.join("acsr-examples.ohlw")).unwrap();
    s.checkout("ana", "w").unwrap();
    // (25 % heavier: INVENTED.)
    let entry = crate::country::RouteEntry {
        kind: "cables".into(),
        file: "acsr-examples.ohlw".into(),
        entry: "acsr-drake-26-7".into(),
        version: "0123456789abcdef".into(),
        text: text.replace("\"1.094 lbm/ft\"", "\"1.3675 lbm/ft\""),
        routes: vec!["branch".into()],
    };
    let entries = [(entry.id(), Some(entry))];
    s.library_pins_update_with("ana", &[], &entries, &Default::default(), "pinned")
        .unwrap()
        .unwrap();
    let at = s.line().structure("T6").unwrap().position;
    let command = Command::MoveStructure {
        id: "T6".into(),
        position: [at[0] + 2.0, at[1], at[2]],
    };
    s.apply("ana", command).unwrap();
    let cables = ohl_cables::Library::load(&wires).unwrap();
    let still = ohl_core::units::Temperature::from_celsius(15.0);
    let case = ohl_weather::WeatherCase::still("15 °C", still);
    let opts = crate::impact::ImpactOptions {
        case: &case,
        cases: std::slice::from_ref(&case),
        fallback_cables: Some(&cables),
        route_entries: [&[]; 2],
        ground: None,
        max_sections: 50,
        time_limit: std::time::Duration::from_secs(30),
    };
    let there = s.branch_impact("w", &opts).unwrap();
    assert!(
        there.sections.iter().any(|x| x.after.is_some()),
        "{there:?}"
    );
    s.checkout("ana", MAIN).unwrap();
    assert_eq!(s.branch_impact("w", &opts).unwrap(), there);
}
