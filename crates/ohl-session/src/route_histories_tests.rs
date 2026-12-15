// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;
use crate::in_place_tests::Rng;
use crate::route_histories::MODEL;
use crate::versions::Choices;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-routes-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A project of the line with two routes sharing T3 (a Y connection).
fn open(name: &str) -> (PathBuf, Session) {
    let path = dir(name).join("p.ohl");
    for ext in ["", "-wal", "-shm"] {
        std::fs::remove_file(format!("{}{ext}", path.display())).ok();
    }
    let mut s = Session::open(&path).unwrap();
    s.import(&crate::shared_tests::line(), "ana").unwrap();
    s.set_user("ana", "ben", Role::Designer).unwrap();
    s.set_user("ana", "vic", Role::Viewer).unwrap();
    (path, s)
}

/// Moves structure `id` (the first structure when random edits removed it).
fn shift(s: &mut Session, id: &str, dx: f64) {
    let line = s.line();
    let t = line
        .structure(id)
        .or_else(|| line.structures.first())
        .expect("a structure");
    let (id, p) = (t.id.clone(), t.position);
    s.apply(
        "ana",
        Command::MoveStructure {
            id,
            position: [p[0] + dx, p[1], p[2]],
        },
    )
    .unwrap();
}

fn assert_sound(s: &Session, at: &str) {
    let check = s.check_route_histories().unwrap();
    assert!(check.problems.is_empty(), "{at}: {:?}", check.problems);
}

/// Every row of the route histories, for comparing two projects.
#[allow(clippy::type_complexity)]
fn rows(
    s: &Session,
) -> (
    Vec<crate::store::ChangeRow>,
    Vec<crate::store::RouteRevisionRow>,
    Vec<(String, String, String)>,
) {
    let mut changes = s.store().changes().unwrap();
    changes.sort_by(|a, b| a.id.cmp(&b.id));
    let mut revisions = s.store().route_revisions(None).unwrap();
    revisions.sort_by(|a, b| a.id.cmp(&b.id));
    let mains = s
        .store()
        .route_refs()
        .unwrap()
        .into_iter()
        .map(|r| (r.route, r.name, r.revision))
        .collect();
    (changes, revisions, mains)
}

/// The project at `path` made a project of session schema 7: its route
/// histories' tables dropped (as an older program wrote it).
fn make_older(path: &Path) {
    let c = rusqlite::Connection::open(path).unwrap();
    c.execute_batch(
        "DROP TABLE vc_change; DROP TABLE vc_route_revision; DROP TABLE vc_route_ref;
         DROP TABLE vc_snapshot;
         UPDATE ols_meta SET value = '7' WHERE key = 'session_schema';",
    )
    .unwrap();
}

#[test]
fn an_alignment_point_moved_onto_another_routes_structure_takes_it_in() {
    let (_, mut s) = open("point");
    s.commit("ana", "as imported").unwrap();
    // A structure on one route only, and an alignment of another route.
    let line = s.line().clone();
    let routes = |s: &mut Session, id: &str| {
        let key = (Kind::Structure, id.to_owned());
        s.object_routes(std::slice::from_ref(&key))
            .into_iter()
            .next()
            .unwrap()
    };
    let (t, own) = line
        .structures
        .iter()
        .map(|t| (t.clone(), routes(&mut s, &t.id)))
        .find(|(_, r)| r.len() == 1)
        .expect("a structure on one route");
    let other = line
        .alignments
        .iter()
        .find(|a| !own.contains(&a.route) && a.points.len() > 1)
        .expect("another route's alignment");
    // Its middle (or last) point moved 2 m beside the structure, then away.
    let k = other.points.len() / 2;
    for (dx, on) in [(2.0, true), (400.0, false)] {
        s.apply(
            "ana",
            Command::MoveAlignmentPoint {
                route: other.id.clone(),
                index: k,
                position: [t.position[0] + dx, t.position[1], t.position[2]],
            },
        )
        .unwrap();
        // (Debug builds check every count against a whole one.)
        let r = s.commit("ana", &format!("point {dx} m beside")).unwrap();
        assert_eq!(routes(&mut s, &t.id).contains(&other.route), on, "{dx} m");
        let change = s.store().change_of(&r.id).unwrap().unwrap();
        let made: Vec<String> = s
            .store()
            .route_revisions_of(&change.id)
            .unwrap()
            .into_iter()
            .map(|x| x.route)
            .collect();
        assert!(made.contains(&other.route), "{made:?}");
        let tree = s
            .route_revision_state(&s.route_mains().unwrap()[&other.route])
            .unwrap();
        assert_eq!(
            tree.objects.contains_key(&(Kind::Structure, t.id.clone())),
            on,
            "{dx} m"
        );
        assert_eq!(
            s.rebuild_revision(&r.id).unwrap(),
            s.revision_state(&r.id).unwrap()
        );
    }
}

