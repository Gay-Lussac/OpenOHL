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
use crate::in_place_tests::{Rng, command, settings_command};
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

/// A command: the in-place tests', the settings', or a structure moved a
/// little (as a hand does) or far.
fn any(s: &Session, rng: &mut Rng) -> Command {
    match rng.below(10) {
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
