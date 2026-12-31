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
use crate::server_tiles::{self, ServerTiles, What};

/// The colour at (x, y) of an invented landscape: fields along a slanting
/// road, with furrows.
fn fields(x: f32, y: f32) -> image::Rgb<u8> {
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
}

/// A background file in `dir`: an invented picture of 1024 pixels of `px` m
/// around each of `places`, sharp within 500 m of them.
fn background(dir: &Path, places: &[[f64; 2]], px: f64) -> PathBuf {
    let photos = dir.join("photos");
    std::fs::create_dir_all(&photos).unwrap();
    for (k, p) in places.iter().enumerate() {
        let img = image::RgbImage::from_fn(1024, 1024, |x, y| fields(x as f32, y as f32));
        let name = photos.join(format!("p{k}.png"));
        img.save(&name).unwrap();
        let (x, y) = (p[0].floor() - 511.5 * px, p[1].floor() + 511.5 * px);
        let world = format!("{px}\n0\n0\n-{px}\n{x}\n{y}\n");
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

/// Tiles kept of sets the server has no more.
fn tiles_of_sets_gone(folder: &Path) -> i64 {
    let db = rusqlite::Connection::open(folder.join(ohl_background::cache::FILE)).unwrap();
    let n = "SELECT count(*) FROM tile WHERE in_set NOT IN (SELECT id FROM tile_set)";
    db.query_row(n, [], |r| r.get(0)).unwrap()
}

/// A project without a server, as if exported at `revision`.
fn offline(revision: &str) -> Harness<'static, App> {
    let mut m = synthetic();
    m.server_tiles = ServerTiles::of_export(revision);
    let mut h: Harness<'static, App> = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run_steps(2);
    h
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
    let file = background(&cluster.scratch(), &[here, there], 1.0);

    let server = serve(Some(file.clone()));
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
    let said = tiles(&mut h).said(What::Photos, "");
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

    // A working set exported here covers both places: sharp without the
    // server.
    let whole = |a: f64, b: f64| [a.min(b) - 3000.0, a.max(b) + 3000.0];
    let (x, y) = (whole(here[0], there[0]), whole(here[1], there[1]));
    let user = Owner {
        server: ohl_core::text::hex(&server.invitation_for("tester").fingerprint),
        user: "tester".into(),
    };
    TileCache::open(&folder, 1 << 40).exported("r1", &user, ([x[0], y[0]], [x[1], y[1]]));
    let finest = |h: &mut Harness<'static, App>, p: [f64; 2]| {
        assert!(look(h, p) > 0);
        h.state_mut().ready().unwrap().plan.photos_finest().unwrap()
    };
    let mut h = offline("r1");
    assert_eq!((finest(&mut h, here), finest(&mut h, there)), (0, 0));
    drop(h);

    // The far route is not theirs any more. Joined, with the photos not
    // even shown: its sharp tiles are deleted here, all levels of them.
    assign(Some(other), true);
    let mut h = open();
    let set = server_tiles::grid_of(tiles(&mut h)).unwrap();
    let r = h.state_mut().ready().unwrap();
    r.visible.remove(&Layer::ServerPhotos);
    until(&mut h, "the sharp ones deleted", |_| {
        sharp(&kept(&folder)) < sharp(&all_kept)
    });
    until(&mut h, "all asked", |h| tiles(h).at_rest());
    // (Answered is not yet deleted: the disk's thread does that, a square
    // after the other, while the test looks at the file.)
    until(&mut h, "all deleted", |h| tiles(h).disk_at_rest());
    let near = |k: &Key, p: [f64; 2]| {
        let (lo, hi) = set.tile_bounds(*k);
        let mid = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])];
        (mid[0] - p[0]).hypot(mid[1] - p[1]) < 3000.0
    };
    let left = kept(&folder);
    let everybody = set.far_level;
    assert!(left.iter().any(|k| k.0 == 0 && near(k, here)));
    assert!(
        !left.iter().any(|k| k.0 < everybody && near(k, there)),
        "{left:?}"
    );
    // The view shows the coarse ones everybody sees.
    let r = h.state_mut().ready().unwrap();
    r.visible.insert(Layer::ServerPhotos);
    assert_eq!(finest(&mut h, here), 0);
    assert!(finest(&mut h, there) >= everybody);
    drop(h);
    // Without the server the export from before shows no more either.
    let mut h = offline("r1");
    assert_eq!(finest(&mut h, here), 0);
    assert!(finest(&mut h, there) >= everybody);
    drop(h);

    // Another file on the server, another grid: nothing of the one before
    // is drawn or stays.
    let mut h = open();
    look(&mut h, here);
    let before = kept(&folder).len();
    let new = background(&cluster.scratch().join("other"), &[here, there], 2.0);
    std::fs::rename(new, &file).unwrap();
    until(&mut h, "the other file told", |h| {
        server_tiles::grid_of(tiles(h)).is_some_and(|g| g.px == 2.0)
    });
    look(&mut h, here);
    until(&mut h, "the tiles before gone", |_| {
        tiles_of_sets_gone(&folder) == 0
    });
    assert!(before > 0 && !kept(&folder).is_empty());
    drop(h);
    let mut h = offline("r1");
    assert_eq!(finest(&mut h, here), 0);
    let g = server_tiles::grid_of(tiles(&mut h)).unwrap();
    assert_eq!(g.px, 2.0, "of the new file");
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
    // (Another program holds the file: later.)
    let program = rusqlite::Connection::open(folder.join(ohl_background::cache::FILE)).unwrap();
    program.execute_batch("BEGIN IMMEDIATE").unwrap();
    server_tiles::join_refused(Some(&folder), &invitation, "tester", &why);
    assert!(!kept(&folder).is_empty());
    program.execute_batch("ROLLBACK").unwrap();
    let started = std::time::Instant::now();
    while !kept(&folder).is_empty() {
        assert!(started.elapsed() < Duration::from_secs(30), "{why}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A working set exported for offline work: its sharp tiles inside its
/// area, the coarse ones everywhere, of what this computer kept; without
/// an export noted, none.
#[test]
fn without_the_server_the_photos_kept_are_drawn_in_the_exports_area() {
    let folder = folder("offline");
    server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(folder.clone()));
    let (here, there) = ([700.0, 200.0], [9000.0, 200.0]);
    let file = background(&folder.join("made"), &[here, there], 1.0);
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
    let mut h = offline("r1");
    let finest = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        r.plan.photos_finest()
    };
    assert!(look(&mut h, here) > 1);
    assert_eq!(finest(&mut h), Some(0), "sharp inside");
    assert!(look(&mut h, there) > 0);
    assert!(finest(&mut h) >= Some(g.far_level), "coarse outside");
    assert_eq!(tiles(&mut h).stats().lists, 0);
    let mut h = offline("not noted here");
    assert_eq!(look(&mut h, here), 0);
    assert!(tiles(&mut h).said(What::Photos, "").is_err());

    // All deleted in the settings: nothing without the server any more.
    let mut h = offline("r1");
    assert!(look(&mut h, here) > 1);
    tiles(&mut h).empty();
    until(&mut h, "none drawn", |h| {
        h.state_mut().ready().unwrap().plan.photos_drawn() == 0
    });
    assert!(kept(&folder).is_empty());
    assert!(tiles(&mut h).said(What::Photos, "").is_err());
}

