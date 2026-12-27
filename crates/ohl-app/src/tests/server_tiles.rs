// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The aerial photos of the server joined under the plan (O50): asked for,
//! kept on this computer, drawn as the server allows, on a throwaway
//! PostgreSQL cluster with the synthetic country and invented pictures;
//! and those kept, in a working set exported for offline work.

use std::path::Path;
use std::time::Duration;

use ohl_background::cache::{Owner, TileCache};
use ohl_background::corridor::Corridor;
use ohl_background::height::UNWATCHED;
use ohl_background::make::{Wish, make};
use ohl_background::photo::{Key, PhotoStore};
use ohl_server::client::{NetJoin, join_network};
use ohl_server::fetch::{self, BackgroundKind};
use ohl_server::network::NetOptions;
use ohl_server::server::{Options, Server};
use ohl_session::rights::{RightsCommand as R, Scope, Subject};
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_store_pg::Network;

use super::network_branches::{app_on, join, load, network_of, until};
use super::*;
use crate::scene::Layer;
use crate::server_tiles::{self, ServerTiles};

/// A background file in `dir`: an invented picture of 1 m pixels, 1024 m
/// wide, around each of `places`, sharp within 500 m of them.
fn background(dir: &Path, places: &[[f64; 2]]) -> PathBuf {
    let photos = dir.join("photos");
    std::fs::create_dir_all(&photos).unwrap();
    for (k, p) in places.iter().enumerate() {
        let img = image::RgbImage::from_fn(1024, 1024, |x, y| {
            // Fields along a slanting road, with furrows.
            let (x, y) = (x as f32, y as f32);
            let (u, v) = (0.94 * x + 0.34 * y, 0.94 * y - 0.34 * x);
            if (v - 330.0).abs() < 4.0 {
                return image::Rgb([176, 172, 164]);
            }
            let row = (v - 330.0).div_euclid(120.0);
            let field = ((u + 77.0 * row).div_euclid(170.0) * 3.0 + row * 5.0).rem_euclid(7.0);
            let furrow = 5.0 * (u * 0.7 + field).sin();
            let [r, g, b] = [
                [118.0, 134.0, 84.0],
                [148.0, 142.0, 98.0],
                [92.0, 116.0, 70.0],
                [134.0, 118.0, 88.0],
                [106.0, 128.0, 76.0],
                [158.0, 150.0, 112.0],
                [82.0, 104.0, 66.0],
            ][field as usize];
            image::Rgb([r + furrow, g + furrow, b + furrow].map(|c| c as u8))
        });
        let name = photos.join(format!("p{k}.png"));
        img.save(&name).unwrap();
        let (x, y) = (p[0].floor() - 511.5, p[1].floor() + 511.5);
        let world = format!("1\n0\n0\n-1\n{x}\n{y}\n");
        std::fs::write(name.with_extension("pgw"), world).unwrap();
    }
    let wish = Wish {
        file: dir.join("back.ohlbg"),
        photos: vec![photos],
        beyond: 8.0,
        photo_credit: Some("Invented Survey".into()),
        ..Wish::default()
    };
    let corridor = Corridor {
        lines: places.iter().map(|p| vec![*p]).collect(),
        beside: 0,
    };
    make(&wish, "", corridor, &UNWATCHED, &mut |_| true)
        .unwrap()
        .unwrap();
    wish.file
}

fn tiles<'a>(h: &'a mut Harness<'static, App>) -> &'a ServerTiles {
    &h.state_mut().ready().unwrap().model.server_tiles
}

/// The plan over `p`, a pixel a metre, until nothing is on its way.
fn look(h: &mut Harness<'static, App>, p: [f64; 2]) -> usize {
    h.state_mut().show_tab(crate::app::Tab::Plan);
    h.state_mut().ready().unwrap().plan.set_view(p, 1.0);
    let mut quiet = 0;
    until(h, "the photos", |h| {
        quiet = if tiles(h).at_rest() { quiet + 1 } else { 0 };
        quiet > 5
    });
    h.state_mut().ready().unwrap().plan.photos_drawn()
}