#[test]
fn a_commit_records_each_route_and_the_shared_tower_on_both() {
    let (_, mut s) = open("commit");
    assert!(s.route_histories_kept());
    let first = s.commit("ana", "as imported").unwrap();
    let mains = s.route_mains().unwrap();
    let names: Vec<&str> = mains.keys().map(String::as_str).collect();
    assert_eq!(names, [MODEL, "branch", "main"]);
    assert_eq!(s.route_heads("main").unwrap(), mains);
    // T3 stands on both routes: one entry on each.
    for route in ["main", "branch"] {
        let state = s.route_revision_state(&mains[route]).unwrap();
        assert!(
            state.objects.contains_key(&(Kind::Structure, "T3".into())),
            "{route}"
        );
    }
    let main_state = s.route_revision_state(&mains["main"]).unwrap();
    assert!(
        main_state
            .objects
            .contains_key(&(Kind::Structure, "T1".into()))
    );
    let model = s.route_revision_state(&mains[MODEL]).unwrap();
    assert!(model.objects.contains_key(&(Kind::Meta, "line".into())));
    assert!(!model.libraries.is_empty() || s.working_state().unwrap().libraries.is_empty());
    let check = s.check_route_histories().unwrap();
    assert!(check.problems.is_empty(), "{:?}", check.problems);
    assert!(check.extra_entries > 0);
    assert_eq!(
        s.rebuild_revision(&first.id).unwrap(),
        s.revision_state(&first.id).unwrap()
    );

    // A move of T1 (route main only): one route revision, on main.
    shift(&mut s, "T1", 0.5);
    let second = s.commit("ana", "T1 moved").unwrap();
    let change = s.store().change_of(&second.id).unwrap().unwrap();
    let made = s.store().route_revisions_of(&change.id).unwrap();
    let routes: Vec<&str> = made.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(routes, ["main"], "{made:?}");
    let history = s.route_history("main").unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].parents, [history[1].id.clone()]);
    assert_eq!(history[0].message, "T1 moved");
    assert_eq!(s.route_history("branch").unwrap().len(), 1);
    let changes = s.route_changes(&history[0].id).unwrap();
    assert!(
        changes
            .iter()
            .any(|c| c.kind == Kind::Structure && c.id == "T1" && c.what == "changed"),
        "{changes:?}"
    );

    // The shared tower moved: one change, a revision on both routes.
    shift(&mut s, "T3", 0.05);
    let third = s.commit("ana", "T3 moved").unwrap();
    let change = s.store().change_of(&third.id).unwrap().unwrap();
    let made = s.store().route_revisions_of(&change.id).unwrap();
    let routes: Vec<&str> = made.iter().map(|r| r.route.as_str()).collect();
    assert!(
        routes.contains(&"main") && routes.contains(&"branch"),
        "{routes:?}"
    );
    let mains = s.route_mains().unwrap();
    let a = s.route_revision_state(&mains["main"]).unwrap();
    let b = s.route_revision_state(&mains["branch"]).unwrap();
    let key = (Kind::Structure, "T3".to_owned());
    assert_eq!(a.objects[&key], b.objects[&key]);
    assert_sound(&s, "after T3");
    // The log's routes: the move of T3 on both routes' logs, T1's on
    // main's only.
    let log_of = |s: &Session, route: &str| -> Vec<String> {
        let id = s.route_mains().unwrap()[route].clone();
        s.route_log(&id)
            .unwrap()
            .iter()
            .flat_map(|e| e.objects.iter().map(|(_, id)| id.clone()))
            .collect()
    };
    assert!(log_of(&s, "main").contains(&"T3".to_owned()));
    assert!(log_of(&s, "branch").contains(&"T3".to_owned()));
    let first_main = &s.route_history("main").unwrap()[1];
    let t1: Vec<String> = s
        .route_log(&first_main.id)
        .unwrap()
        .iter()
        .flat_map(|e| e.objects.iter().map(|(_, id)| id.clone()))
        .collect();
    assert!(t1.contains(&"T1".to_owned()), "{t1:?}");
    let (entries, extra) = s.route_entries("main").unwrap();
    assert!(extra > 0 && entries > extra);
    assert!(s.route_histories_ms() > 0.0);
}

