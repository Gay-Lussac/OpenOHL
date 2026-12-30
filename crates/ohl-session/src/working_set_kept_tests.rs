// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A working set brought up to date only as far as a change reaches
//! ([`crate::working_set::Look::kept`]) against the same worked out again
//! whole by the whole scan (no index by place): the same objects, rows,
//! users of its structures, bounds and stations, after each of many random
//! commands on a line of two routes sharing a tower, with sections of no
//! route beside them.

use super::*;
use crate::in_place_tests::{Rng, command, route_command, settings_command};
use crate::shared::User;
use crate::working_set::{Extent, Pick, RouteParts};

thread_local! {
    /// The routes' parts left after a change, of those kept before it.
    static PARTS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

struct Set {
    picks: Vec<Pick>,
    perimeter: f64,
    extent: Extent,
    users: BTreeMap<String, Vec<User>>,
}

fn open(name: &str) -> Session {
    crate::places::TEST_CELL.with(|c| c.set(50.0));
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-ws-kept-{}-{name}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::open(&dir.join("p.ohl")).unwrap();
    s.import(&crate::shared_tests::line(), "ana").unwrap();
    // Beside the branch: within a perimeter of 100 m, about at its edge,
    // beyond it; and farther than an alignment is read.
    for (p, dx) in [("P", 60.0), ("Q", 101.0), ("R", 250.0), ("Z", 700.0)] {
        crate::working_set_tests::beside(&mut s, p, dx);
    }
    s
}

fn sets(s: &mut Session) -> Vec<Set> {
    let route = |r: &str| Pick::Route { route: r.into() };
    let picks = [
        vec![route("main")],
        vec![route("branch")],
        vec![route("branch"), route("main")],
        vec![Pick::Stations {
            route: "main".into(),
            alignment: None,
            from: 0.0,
            to: 300.0,
        }],
        vec![Pick::Structures {
            route: "branch".into(),
            from: "T3".into(),
            to: "T6".into(),
        }],
        vec![Pick::Area {
            polygon: vec![
                [500.0, -50.0],
                [760.0, -50.0],
                [760.0, 200.0],
                [500.0, 200.0],
            ],
        }],
        vec![route("a route made later")],
    ];
    let mut out = Vec::new();
    for picks in picks {
        for perimeter in [0.0, 100.0, 400.0] {
            let extent = s.extent_within(&picks, perimeter);
            let users = s.extent_users(&extent);
            out.push(Set {
                picks: picks.clone(),
                perimeter,
                extent,
                users,
            });
        }
    }
    out
}

/// A command: the in-place tests', the settings', one of the alignments and
/// the routes, or a structure moved a little (as a hand does) or far.
fn any(s: &Session, rng: &mut Rng) -> Command {
    match rng.below(12) {
        0..=3 if !s.line().structures.is_empty() => {
            let line = s.line();
            let t = &line.structures[rng.below(line.structures.len())];
            let by = [0.05, 1.0, 5.0, 150.0][rng.below(4)];
            Command::MoveStructure {
                id: t.id.clone(),
                position: [
                    t.position[0] + by * (2.0 * rng.f() - 1.0),
                    t.position[1] + by * (2.0 * rng.f() - 1.0),
                    t.position[2] + if rng.below(3) == 0 { 0.5 } else { 0.0 },
                ],
            }
        }
        4 => settings_command(s, rng),
        10 | 11 => route_command(s, rng),
        _ => command(s, rng),
    }
}

/// Every set after `changed`, kept where it can be, against the whole
/// scan; how many were kept, and why the others were not.
fn follow(
    s: &mut Session,
    sets: &mut [Set],
    parts: &mut RouteParts,
    changed: &BTreeSet<(Kind, String)>,
    whys: &mut BTreeMap<&'static str, usize>,
    at: &str,
) -> usize {
    let reach = s.reach_taken();
    let mut kept = 0;
    // The routes' parts kept: each one left is the one made again.
    let look = s.look();
    let touched = look.touched(&reach, changed);
    let held = parts.iter().count();
    parts.follow(touched.as_ref());
    for (r, p) in parts.iter() {
        let again = look.route_part(r, &[0.0, 100.0, 400.0], false);
        assert_eq!(Some(p), again.as_ref(), "{at}: the part of {r} kept");
    }
    PARTS.with(|c| {
        let (a, b) = c.get();
        c.set((a + parts.iter().count(), b + held));
    });
    for set in sets {
        let mut old = set.extent.clone();
        let old_users = set.users.clone();
        // The oracle: every object looked at, no index by place.
        s.set_whole_scan(true);
        let whole = s.extent_within(&set.picks, set.perimeter);
        let rows = s.rows_for(&old, &old_users, &whole, changed);
        let users = s.extent_users(&whole);
        s.set_whole_scan(false);
        let look = s.look();
        let said = format!("{at}: {:?} within {} m", set.picks, set.perimeter);
        // Worked out again side by side, or by one: the same.
        assert_eq!(
            look.extent_within(&set.picks, set.perimeter),
            whole,
            "{said}"
        );
        // Put together by route, each worked out once.
        let mut routes = BTreeSet::new();
        let whole_routes = set.picks.iter().all(|p| match p {
            Pick::Route { route } => routes.insert(route.clone()) || true,
            _ => false,
        });
        let (missing, perimeters) = parts.missing(&routes, &[0.0, 100.0, 400.0]);
        for r in missing {
            if let Some(p) = look.route_part(&r, &perimeters, true) {
                parts.keep(r, p);
            }
        }
        // What the perimeter's sections read worked out before for every
        // other set only: the same either way.
        if set.picks.len() % 2 == 1 {
            look.near_reads(parts, &[(&set.picks, set.perimeter)]);
        }
        match look.of_parts(&set.picks, set.perimeter, parts) {
            Some((mut e, u)) => {
                assert!(whole_routes, "{said}");
                e.summary.notes.clone_from(&whole.summary.notes);
                assert_eq!(e, whole, "{said}: by route");
                assert_eq!(u, users, "{said}: users by route");
            }
            None => assert!(!whole_routes, "{said}"),
        }
        let crossed = look.crossed(&reach, set.perimeter);
        match look.kept(
            &set.picks,
            &reach,
            crossed,
            touched.as_ref(),
            &mut old,
            &old_users,
            changed,
        ) {
            Ok(mut mine) => {
                kept += 1;
                assert_eq!(old, whole, "{said}");
                let touched = look.users_touched(&reach, changed);
                let partly = look.users_at(&old, &touched);
                let mut now = old_users.clone();
                for id in &touched {
                    match partly.get(id) {
                        Some(u) => now.insert(id.clone(), u.clone()),
                        None => now.remove(id),
                    };
                }
                assert_eq!(now, users, "{said}: users");
                mine.users = (now != old_users).then_some(now);
                assert_eq!(mine, rows, "{said}: rows");
            }
            Err(why) => {
                assert_eq!(old, set.extent, "{said}: left as it was");
                *whys.entry(why).or_default() += 1;
            }
        }
        set.extent = whole;
        set.users = users;
    }
    kept
}

#[test]
fn a_set_kept_is_the_set_worked_out_whole() {
    let (mut kept, mut applied) = (0, 0);
    let mut whys = BTreeMap::new();
    for seed in 1..=4 {
        let mut s = open(&format!("random-{seed}"));
        let mut rng = Rng(seed);
        let mut sets = sets(&mut s);
        let mut parts = RouteParts::default();
        assert_eq!(s.reach_taken().whole, Some("the index by place made again"));
        for step in 0..150 {
            let done = match rng.below(12) {
                0 => s.undo("ana").map(Some),
                1 => s.redo("ana").map(Some),
                // A unit of work that fails after its command.
                2 => {
                    let c = any(&s, &mut rng);
                    let _ = s.unit(|s| {
                        s.apply("ana", c)?;
                        Err::<(), _>(refused("taken back"))
                    });
                    Ok(None)
                }
                _ => {
                    let c = any(&s, &mut rng);
                    s.apply("ana", c).map(Some)
                }
            };
            let Ok(done) = done else { continue };
            applied += 1;
            let changed: BTreeSet<(Kind, String)> = done
                .map(|a| a.objects.into_iter().collect())
                .unwrap_or_default();
            kept += follow(
                &mut s,
                &mut sets,
                &mut parts,
                &changed,
                &mut whys,
                &format!("seed {seed}, step {step}, {changed:?}"),
            );
            s.check_kept().unwrap();
        }
    }
    println!("{applied} commands, {kept} sets kept, worked out whole: {whys:?}");
    assert!(applied > 200, "{applied} commands");
    assert!(kept > 500, "{kept} sets kept");
    assert!(whys.len() >= 4, "{whys:?}");
    let (left, held) = PARTS.with(std::cell::Cell::get);
    println!("{left} of {held} routes' parts stayed");
    assert!(left > 50, "{left} of {held}");
}

/// The index by place follows a structure's move with the alignment point
/// tied to it, and a structure of no route beside the alignment comes onto
/// it as it passes.
#[test]
fn an_alignment_moved_takes_the_structures_beside_it() {
    let mut s = open("beside");
    let mut sets = sets(&mut s);
    let mut parts = RouteParts::default();
    s.reach_taken();
    let mut whys = BTreeMap::new();
    for dy in [0.4, 3.0, 40.0, -40.0, -3.4] {
        let p = s.line().structure("T3").unwrap().position;
        let a = s
            .apply(
                "ana",
                Command::MoveStructure {
                    id: "T3".into(),
                    position: [p[0], p[1] + dy, p[2]],
                },
            )
            .unwrap();
        let changed: BTreeSet<(Kind, String)> = a.objects.into_iter().collect();
        assert!(
            changed.iter().any(|(k, _)| *k == Kind::AlignmentPoint),
            "its point goes with it"
        );
        assert!(s.places.is_some(), "followed, not dropped");
        let kept = follow(
            &mut s,
            &mut sets,
            &mut parts,
            &changed,
            &mut whys,
            &format!("{dy} m"),
        );
        assert!(kept > 0 || dy.abs() > 1.0, "{dy} m: {whys:?}");
    }
}

/// Another route's section ends on another set of a shared tower: what
/// uses the tower from outside is told anew.
#[test]
fn a_shared_towers_users_follow_a_set_changed_from_outside() {
    let mut s = open("users");
    // (Its jumper ends on the old set: gone first.)
    s.apply(
        "ana",
        Command::Delete {
            kind: Kind::Jumper,
            id: "J-T3-branch".into(),
            confirm: true,
        },
    )
    .unwrap();
    let mut sets = sets(&mut s);
    let mut parts = RouteParts::default();
    s.reach_taken();
    let mut section = (s.line().sections.iter())
        .find(|x| x.id == "S3")
        .unwrap()
        .clone();
    (section.points.iter_mut())
        .find(|p| p.structure == "T3")
        .unwrap()
        .set = 7;
    let was = sets[0].users.clone();
    let a = s
        .apply(
            "ana",
            Command::Put {
                kind: Kind::Section,
                id: "S3".into(),
                value: serde_json::to_value(&section).unwrap(),
                ord: None,
            },
        )
        .unwrap();
    let changed: BTreeSet<(Kind, String)> = a.objects.into_iter().collect();
    let mut whys = BTreeMap::new();
    follow(
        &mut s,
        &mut sets,
        &mut parts,
        &changed,
        &mut whys,
        "another set",
    );
    assert_ne!(sets[0].users.get("T3"), was.get("T3"), "{changed:?}");
    // (Connected otherwise: worked out again, not kept — but those of a
    // route there is not.)
    assert_eq!(whys.values().sum::<usize>(), sets.len() - 3, "{whys:?}");
}

/// `value` put as object `kind`/`id`.
fn put(kind: Kind, id: &str, value: impl serde::Serialize) -> Command {
    Command::Put {
        kind,
        id: id.into(),
        value: serde_json::to_value(value).unwrap(),
        ord: None,
    }
}

/// The sets and the routes' parts after `c`, each compared with the same
/// worked out again whole.
fn after(s: &mut Session, sets: &mut [Set], parts: &mut RouteParts, c: Command, at: &str) {
    let a = s.apply("ana", c).unwrap();
    let changed: BTreeSet<(Kind, String)> = a.objects.into_iter().collect();
    follow(s, sets, parts, &changed, &mut BTreeMap::new(), at);
}

/// A structure without a wire put on a route: nothing the route held
/// refers to it, or is referred to by it; the route brings it all the
/// same, and the section near it alone comes into the perimeter.
#[test]
fn a_lone_structure_put_on_a_route_comes_with_it() {
    let mut s = open("lone");
    // Far from every route.
    crate::working_set_tests::beside(&mut s, "Y", 3000.0);
    let mut sets = sets(&mut s);
    let mut parts = RouteParts::default();
    s.reach_taken();
    follow(
        &mut s,
        &mut sets,
        &mut parts,
        &BTreeSet::new(),
        &mut BTreeMap::new(),
        "at rest",
    );
    assert!(parts.iter().any(|(r, _)| r == "main"));
    let y = s.line().structure("Y2").unwrap().position;
    let mut lone = s.line().structure("T1").unwrap().clone();
    lone.id = "LONE".into();
    lone.position = [y[0] + 50.0, y[1], y[2]];
    lone.routes = vec!["main".into()];
    let near = (Kind::Section, "YS".to_owned());
    // (Within 100 m: the second of the sets of route main.)
    assert_eq!(sets[1].perimeter, 100.0);
    assert!(!sets[1].extent.keep.contains(&near));
    let c = put(Kind::Structure, "LONE", &lone);
    after(&mut s, &mut sets, &mut parts, c, "a lone structure");
    let of = &sets[1].extent;
    assert!(of.wanted.contains(&(Kind::Structure, "LONE".into())));
    assert!(
        of.near.contains(&near),
        "within 50 m of the structure alone"
    );
    assert!(!sets[0].extent.keep.contains(&near), "no perimeter");
}

/// Another route's alignment comes near what a route's sections read: its
/// part is worked out again, though nothing it held changed.
#[test]
fn an_alignment_coming_near_is_read_with_a_route() {
    let mut s = open("way");
    let line = s.line().clone();
    let mut route = line.routes.iter().find(|r| r.id == "main").unwrap().clone();
    route.id = "far".into();
    route.name = "far".into();
    let mut alignment = (line.alignments.iter())
        .find(|a| a.route == "main")
        .unwrap()
        .clone();
    let mut point = line.alignment_points[0].clone();
    point.structure = None;
    alignment.id = "FAR".into();
    alignment.route = "far".into();
    alignment.points = vec!["FAR-1".into(), "FAR-2".into()];
    let at = |x: f64, y: f64, id: &str| {
        let mut p = point.clone();
        p.id = id.into();
        p.position[0] = x;
        p.position[1] = y;
        put(Kind::AlignmentPoint, id, &p)
    };
    let commands = vec![
        put(Kind::Route, "far", &route),
        at(0.0, -2000.0, "FAR-1"),
        at(1000.0, -2000.0, "FAR-2"),
        put(Kind::Alignment, "FAR", &alignment),
    ];
    s.apply("ana", Command::Batch { commands }).unwrap();
    let mut sets = sets(&mut s);
    let mut parts = RouteParts::default();
    s.reach_taken();
    follow(
        &mut s,
        &mut sets,
        &mut parts,
        &BTreeSet::new(),
        &mut BTreeMap::new(),
        "at rest",
    );
    let read = (Kind::Alignment, "FAR".to_owned());
    assert_eq!(sets[4].perimeter, 100.0);
    assert!(!sets[4].extent.keep.contains(&read), "2 km away");
    let c = at(1000.0, -200.0, "FAR-2");
    after(&mut s, &mut sets, &mut parts, c, "the alignment nearer");
    assert!(sets[4].extent.near.contains(&read), "within 500 m");
}

/// An alignment point `id` at (x, y), tied to `structure`.
fn point(s: &Session, id: &str, x: f64, y: f64, structure: Option<&str>) -> Command {
    let mut p = s.line().alignment_points[0].clone();
    p.id = id.into();
    (p.position[0], p.position[1]) = (x, y);
    p.structure = structure.map(Into::into);
    put(Kind::AlignmentPoint, id, &p)
}

/// Routes and alignments that come and go far from every structure, or
/// beside a set only: each set follows, the one of a route there was not
/// yet too.
#[test]
fn routes_and_alignments_come_and_go() {
    let mut s = open("come-and-go");
    let later = "a route made later";
    let points = [
        ("F1", 0.0, -2000.0),
        ("F2", 1000.0, -2000.0),
        ("G1", 0.0, -3000.0),
        ("G2", 1000.0, -3000.0),
        ("N1", 0.0, -200.0),
        ("N2", 1000.0, -200.0),
    ];
    let commands = (points.iter())
        .map(|(id, x, y)| point(&s, id, *x, *y, None))
        .collect();
    s.apply("ana", Command::Batch { commands }).unwrap();
    let mut sets = sets(&mut s);
    let mut parts = RouteParts::default();
    s.reach_taken();
    follow(
        &mut s,
        &mut sets,
        &mut parts,
        &BTreeSet::new(),
        &mut BTreeMap::new(),
        "at rest",
    );
    let alignment = |id: &str, route: &str, points: [&str; 2]| {
        let points = points.map(Into::into).to_vec();
        let a = ohl_line::Alignment::new(id, route, points);
        put(Kind::Alignment, id, &a)
    };
    let gone = |kind: Kind, id: &str| Command::Delete {
        kind,
        id: id.into(),
        confirm: true,
    };
    let n = sets.len();
    let (main, near, made) = (0, 4, n - 3);
    assert_eq!(sets[near].perimeter, 100.0);
    let key = |k: Kind, id: &str| (k, id.to_owned());
    let route = ohl_line::Route::new(later, later);
    let mut go = |s: &mut Session, sets: &mut [Set], c: Command, at: &str| {
        after(s, sets, &mut parts, c, at);
        assert!(s.places.is_some(), "{at}: followed");
        s.check_kept().unwrap();
    };
    go(
        &mut s,
        &mut sets,
        put(Kind::Route, later, &route),
        "a route",
    );
    let of = |sets: &[Set], k: usize, x: &(Kind, String)| sets[k].extent.wanted.contains(x);
    assert!(of(&sets, made, &key(Kind::Route, later)));
    let c = alignment("F", later, ["F1", "F2"]);
    go(&mut s, &mut sets, c, "its alignment");
    assert!(of(&sets, made, &key(Kind::AlignmentPoint, "F1")));
    let c = alignment("G", "main", ["G1", "G2"]);
    go(&mut s, &mut sets, c, "one more of main");
    assert!(of(&sets, main, &key(Kind::Alignment, "G")));
    let c = alignment("N", later, ["N1", "N2"]);
    go(&mut s, &mut sets, c, "one near the branch");
    let read = key(Kind::Alignment, "N");
    assert!(sets[near].extent.near.contains(&read), "within 500 m");
    let c = alignment("G", later, ["G1", "F2"]);
    go(&mut s, &mut sets, c, "on another route");
    assert!(!of(&sets, main, &key(Kind::Alignment, "G")));
    for id in ["N", "G", "F"] {
        go(&mut s, &mut sets, gone(Kind::Alignment, id), "deleted");
    }
    go(&mut s, &mut sets, gone(Kind::Route, later), "deleted");
    assert!(sets[made].extent.wanted.is_empty());
    assert!(!sets[near].extent.near.contains(&read));
}

/// A structure that names its routes itself: what uses it from outside
/// shows the routes of an alignment point tied to it, which follow the
/// alignment though neither the point nor the structure changes.
#[test]
fn a_points_routes_follow_its_alignment_in_a_towers_users() {
    let mut s = open("point-users");
    let mut t2 = s.line().structure("T2").unwrap().clone();
    t2.routes = vec!["main".into()];
    let at = t2.position;
    let far = ohl_line::Route::new("far", "far");
    let through = |route: &str| {
        let points = vec!["TP".into(), "TQ".into()];
        let a = ohl_line::Alignment::new("TA", route, points);
        put(Kind::Alignment, "TA", &a)
    };
    let commands = vec![
        put(Kind::Structure, "T2", &t2),
        put(Kind::Route, "far", &far),
        put(Kind::Route, "other", ohl_line::Route::new("other", "o")),
        point(&s, "TP", at[0], at[1], Some("T2")),
        point(&s, "TQ", at[0], -900.0, None),
        through("far"),
    ];
    s.apply("ana", Command::Batch { commands }).unwrap();
    let mut sets = sets(&mut s);
    let mut parts = RouteParts::default();
    s.reach_taken();
    follow(
        &mut s,
        &mut sets,
        &mut parts,
        &BTreeSet::new(),
        &mut BTreeMap::new(),
        "at rest",
    );
    let shown = |sets: &[Set]| -> Vec<String> {
        let users = sets[0].users.get("T2").into_iter().flatten();
        (users.filter(|u| u.id == "TP"))
            .flat_map(|u| u.routes.clone())
            .collect()
    };
    assert_eq!(shown(&sets), ["far"]);
    let c = through("other");
    after(&mut s, &mut sets, &mut parts, c, "on another route");
    assert_eq!(shown(&sets), ["other"]);
    // Both ways a set may follow: the route's part without a perimeter is
    // not left as it was, and the tower's users are asked about again.
    let mut alone = RouteParts::default();
    alone.missing(&["main".to_owned()].into(), &[0.0]);
    let part = s.look().route_part("main", &[0.0], true).unwrap();
    alone.keep("main".into(), part);
    let a = s.apply("ana", through("far")).unwrap();
    let changed: BTreeSet<(Kind, String)> = a.objects.into_iter().collect();
    let reach = s.reach_taken();
    let look = s.look();
    alone.follow(look.touched(&reach, &changed).as_ref());
    assert_eq!(alone.iter().count(), 0);
    assert!(look.users_touched(&reach, &changed).contains("T2"));
}

/// A point put into an alignment far from both its neighbours: a structure
/// of no route halfway to it from the one before (and away from the one
/// after) is on the alignment's route from then on.
#[test]
fn a_structure_beside_a_new_segment_comes_onto_the_route() {
    let mut s = open("new-segment");
    let mut x = s.line().structure("T1").unwrap().clone();
    x.id = "X".into();
    // Between P1 (0, 0) and the point put in.
    x.position = [150.0, -1500.0, 500.0];
    s.apply("ana", put(Kind::Structure, "X", &x)).unwrap();
    s.ensure_places();
    let routes = |s: &mut Session| s.object_routes(&[(Kind::Structure, "X".into())]).remove(0);
    assert!(routes(&mut s).is_empty());
    let c = Command::InsertAlignmentPoint {
        route: "main".into(),
        index: 1,
        position: [300.0, -3000.0, 500.0],
        point: None,
    };
    s.apply("ana", c).unwrap();
    assert!(s.places.is_some(), "followed");
    s.check_kept().unwrap();
    assert!(routes(&mut s).contains("main"));
    let c = Command::RemoveAlignmentPoint {
        route: "main".into(),
        index: 1,
    };
    s.apply("ana", c).unwrap();
    s.check_kept().unwrap();
    assert!(routes(&mut s).is_empty());
}