/// The plan with the photos, for the user guide (`OHL_SHOTS`, made as
/// `USER=tester`).
fn picture(h: &mut Harness<'static, App>) {
    let Ok(shots) = ohl_core::env::var("OHL_SHOTS") else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let r = h.state_mut().ready().unwrap();
    let remote = r.model.remote.as_mut().unwrap();
    remote.network.as_mut().unwrap().window = false;
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(4);
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / 1500.0;
    let pane = egui::Rect::from_min_max(egui::pos2(318.0, 57.0), egui::pos2(1104.0, 654.0));
    super::tool_shots::crop(&image, pane, ppp)
        .save(format!("{shots}/server-photos-plan.png"))
        .unwrap();
}

/// The tiles kept in `folder`, their level first.
fn kept(folder: &Path) -> Vec<Key> {
    let db = rusqlite::Connection::open(folder.join(ohl_background::cache::FILE)).unwrap();
    let mut s = db
        .prepare("SELECT level, x, y FROM tile ORDER BY level, x, y")
        .unwrap();
    let rows = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

fn folder(name: &str) -> PathBuf {
    crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-server-tiles-{name}-{}", std::process::id())),
    )
}

#[test]
fn the_photos_of_a_server_are_kept_and_drawn_as_it_allows() {
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-tiles") else {
        return;
    };
    let folder = folder("network");
    server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(folder.clone()));
    let (url, _) = network_of(&cluster, 300);
    let command = |c: R| {
        Network::connect(&url)
            .unwrap()
            .rights_command("admin", &c)
            .unwrap()
    };
    let assign = |route: Option<&str>, deny: bool| {
        command(R::Assign {
            subject: Subject::User("tester".into()),
            role: Some("viewer".into()),
            deny,
            scope: Scope {
                line: Some("CH".into()),
                route: route.map(str::to_owned),
                ..Scope::default()
            },
            note: String::new(),
        })
    };
    command(R::AddUser {
        name: "tester".into(),
        display: None,
    });
    assign(None, false);
    // A place on the first route, and one of another far from it.
    let (routes, all) = {
        let net = Network::connect(&url).unwrap();
        let s = ohl_session::Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
        let routes: Vec<String> = s.line().routes.iter().map(|r| r.id.clone()).collect();
        let all: Vec<[f64; 2]> = (s.line().structures.iter())
            .map(|x| [x.position[0], x.position[1]])
            .collect();
        (routes, all)
    };
    let serve = |background: Option<PathBuf>| {
        cluster.wait_for_locks_gone("net");
        Server::start_network(
            Options {
                bind: "127.0.0.1:0".parse().unwrap(),
                code: Some("abcd2345".into()),
                newcomers: None,
                ..Options::default()
            },
            NetOptions {
                database: url.clone(),
                idle_solve: false,
                background,
                ..NetOptions::default()
            },
        )
        .unwrap()
    };
    let spec = |route: &str| WorkingSetSpec {
        name: String::new(),
        model: "CH".into(),
        picks: vec![Pick::Route {
            route: route.into(),
        }],
    };
    let replica = cluster.scratch().join("replica.ohl");
    let how = |route: &str| NetJoin {
        working_set: Some(spec(route)),
        file: Some(replica.clone()),
        ..NetJoin::default()
    };
    // Which structures the two routes have.
    let server = serve(None);
    let of_route = |route: &str| -> Vec<[f64; 2]> {
        let _ = std::fs::remove_file(&replica);
        drop(join(&server, "tester", &how(route)));
        let m = load(replica.clone());
        let all = m.line.structures.iter();
        all.map(|s| [s.position[0], s.position[1]]).collect()
    };
    let mine = of_route(&routes[0]);
    let away = |p: &[f64; 2]| {
        let to = |q: &[f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
        mine.iter().map(to).fold(f64::MAX, f64::min)
    };
    let here = mine[mine.len() / 2];
    let there = *all
        .iter()
        .max_by(|a, b| away(a).total_cmp(&away(b)))
        .unwrap();
    assert!(away(&there) > 5000.0);
    let other = routes[1..]
        .iter()
        .find(|r| of_route(r).contains(&there))
        .expect("the far place's route");
    drop(server);
    let file = background(&cluster.scratch(), &[here, there]);

    let server = serve(Some(file));
    let open = || {
        let _ = std::fs::remove_file(&replica);
        let joined = join(&server, "tester", &how(&routes[0]));
        let invitation = server.invitation_for("tester");
        let mut h = app_on(joined, invitation, spec(&routes[0]), replica.clone());
        until(&mut h, "the sets told", |h| {
            server_tiles::grid_of(tiles(h)).is_some()
        });
        h
    };
    // Never looked at before: sent, drawn sharp, kept.
    let mut h = open();
    assert!(look(&mut h, here) > 1);
    assert!(look(&mut h, there) > 1);
    let first = tiles(&mut h).stats();
    assert!(first.sent > 4, "{first:?}");
    let sharp = |keys: &[Key]| keys.iter().filter(|k| k.0 == 0).count();
    until(&mut h, "the tiles on the disk", |_| {
        kept(&folder).len() as u64 == first.sent
    });
    let all_kept = kept(&folder);
    assert!(sharp(&all_kept) > 1, "{all_kept:?}");
    let said = tiles(&mut h).said("");
    assert_eq!(said, Ok("Invented Survey".into()));
    // (The user guide's picture.)
    look(&mut h, here);
    let r = h.state_mut().ready().unwrap();
    r.plan.set_view(here, 1.4);
    picture(&mut h);
    // Asked again after a while: they are still those.
    std::thread::sleep(Duration::from_millis(2100));
    look(&mut h, there);
    let again = tiles(&mut h).stats();
    assert!(again.have > 0 && again.sent == first.sent, "{again:?}");
    // The layer off: nothing asked.
    let r = h.state_mut().ready().unwrap();
    r.visible.remove(&Layer::ServerPhotos);
    std::thread::sleep(Duration::from_millis(2100));
    h.run_steps(10);
    assert_eq!(tiles(&mut h).stats().lists, again.lists);
    drop(h);

    // Joined again: what is kept is not sent again.
    let mut h = open();
    assert!(look(&mut h, here) > 1);
    assert!(look(&mut h, there) > 1);
    let second = tiles(&mut h).stats();
    assert!(second.have > 4 && second.sent == 0, "{second:?}");
    drop(h);

    // The far route is not theirs any more: its sharp tiles are deleted
    // here, the coarse ones everybody sees are drawn.
    assign(Some(other), true);
    let mut h = open();
    assert!(look(&mut h, here) > 1);
    let drawn = look(&mut h, there);
    assert!(drawn > 0, "the coarse ones");
    until(&mut h, "the sharp ones deleted", |_| {
        sharp(&kept(&folder)) < sharp(&all_kept)
    });
    let set = server_tiles::grid_of(tiles(&mut h)).unwrap();
    let near = |k: &Key, p: [f64; 2]| {
        let (lo, hi) = set.tile_bounds(*k);
        let mid = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])];
        (mid[0] - p[0]).hypot(mid[1] - p[1]) < 3000.0
    };
    let left = kept(&folder);
    assert!(left.iter().any(|k| k.0 == 0 && near(k, here)));
    assert!(!left.iter().any(|k| k.0 == 0 && near(k, there)), "{left:?}");
    drop(h);

    // No user of the network any more: refused, and nothing stays here.
    command(R::SetActive {
        name: "tester".into(),
        active: false,
    });
    let invitation = server.invitation_for("tester");
    let refused = join_network(&invitation, "tester", &how(&routes[0]), &mut |_| {});
    let why = refused.err().expect("refused");
    // Another reason to refuse deletes nothing.
    server_tiles::join_refused(Some(&folder), &invitation, "tester", "refused: no room");
    assert!(!kept(&folder).is_empty());
    server_tiles::join_refused(Some(&folder), &invitation, "tester", &why);
    assert!(kept(&folder).is_empty(), "{why}");
}