/// A desktop file of many revisions derived when opened as an older
/// project (`OHL_ROUTES_BENCH_FILE`: a project file to start from, e.g.
/// a synthetic country of `ohl synth country --pylons 1000`;
/// `OHL_ROUTES_BENCH_REVISIONS`: how many, default 1 000). Prints the
/// times; run by hand.
#[test]
#[ignore = "a measurement, run by hand"]
fn bench_derivation_of_many_revisions() {
    let from = std::env::var("OHL_ROUTES_BENCH_FILE").expect("OHL_ROUTES_BENCH_FILE");
    let n: usize = std::env::var("OHL_ROUTES_BENCH_REVISIONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1000);
    let path = dir("bench").join("p.ohl");
    for ext in ["", "-wal", "-shm"] {
        std::fs::remove_file(format!("{}{ext}", path.display())).ok();
    }
    std::fs::copy(&from, &path).unwrap();
    let mut s = Session::open(&path).unwrap();
    let user = s
        .users()
        .unwrap()
        .into_iter()
        .find(|(_, r)| *r == Role::Admin)
        .map(|(u, _)| u)
        .unwrap_or_else(|| {
            s.set_user("ana", "ana", Role::Admin).unwrap();
            "ana".to_owned()
        });
    let ids: Vec<String> = s.line().structures.iter().map(|x| x.id.clone()).collect();
    let routes = s.line().routes.len();
    let mut rng = Rng(42);
    let t = std::time::Instant::now();
    for k in 0..n {
        let id = &ids[rng.below(ids.len())];
        let p = s.line().structure(id).unwrap().position;
        let dx = if k % 2 == 0 { 0.01 } else { -0.01 };
        s.apply(
            &user,
            Command::MoveStructure {
                id: id.clone(),
                position: [p[0] + dx, p[1], p[2]],
            },
        )
        .unwrap();
        s.commit(&user, &format!("move {k}: {id}")).unwrap();
    }
    let made = t.elapsed().as_secs_f64();
    let recording = s.route_histories_ms();
    let (entries, extra) = s.route_entries("main").unwrap();
    let live = rows(&s);
    drop(s);
    make_older(&path);
    let t = std::time::Instant::now();
    let s = Session::open(&path).unwrap();
    let derived = t.elapsed().as_secs_f64();
    assert_eq!(rows(&s), live);
    let t = std::time::Instant::now();
    let check = s.check_route_histories().unwrap();
    let checked = t.elapsed().as_secs_f64();
    assert!(check.problems.is_empty());
    eprintln!(
        "{} structures, {routes} routes, {n} revisions: made in {made:.1} s ({recording:.0} ms recording the route histories); opened as an older project and derived in {derived:.2} s (the same rows); checked in {checked:.1} s; {entries} route tree entries at main, {extra} extra (objects on several routes)",
        ids.len()
    );
}

#[test]
fn tags_per_route_and_snapshots() {
    let (_, mut s) = open("tags");
    s.commit("ana", "as imported").unwrap();
    let at = s
        .tag_route("ben", "branch", "issued", None, "for construction")
        .unwrap();
    assert_eq!(s.resolve_route_revision("branch:issued").unwrap(), at);
    assert!(s.tag_route("ben", "branch", "issued", None, "").is_err());
    assert!(s.tag_route("vic", "branch", "other", None, "").is_err());
    assert!(s.tag_route("ben", "branch", "a:b", None, "").is_err());
    // A route revision of another route is refused.
    let main_rev = s.route_mains().unwrap()["main"].clone();
    assert!(
        s.tag_route("ben", "branch", "x", Some(&main_rev), "")
            .is_err()
    );
    // A user with a working set tags only its routes.
    s.set_working_set("ben", Some(["main".to_owned()].into()))
        .unwrap();
    assert!(s.tag_route("ben", "branch", "y", None, "").is_err());
    s.tag_route("ben", "main", "y", None, "").unwrap();
    // Snapshots: admins only; every route's main.
    assert!(s.take_snapshot("ben", "net-1", "").is_err());
    let snap = s.take_snapshot("ana", "net-1", "before the works").unwrap();
    assert_eq!(snap.routes, s.route_mains().unwrap());
    assert!(s.take_snapshot("ana", "net-1", "").is_err());
    // A tag of the whole line: a tag on every route and a snapshot.
    shift(&mut s, "T1", 0.5);
    s.commit("ana", "T1 moved").unwrap();
    s.tag("ana", "IFC rev B", None, "").unwrap();
    let snaps = s.snapshots().unwrap();
    let b = snaps.iter().find(|x| x.name == "IFC rev B").unwrap();
    assert_eq!(b.routes, s.route_mains().unwrap());
    let refs = s.route_refs().unwrap();
    for route in ["main", "branch", MODEL] {
        assert!(
            refs.iter()
                .any(|r| r.route == route && r.name == "IFC rev B" && r.kind == "tag"),
            "{route}"
        );
    }
}

/// Random edits over the two routes sharing T3, committed now and then,
/// with a branch merged back: every revision rebuilt to the bit from its
/// route revisions, an object on several routes the same on each (the
/// rebuild refuses otherwise); the route histories derived from the
/// history alone (an older project opened) the same, row for row.
#[test]
fn random_edits_rebuild_and_derive_to_the_bit() {
    let seeds: u64 = std::env::var("OHL_ROUTES_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    let mut commits = 0;
    let mut shared_changes = 0;
    for seed in 1..=seeds {
        let (path, mut s) = open(&format!("random-{seed}"));
        let mut rng = Rng(seed * 104_729 + 7);
        s.commit("ana", "as imported").unwrap();
        for step in 0..40 {
            let at = format!("seed {seed} step {step}");
            let c = crate::in_place_tests::command(&s, &mut rng);
            s.apply("ana", c).ok();
            if rng.below(4) == 0 && s.status().map(|x| !x.changes.is_empty()).unwrap_or(false) {
                let r = s.commit("ana", &format!("step {step}")).unwrap();
                commits += 1;
                let change = s.store().change_of(&r.id).unwrap().unwrap();
                let made = s.store().route_revisions_of(&change.id).unwrap();
                if made.iter().filter(|x| x.route != MODEL).count() > 1 {
                    shared_changes += 1;
                }
                assert_eq!(
                    s.rebuild_revision(&r.id).unwrap(),
                    s.revision_state(&r.id).unwrap(),
                    "{at}"
                );
            }
            if step == 20 {
                // A branch with its own commit, then merged back.
                if s.status().map(|x| !x.changes.is_empty()).unwrap_or(false) {
                    s.commit("ana", "before the branch").unwrap();
                }
                s.create_branch("ana", "work", None).unwrap();
                s.checkout("ana", "work").unwrap();
                shift(&mut s, "T3", 0.02);
                s.commit("ana", "T3 on the branch").unwrap();
                s.checkout("ana", "main").unwrap();
                shift(&mut s, "T1", 0.02);
                s.commit("ana", "T1 on main").unwrap();
                s.merge("ana", "work", None, &Choices::new()).unwrap();
            }
        }
        assert_sound(&s, &format!("seed {seed}"));
        let live = rows(&s);
        drop(s);
        make_older(&path);
        let s = Session::open(&path).unwrap();
        assert_eq!(
            s.store().meta("session_schema").unwrap(),
            Some(crate::SCHEMA_VERSION.to_string())
        );
        let derived = rows(&s);
        assert_eq!(live.0, derived.0, "seed {seed}: changes");
        assert_eq!(live.1, derived.1, "seed {seed}: route revisions");
        assert_eq!(live.2, derived.2, "seed {seed}: mains");
        assert_sound(&s, &format!("seed {seed} derived"));
    }
    eprintln!("{commits} commits, {shared_changes} over several routes");
    assert!(commits > 10 && shared_changes > 0);
}

#[test]
fn an_older_project_opens_read_only_and_derives_in_memory() {
    let (path, mut s) = open("older");
    s.commit("ana", "as imported").unwrap();
    shift(&mut s, "T3", 0.1);
    s.commit("ana", "T3 moved").unwrap();
    s.tag("ana", "issued", None, "").unwrap();
    let live = rows(&s);
    drop(s);
    make_older(&path);
    let bytes = std::fs::read(&path).unwrap();
    let r = Session::open_read_only(&path).unwrap();
    assert_eq!(rows(&r).1, live.1);
    assert!(r.snapshots().unwrap().iter().any(|x| x.name == "issued"));
    drop(r);
    // The file itself untouched.
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

/// Route revision ids made before 2026-12-12 (without the revision of the
/// whole line) stay valid: the project opens, its histories check sound
/// and its next commit builds on them; an id of neither rule is told.
#[test]
fn route_revision_ids_of_before_stay_valid() {
    let (path, mut s) = open("ids-before");
    let first = s.commit("ana", "as imported").unwrap();
    drop(s);
    // Each route revision given the id of the rule of before.
    let c = rusqlite::Connection::open(&path).unwrap();
    let rows: Vec<(String, String, String, String)> = c
        .prepare("SELECT id, route, parents, tree FROM vc_route_revision ORDER BY route")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(!rows.is_empty());
    let none: Vec<String> = Vec::new();
    let made = crate::route_histories::made_hash(
        rows.iter()
            .map(|(_, route, _, tree)| (route.as_str(), tree.as_str(), none.as_slice())),
    );
    let mut old_ids = BTreeSet::new();
    let mut by_route = BTreeMap::new();
    for (id, route, parents, tree) in &rows {
        let parents: Vec<String> = serde_json::from_str(parents).unwrap();
        assert!(parents.is_empty(), "the first commit's");
        let new = crate::route_histories::route_revision_id(
            route,
            tree,
            &parents,
            "ana",
            "as imported",
            &made,
        );
        assert_eq!(*id, new, "made by the rule of today");
        let old = crate::versions::hash(&crate::versions::canonical(&serde_json::json!({
            "route": route,
            "tree": tree,
            "parents": parents,
            "author": "ana",
            "message": "as imported",
        })));
        assert_ne!(old, new);
        for sql in [
            "UPDATE vc_route_revision SET id = ?1 WHERE id = ?2",
            "UPDATE vc_route_ref SET revision = ?1 WHERE revision = ?2",
        ] {
            c.execute(sql, rusqlite::params![old, id]).unwrap();
        }
        by_route.insert(route.clone(), old.clone());
        old_ids.insert(old);
    }
    // The change's id named those ids then.
    let change = crate::route_histories::change_id(&first.id, "commit", &by_route);
    for sql in [
        "UPDATE vc_change SET id = ?1",
        "UPDATE vc_route_revision SET change = ?1",
    ] {
        c.execute(sql, rusqlite::params![change]).unwrap();
    }
    drop(c);
    let mut s = Session::open(&path).unwrap();
    assert_sound(&s, "ids of before");
    shift(&mut s, "T1", 0.5);
    s.commit("ana", "moved").unwrap();
    assert_sound(&s, "a commit on ids of before");
    let main = s.route_mains().unwrap()["main"].clone();
    let r = s.route_revision(&main).unwrap();
    assert_eq!(r.parents.len(), 1);
    assert!(old_ids.contains(&r.parents[0]), "built on the id of before");
    drop(s);
    // An id of neither rule: told.
    let c = rusqlite::Connection::open(&path).unwrap();
    for sql in [
        "UPDATE vc_route_revision SET id = ?1 WHERE id = ?2",
        "UPDATE vc_route_ref SET revision = ?1 WHERE revision = ?2",
    ] {
        c.execute(sql, rusqlite::params!["f".repeat(64), main])
            .unwrap();
    }
    drop(c);
    let s = Session::open(&path).unwrap();
    let check = s.check_route_histories().unwrap();
    assert!(
        check
            .problems
            .iter()
            .any(|p| p.contains("its id is not that of its content")),
        "{:?}",
        check.problems
    );
}

/// The one case left where two changes make the same route revision
/// (2026-12-12): the same change on every route, by one user under one
/// message, from two revisions whose routes are the same (a merge
/// changing nothing between them) — the second commit refused, nothing
/// written; with another message it is made, and the histories stay
/// sound.
#[test]
fn the_same_change_from_bases_with_the_same_routes_is_refused() {
    let (_, mut s) = open("same-bases");
    s.commit("ana", "as imported").unwrap();
    // On `work` and on main the same move: the merge changes no route.
    s.create_branch("ana", "work", None).unwrap();
    s.checkout("ana", "work").unwrap();
    shift(&mut s, "T1", 0.5);
    s.commit("ana", "T1 moved").unwrap();
    s.checkout("ana", "main").unwrap();
    shift(&mut s, "T1", 0.5);
    let x = s.commit("ana", "T1 moved on main").unwrap();
    let merged = s.merge("ana", "work", None, &Choices::new()).unwrap();
    let y = s.head_revision().unwrap().unwrap();
    assert_ne!(x.id, y, "{merged:?}");
    assert_eq!(s.route_heads(&x.id).unwrap(), s.route_heads(&y).unwrap());
    // From each, the same change under one message.
    for (name, from) in [("p", x.id.as_str()), ("q", y.as_str())] {
        s.create_branch("ana", name, Some(from)).unwrap();
    }
    s.checkout("ana", "p").unwrap();
    shift(&mut s, "T2", 0.5);
    s.commit("ana", "T2 moved").unwrap();
    s.checkout("ana", "q").unwrap();
    shift(&mut s, "T2", 0.5);
    let before = s.store().changes().unwrap().len();
    let e = s.commit("ana", "T2 moved").unwrap_err();
    assert!(e.to_string().contains("another message"), "{e}");
    assert_eq!(
        s.store().changes().unwrap().len(),
        before,
        "nothing written"
    );
    s.commit("ana", "T2 moved on q").unwrap();
    assert_sound(&s, "after");
}