/// In the 3D view over the server's heights, here far above the project's
/// own ground: that one is drawn as without them, everywhere.
#[test]
fn the_photos_lie_below_the_projects_ground_in_the_3d_view() {
    if !crate::bench::gpu() {
        return;
    }
    let folder = folder("3d");
    server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(folder.clone()));
    let mut m = synthetic();
    let ground = m.ground.clone().unwrap();
    let points: Vec<[f64; 3]> = (0..ground.num_parts())
        .flat_map(|p| ground.part_triangles(p).1)
        .map(|t| [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0))
        .collect();
    let mid = [0, 1, 2].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64);
    let kinds = crate::country_photos_bench::kinds([mid[0] - 8e3, mid[1] + 8e3], 16e3);
    let high = move |x: f64, _: f64| mid[2] + 40.0 + 20.0 * (0.01 * x).sin();
    m.server_tiles =
        crate::country_photos_bench::played(&kinds, high, crate::country_photos_bench::in_turns());
    let mut h: Harness<'static, App> = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.state_mut().show_tab(crate::app::Tab::View3d);
    let r = h.state_mut().ready().unwrap();
    r.visible = [Layer::Ground].into();
    h.run_steps(3);
    let from_above = ohl_render::Camera {
        target: mid,
        distance: 1000.0,
        yaw: -std::f64::consts::FRAC_PI_2,
        pitch: 1.55,
        fov_y: 0.8,
        exaggeration: 1.0,
        ortho: true,
    };
    h.state_mut().ready().unwrap().view3d.camera = Some(from_above);
    let seen = |h: &mut Harness<'static, App>, on: bool| {
        let r = h.state_mut().ready().unwrap();
        r.visible = if on {
            [Layer::Ground, Layer::ServerGround].into()
        } else {
            [Layer::Ground].into()
        };
        let mut quiet = 0;
        until(h, "the ground", |h| {
            let r = h.state_mut().ready().unwrap();
            let rest = r.view3d.pending() == 0 && (!on || r.model.server_tiles.at_rest());
            quiet = if rest { quiet + 1 } else { 0 };
            quiet > 8
        });
        assert_eq!(h.state_mut().ready().unwrap().view3d.ground.draws(), on);
        h.render().unwrap()
    };
    let without = seen(&mut h, false);
    let with = seen(&mut h, true);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.view3d.ground.shows(), What::ALL);
    let stats = r.view3d.ground.stats;
    assert!(stats.drawn.1 > 4, "{stats:?}");
    let rect = r.view3d.rect.unwrap();
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    // (Not under the view's own words and tools at its edges.)
    let inner = rect.shrink2(egui::vec2(200.0, 150.0));
    let mut looked = 0;
    let mut around = 0;
    for p in &points {
        let (at, _) = from_above.project(*p, size).unwrap();
        let at = rect.min + egui::vec2(at[0] as f32, at[1] as f32);
        if inner.contains(at) {
            let (x, y) = (at.x as u32, at.y as u32);
            assert_eq!(with.get_pixel(x, y), without.get_pixel(x, y), "at {p:?}");
            looked += 1;
        }
    }
    for (a, b) in with.pixels().zip(without.pixels()) {
        around += usize::from(a != b);
    }
    assert!(looked > 50, "{looked} places of the ground looked at");
    if let Ok(dir) = ohl_core::env::var("OHL_SHOTS") {
        with.save(format!("{dir}/below.png")).unwrap();
    }
    assert!(around > 5000, "{around} pixels of photos around it");
    // A graphics card that draws none: as without them.
    h.state_mut()
        .ready()
        .unwrap()
        .view3d
        .ground
        .fail_for_a_test();
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    assert!(!r.view3d.ground.draws() && r.view3d.ground.cannot.is_some());
    let (said, error) = r.status.clone().unwrap();
    assert!(
        error && said.contains("not drawn over the ground"),
        "{said}"
    );
}