/// A working set exported for offline work: its sharp tiles inside its
/// area, the coarse ones everywhere, of what this computer kept; without
/// an export noted, none.
#[test]
fn without_the_server_the_photos_kept_are_drawn_in_the_exports_area() {
    let folder = folder("offline");
    server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(folder.clone()));
    let (here, there) = ([700.0, 200.0], [9000.0, 200.0]);
    let file = background(&folder.join("made"), &[here, there]);
    let store = PhotoStore::read_only(&file).unwrap().unwrap();
    let g = store.model().unwrap().unwrap();
    let set = BackgroundKind {
        kind: fetch::PHOTO.into(),
        of: "s1".into(),
        crs: String::new(),
        x0: g.x0,
        y0: g.y0,
        cell: g.px,
        side: ohl_background::TILE,
        finest: g.finest,
        coarsest: g.coarsest,
        everywhere: g.far_level,
        credit: "Invented Survey".into(),
    };
    let owner = Owner {
        server: "ab".repeat(32),
        user: "tester".into(),
    };
    let mut cache = TileCache::open(&folder, 1 << 40);
    let grid = serde_json::to_string(&set).unwrap();
    let id = cache.set(&owner, &set.kind, &set.of, &grid).unwrap();
    for level in g.finest..=g.coarsest {
        let (from, to) = g.tiles_on(level, ([-2000.0; 2], [11_000.0, 3000.0]));
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                let key = (level, x as i32, y as i32);
                if let Some(data) = store.data(key).unwrap() {
                    let digest = ohl_background::cache::digest(&data);
                    cache.keep(id, key, &digest, &data);
                }
            }
        }
    }
    cache.exported("r1", &owner, ([0.0; 2], [1500.0; 2]));
    drop(cache);
    let open = |revision: &str| {
        let mut m = synthetic();
        m.server_tiles = ServerTiles::of_export(revision);
        let mut h: Harness<'static, App> = Harness::builder()
            .with_size(egui::vec2(1500.0, 1000.0))
            .build_eframe(|_| App::with_model(m, None));
        h.run_steps(2);
        h
    };
    let mut h = open("r1");
    let finest = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        r.plan.photos_finest()
    };
    assert!(look(&mut h, here) > 1);
    assert_eq!(finest(&mut h), Some(0), "sharp inside");
    assert!(look(&mut h, there) > 0);
    assert!(finest(&mut h) >= Some(g.far_level), "coarse outside");
    assert_eq!(tiles(&mut h).stats().lists, 0);
    let mut h = open("not noted here");
    assert_eq!(look(&mut h, here), 0);
    assert!(tiles(&mut h).said("").is_err());
}

/// The server's background is for the views only: no check, height or
/// export of terrain reads it. Only what draws it, joins or says so names
/// it; the copies the checks work on have none of it.
#[test]
fn nothing_but_the_views_reads_the_servers_background() {
    const MAY: [&str; 13] = [
        "app.rs",
        "backgrounds.rs",
        "main.rs",
        "model.rs",
        "network_offline.rs",
        "network_window.rs",
        "plan.rs",
        "remote.rs",
        "scene.rs",
        "server_tiles.rs",
        "tests.rs",
        "tests/server_tiles.rs",
        "app/settings_windows.rs",
    ];
    let crates = root().join("crates");
    let mut dirs = vec![crates.clone(), root().join("apps")];
    let mut found = 0;
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| x != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            let ours = p.strip_prefix(crates.join("ohl-app/src"));
            if text.contains("server_tiles") {
                let name = ours.map(|n| n.to_string_lossy().replace('\\', "/"));
                assert!(
                    name.as_ref().is_ok_and(|n| MAY.contains(&n.as_str())),
                    "{} reads the server's background",
                    p.display()
                );
                found += 1;
            }
            if text.contains("TileCache") {
                let tiles = p.ends_with("server_tiles.rs");
                assert!(tiles || p.starts_with(crates.join("ohl-background")));
            }
        }
    }
    assert!(found > 5);
    let mut m = synthetic();
    m.server_tiles = ServerTiles::of_export("r1");
    let kept = m.server_tiles.said("");
    assert_eq!(
        kept,
        Err("none kept on this computer for this working set".into())
    );
    let copy = m.shared_copy();
    assert!(copy.server_tiles.said("").unwrap_err().contains("joined"));
}