/// The 3D view with the photos over the ground, for the user guide
/// (`OHL_SHOTS`, made as `USER=tester`).
#[test]
fn the_guides_picture_of_the_3d_view() {
    let Ok(shots) = ohl_core::env::var("OHL_SHOTS") else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(folder("3d-picture")));
    let mut m = synthetic();
    let ground = m.ground.clone().unwrap();
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for t in (0..ground.num_parts()).flat_map(|p| ground.part_triangles(p).1) {
        for (p, k) in t.iter().flat_map(|p| [(p, 0), (p, 1)]) {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let mid = m.line.structures[m.line.structures.len() / 2].position;
    // The project's own ground, and gentle hills away from it.
    let height = move |x: f64, y: f64| {
        let at = [
            x.clamp(lo[0] + 0.5, hi[0] - 0.5),
            y.clamp(lo[1] + 0.5, hi[1] - 0.5),
        ];
        let near = (x - at[0]).hypot(y - at[1]);
        let hills = (x / 310.0).sin() * (y / 430.0).cos() + 1.0;
        let away = 0.09 * (near - 30.0).clamp(0.0, 2500.0) * hills;
        ground.height(at[0], at[1]).unwrap_or(mid[2]) + away
    };
    let kinds = crate::country_photos_bench::kinds([mid[0] - 8e3, mid[1] + 8e3], 16e3);
    let set = kinds[0].clone();
    let photo = move |i: &fetch::FetchItem| {
        let px = set.cell * f64::from(i.level).exp2();
        let wide = px * f64::from(set.side);
        let at = |k: usize| {
            let (x, y) = ((k % 256) as f64 + 0.5, (k / 256) as f64 + 0.5);
            fields(
                (f64::from(i.x) * wide + x * px) as f32,
                (f64::from(i.y) * wide + y * px) as f32,
            )
        };
        let p = ohl_background::photo::Picture {
            w: 256,
            h: 256,
            rgb: (0..256 * 256).flat_map(|k| at(k).0).collect(),
            gaps: None,
        };
        ohl_background::photo::encode(&p, 85).unwrap().unwrap()
    };
    m.server_tiles = crate::country_photos_bench::played(&kinds, height, photo);
    let mut h: Harness<'static, App> = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    r.visible.insert(Layer::ServerGround);
    let mut c = crate::country_bench::camera(mid, 520.0);
    c.pitch = 0.36;
    r.view3d.camera = Some(c);
    let mut quiet = 0;
    until(&mut h, "the picture", |h| {
        let r = h.state_mut().ready().unwrap();
        let rest = r.view3d.pending() == 0 && r.model.server_tiles.at_rest();
        quiet = if rest { quiet + 1 } else { 0 };
        quiet > 8
    });
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / 1500.0;
    let pane = h.state_mut().ready().unwrap().view3d.rect.unwrap();
    super::tool_shots::crop(&image, pane, ppp)
        .save(format!("{shots}/server-photos-3d.png"))
        .unwrap();
}

/// Calculation options: what is kept takes, Empty asked twice, tried until
/// it goes, the views fetching again; a lower limit taken at once and kept
/// between runs.
#[test]
fn the_tiles_kept_are_emptied_and_limited_in_the_settings() {
    let folder = folder("settings");
    server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(folder.clone()));
    let mut m = synthetic();
    let mid = m.line.structures[0].position;
    let kinds = crate::country_photos_bench::kinds([mid[0] - 8e3, mid[1] + 8e3], 16e3);
    let photos = crate::country_photos_bench::in_turns();
    m.server_tiles = crate::country_photos_bench::played(&kinds, |_, _| 0.0, photos);
    let mut h: Harness<'static, App> = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    let place = |k: f64| [mid[0] + 1500.0 * k, mid[1]];
    assert!(look(&mut h, place(0.0)) > 1);
    let some = |h: &mut Harness<'static, App>| {
        until(h, "tiles kept", |_| kept(&folder).len() > 4);
    };
    some(&mut h);
    let r = h.state_mut().ready().unwrap();
    r.solver_window = Some(r.model.line.solver);
    h.run_steps(3);
    h.get_by_label("Disk (every project, this computer)");
    assert!(h.query_by_label_contains("Nothing can be kept").is_none());

    // Another program holds the file: said, and done once it lets go.
    let other = rusqlite::Connection::open(folder.join(ohl_background::cache::FILE)).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    h.get_by_label("Empty").click_accesskit();
    h.run_steps(2);
    h.get_by_label("Empty: sure").click_accesskit();
    h.run_steps(2);
    assert!(h.query_by_label("Empty: sure").is_none());
    until(&mut h, "said", |h| {
        h.query_by_label_contains("Not emptied yet: another program holds the file")
            .is_some()
    });
    assert!(!kept(&folder).is_empty());
    other.execute_batch("ROLLBACK").unwrap();
    until(&mut h, "emptied", |h| {
        kept(&folder).is_empty() && h.query_by_label_contains("Not emptied").is_none()
    });

    // The next places are fetched and kept as before.
    assert!(look(&mut h, place(2.0)) > 1);
    some(&mut h);
    let room = || ohl_background::cache::on_disk(&folder);
    let all = kept(&folder).len();
    // (The setting's window closed: its field would set the least it takes in
    // the next frame, and the limit here is gone before a late disk thread
    // has seen it.)
    h.state_mut().ready().unwrap().solver_window = None;
    h.run_steps(2);
    tiles(&mut h).set_limit(1);
    until(&mut h, "the limit", |_| kept(&folder).len() < all.min(4));
    assert!(room() > 0);

    // Kept between runs; the default is not written.
    let mut storage = super::window::Memory::default();
    tiles(&mut h).set_limit(2_500_000_000);
    server_tiles::save(&mut storage);
    tiles(&mut h).set_limit(server_tiles::DISK);
    server_tiles::load(&storage);
    let mut again = super::window::Memory::default();
    server_tiles::save(&mut again);
    let key = "views.server_tiles_gb";
    assert_eq!(
        eframe::Storage::get_string(&again, key).as_deref(),
        Some("2.5")
    );
    tiles(&mut h).set_limit(server_tiles::DISK);
    server_tiles::save(&mut again);
    assert_eq!(
        eframe::Storage::get_string(&again, key).as_deref(),
        Some("")
    );
}

/// The limit lowered while another program holds the file: the room is made
/// once it lets go, without another tile having to come.
#[test]
fn a_limit_set_while_the_file_is_held_is_kept_afterwards() {
    let folder = folder("held");
    server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(folder.clone()));
    let mut m = synthetic();
    let mid = m.line.structures[0].position;
    let kinds = crate::country_photos_bench::kinds([mid[0] - 8e3, mid[1] + 8e3], 16e3);
    let photos = crate::country_photos_bench::in_turns();
    m.server_tiles = crate::country_photos_bench::played(&kinds, |_, _| 0.0, photos);
    let mut h: Harness<'static, App> = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    assert!(look(&mut h, [mid[0], mid[1]]) > 1);
    until(&mut h, "tiles kept", |_| kept(&folder).len() > 4);
    let other = rusqlite::Connection::open(folder.join(ohl_background::cache::FILE)).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    tiles(&mut h).set_limit(1);
    // (Longer than one try waits for the file.)
    let held = std::time::Instant::now();
    until(&mut h, "one try over", |_| {
        held.elapsed() > std::time::Duration::from_secs(4)
    });
    assert!(kept(&folder).len() > 4);
    other.execute_batch("ROLLBACK").unwrap();
    until(&mut h, "the limit", |_| kept(&folder).is_empty());
    tiles(&mut h).set_limit(server_tiles::DISK);
}

/// The server's background is for the views only: no check, height or
/// export of terrain reads it. Only what draws it, joins or says so names
/// it; the copies the checks work on have none of it.
#[test]
fn nothing_but_the_views_reads_the_servers_background() {
    const MAY: [&str; 17] = [
        "app.rs",
        "backgrounds.rs",
        "country_photos_bench.rs",
        "main.rs",
        "model.rs",
        "network_offline.rs",
        "network_window.rs",
        "plan.rs",
        "remote.rs",
        "scene.rs",
        "server_ground.rs",
        "server_tiles.rs",
        "tests.rs",
        "tests/ground_windows.rs",
        "tests/server_tiles.rs",
        "view3d.rs",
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
    let kept = m.server_tiles.said(What::Photos, "");
    assert_eq!(
        kept,
        Err("none kept on this computer for this working set".into())
    );
    let copy = m.shared_copy();
    assert!(
        copy.server_tiles
            .said(What::Photos, "")
            .unwrap_err()
            .contains("joined")
    );
}
