// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A network's terrain background handed out (protocol 5), on a throwaway
//! PostgreSQL cluster and a background file of invented pictures and
//! heights around two structures far from each other: who sees one line gets
//! the fine tiles near it alone, and one they may not see answers as one
//! that is not there; a file missing or damaged leaves the server running;
//! edits while others fly over the photos.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ohl_background::height::{self, HeightStore};
use ohl_background::photo::import::{PhotoFiles, Wanted, photo_files};
use ohl_background::photo::{self, Credit, PhotoStore};
use ohl_session::Session;
use ohl_session::rights::Scope;
use ohl_store_pg::Network;

use crate::client::{Incoming, Joined, NetJoin, join_network};
use crate::fetch::{BackgroundKind, FetchItem, Fetched, HEIGHT, HEIGHT_WEB, PHOTO, Queue, State};
use crate::network::NetOptions;
use crate::network_tests::{TestNet, add_user, local, moved, net_options, test_network};
use crate::server::Server;
use crate::tests::WAIT;
use crate::{ClientMsg, ServerMsg};

/// The corridor's reach in the invented file, m.
const REACH: f64 = 500.0;

fn plan_of(p: [f64; 3]) -> [f64; 2] {
    [p[0], p[1]]
}

/// Every structure of line `code` in plan.
fn structures(t: &TestNet, code: &str) -> Vec<(String, [f64; 3])> {
    let net = Network::connect(&t.url).unwrap();
    let s = Session::open_on(Box::new(net.store(code).unwrap()), code).unwrap();
    let all = s.line().structures.iter();
    all.map(|x| (x.id.clone(), x.position)).collect()
}

/// A background file at `file`: pictures of `px` m and heights every 10 m
/// for 4 km around each of `places`, all detail within [`REACH`] of them.
pub(crate) fn background(dir: &Path, file: &Path, places: &[[f64; 2]], px: f64) {
    let side = 1024u32;
    let (wide, across) = (f64::from(side) * px, (2048.0 / px / 512.0).ceil() as i32);
    let photos = dir.join("photos");
    std::fs::create_dir_all(&photos).unwrap();
    let snap = |v: f64| ((v - 2048.0) / 512.0).floor() * 512.0;
    let mut heights = Vec::new();
    for (k, p) in places.iter().enumerate() {
        let (west, south) = (snap(p[0]), snap(p[1]));
        let north = south + 4096.0;
        for c in 0..across {
            for r in 0..across {
                // Something for the packing to do: fields and a grain.
                let img = image::RgbImage::from_fn(side, side, |x, y| {
                    let grain = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 27;
                    let field = 40 + 50 * ((x / 90 + y / 70) % 3) + grain;
                    image::Rgb([field as u8, (field + 30) as u8, (field / 2) as u8])
                });
                let name = photos.join(format!("p{k}_{c}_{r}.png"));
                img.save(&name).unwrap();
                let x = west + wide * f64::from(c) + px / 2.0;
                let y = north - wide * f64::from(r) - px / 2.0;
                let world = format!("{px}\n0\n0\n-{px}\n{x}\n{y}\n");
                std::fs::write(name.with_extension("pgw"), world).unwrap();
            }
        }
        let west = (west / 10.0).floor() * 10.0;
        let south = (south / 10.0).floor() * 10.0;
        let mut t = format!(
            "ncols 410\nnrows 410\nxllcorner {west}\nyllcorner {south}\ncellsize 10\n\
             NODATA_value -9999\n"
        );
        for r in 0..410 {
            let row: Vec<String> = (0..410)
                .map(|c| format!("{:.2}", 500.0 + f64::from(r * c) * 0.001))
                .collect();
            t += &row.join(" ");
            t.push('\n');
        }
        let name = dir.join(format!("h{k}.asc"));
        std::fs::write(&name, t).unwrap();
        heights.push(name);
    }
    let watch = height::Watch {
        stage: &|_, _, _| {},
        done: &|_| {},
        stopped: &|| false,
        keeping: &|| true,
    };
    let lines: Vec<Vec<[f64; 2]>> = places.iter().map(|p| vec![*p]).collect();
    let sources: Vec<_> = heights.iter().map(|f| height::scan(f).unwrap()).collect();
    let extent = height::Extent {
        near: REACH,
        far_level: 2,
        far: f64::INFINITY,
    };
    let plan = height::plan(&sources, "", &lines, extent).unwrap();
    let mut store = HeightStore::open(file).unwrap();
    store.import(&sources, &plan, "invented", &watch).unwrap();
    let set = PhotoFiles::scan(&photo_files(&[photos]), "").unwrap();
    let want = Wanted {
        lines,
        reach: REACH,
        far_px: 8.0 * px,
        quality: ohl_background::QUALITY,
    };
    let mut store = PhotoStore::open(file).unwrap();
    let plan = set.plan(Some(&store), "", &want).unwrap();
    let done = store.import(&plan, &watch).unwrap();
    assert!(done.failed.is_empty() && done.stopped.is_none());
    store.set_credit(Credit::Photo, "Invented Survey").unwrap();
    store
        .set_credit(Credit::Heights, "Invented Heights")
        .unwrap();
}

fn join(server: &Server, user: &str) -> Joined {
    let invitation = server.invitation_for(user);
    join_network(&invitation, user, &NetJoin::default(), &mut |_| {}).unwrap()
}

/// The sets told after the join.
fn sets(j: &Joined) -> Vec<BackgroundKind> {
    let info = |m: &ServerMsg| match m {
        ServerMsg::Network(i) => Some(i.background.clone()),
        _ => None,
    };
    message(j, info)
}

/// The first message `of` takes.
fn message<T>(j: &Joined, of: impl Fn(&ServerMsg) -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < WAIT, "no such message");
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(m)) => {
                if let Some(x) = of(&m) {
                    return x;
                }
            }
            Some(Incoming::Closed(why)) => panic!("closed: {why}"),
            None => {}
        }
    }
}

fn kind<'a>(sets: &'a [BackgroundKind], name: &str) -> &'a BackgroundKind {
    sets.iter().find(|k| k.kind == name).unwrap()
}

/// The tile of `k` at `level` over `p`.
fn over(k: &BackgroundKind, level: i8, p: [f64; 2], id: u64) -> FetchItem {
    let wide = f64::from(k.side) * k.cell * 2f64.powi(i32::from(level));
    FetchItem {
        id,
        kind: k.kind.clone(),
        of: k.of.clone(),
        level,
        x: ((p[0] - k.x0) / wide).floor() as i32,
        y: ((k.y0 - p[1]) / wide).floor() as i32,
        ..FetchItem::default()
    }
}

/// Asks for one piece and waits for it. (A server takes ten lists a second
/// of a client, and refuses more.)
fn get(j: &Joined, item: FetchItem) -> Fetched {
    let id = item.id;
    std::thread::sleep(Duration::from_millis(110));
    j.link.fetch(Queue::View, vec![item]).unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < WAIT, "no answer to {id}");
        match j.link.fetched() {
            Some(f) if f.header.id == id => return f,
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    }
}

/// A place of line A and the structure farthest from A's.
fn two_places(t: &TestNet) -> ([f64; 2], [f64; 2]) {
    let ours = structures(t, &t.codes[0]);
    let far = |p: [f64; 2]| {
        let to = |q: &[f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]);
        ours.iter().map(|(_, q)| to(q)).fold(f64::MAX, f64::min)
    };
    let theirs = t.codes[1..].iter().flat_map(|c| structures(t, c));
    let farthest = theirs
        .map(|(_, p)| plan_of(p))
        .max_by(|a, b| far(*a).total_cmp(&far(*b)))
        .unwrap();
    assert!(far(farthest) > 20_000.0);
    (plan_of(ours[3].1), farthest)
}

#[test]
fn fine_tiles_go_to_who_sees_a_line_near_them() {
    let Some(t) = test_network("background", 240) else {
        return;
    };
    let (here, there) = two_places(&t);
    let scope = Scope {
        line: Some(t.codes[0].clone()),
        ..Scope::default()
    };
    add_user(&Network::connect(&t.url).unwrap(), "dora", "viewer", scope);
    let file = t.dir.join("country.ohlbg");
    background(&t.dir, &file, &[here, there], 2.0);
    let before = std::fs::read(&file).unwrap();
    let options = NetOptions {
        background: Some(file.clone()),
        ..net_options(&t.url)
    };
    let server = Server::start_network(local("abcd2345"), options).unwrap();
    let wendy = join(&server, "wendy");
    let told = sets(&wendy);
    let (photos, heights) = (kind(&told, PHOTO), kind(&told, HEIGHT));
    let web = kind(&told, HEIGHT_WEB);
    assert_eq!(photos.credit, "Invented Survey");
    assert_eq!(heights.credit, "Invented Heights");
    assert_eq!((photos.cell, photos.finest, photos.everywhere), (2.0, 0, 3));
    assert_eq!((heights.finest, heights.everywhere), (0, 2));
    let dora = join(&server, "dora");
    assert_eq!(sets(&dora), told, "levels and grid only, the same for all");

    // Wendy sees every line: both places, to the finest.
    let mut id = 0;
    let mut next = || {
        id += 1;
        id
    };
    let mut theirs = Vec::new();
    for p in [here, there] {
        let f = get(&wendy, over(photos, 0, p, next()));
        assert_eq!(f.header.state, State::Sent);
        assert_eq!(f.header.lengths, [f.bytes.len() as u64]);
        let digest = crate::fetch::digest(&f.bytes);
        assert_eq!(f.header.digest.as_ref(), Some(&digest));
        photo::decode(&f.bytes).unwrap();
        theirs.push(digest);
        let f = get(&wendy, over(heights, 0, p, next()));
        assert_eq!(f.header.state, State::Sent);
        height::decode(&f.bytes).unwrap();
        let w = get(&wendy, over(web, 0, p, next()));
        assert_eq!(w.bytes, height::for_browsers(&f.bytes).unwrap());
    }
    // Held already: said so, nothing sent.
    let mut held = over(photos, 0, there, next());
    held.have = Some(theirs[1].clone());
    let f = get(&wendy, held.clone());
    assert_eq!((f.header.state, f.bytes.len()), (State::Have, 0));

    // Dora sees line A: the fine tiles near it, elsewhere the coarse ones.
    for k in [photos, heights, web] {
        let f = get(&dora, over(k, 0, here, next()));
        assert_eq!(f.header.state, State::Sent, "{}", k.kind);
        let f = get(&dora, over(k, k.everywhere, there, next()));
        assert_eq!(f.header.state, State::Sent, "{}", k.kind);
        for level in k.finest..k.everywhere {
            let mut no = get(&dora, over(k, level, there, next()));
            // A place beside the picture: nothing there for anybody.
            let nowhere = [there[0] + 30_000.0, there[1]];
            let mut empty = get(&dora, over(k, level, nowhere, next()));
            no.header.id = 0;
            empty.header.id = 0;
            assert_eq!(no, empty, "{} {level}: not told apart", k.kind);
            assert_eq!(no.header.state, State::None);
        }
    }
    // A digest opens nothing.
    held.id = next();
    assert_eq!(get(&dora, held).header.state, State::None);
    // Places outside the grid and kinds nobody knows: an answer.
    for (level, x, y) in [(0, -1, 0), (i8::MIN, i32::MIN, i32::MAX), (i8::MAX, 0, 0)] {
        for k in [photos, heights] {
            let mut i = over(k, 0, here, next());
            (i.level, i.x, i.y) = (level, x, y);
            assert_eq!(get(&dora, i).header.state, State::None);
        }
    }
    let mut points = over(photos, 0, here, next());
    points.kind = "points".into();
    points.classes = vec![2, 6];
    assert_eq!(get(&dora, points).header.state, State::Unknown);
    // Too long a list: refused, and the connection goes on.
    let one = over(photos, 3, here, 0);
    dora.link.fetch(Queue::View, vec![one; 257]).unwrap();
    let why = message(&dora, |m| match m {
        ServerMsg::FetchRefused { reason, .. } => Some(reason.clone()),
        _ => None,
    });
    assert!(why.contains("256"), "{why}");
    let f = get(&dora, over(photos, 3, here, next()));
    assert_eq!(f.header.state, State::Sent);
    drop((wendy, dora));
    drop(server);
    assert!(before == std::fs::read(&file).unwrap(), "only read");
}

/// The row "background" among the server's settings.
fn said(server: &Server) -> String {
    use crate::admin::{AdminAsk, AdminReply};
    let mut j = join(server, "admin");
    let id = j.link.admin(AdminAsk::Settings).unwrap();
    let rows = message(&j, |m| match m {
        ServerMsg::Admin { id: i, result } if *i == id => Some(result.clone()),
        _ => None,
    });
    let Ok(AdminReply::Settings(rows)) = rows else {
        panic!("{rows:?}");
    };
    let row = rows.into_iter().find(|r| r.key == "background");
    row.unwrap().value
}

#[test]
fn a_missing_or_damaged_background_leaves_the_server_running() {
    let Some(t) = test_network("background-damaged", 60) else {
        return;
    };
    let file = t.dir.join("later.ohlbg");
    let start = || {
        let options = NetOptions {
            background: Some(file.clone()),
            ..net_options(&t.url)
        };
        Server::start_network(local("abcd2345"), options).unwrap()
    };
    let server = start();
    let said_now = said(&server);
    assert!(said_now.contains("no such file"), "{said_now}");
    let wendy = join(&server, "wendy");
    assert!(sets(&wendy).is_empty());
    // Put there while it runs: told to who is connected, and handed out.
    let (_, at) = structures(&t, &t.codes[0])[0].clone();
    let made = t.dir.join("made.ohlbg");
    background(&t.dir, &made, &[plan_of(at)], 2.0);
    std::fs::rename(&made, &file).unwrap();
    let told = message(&wendy, |m| match m {
        ServerMsg::Backgrounds { backgrounds } => Some(backgrounds.clone()),
        _ => None,
    });
    let f = get(&wendy, over(kind(&told, PHOTO), 0, plan_of(at), 1));
    assert_eq!(f.header.state, State::Sent);
    drop(wendy);
    drop(server);
    // Not a background at all.
    std::fs::write(&file, vec![7u8; 100_000]).unwrap();
    let server = start();
    let said_now = said(&server);
    assert!(said_now.contains("not shown"), "{said_now}");
    let wendy = join(&server, "wendy");
    assert!(sets(&wendy).is_empty());
}

/// The name of flying viewer `n` (a user is connected once).
fn pilot(n: usize) -> String {
    format!("pilot{n}")
}

/// What a flight brought.
#[derive(Default)]
struct Flight {
    pieces: usize,
    bytes: usize,
}

/// `clients` viewers fly over the photos and heights around `at` while
/// `during` runs, a new view of 12 tiles five times a second, holding
/// nothing; or (`still`) are joined and ask for nothing.
fn fly(
    server: &Server,
    clients: usize,
    still: bool,
    at: [f64; 2],
    during: impl FnOnce(),
) -> Vec<Flight> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = &AtomicBool::new(false);
    // Joined one after the other: a server admits only so many at once.
    let joined = (0..clients).map(|n| join(server, &pilot(n)));
    let joined: Vec<_> = joined.collect();
    std::thread::scope(|s| {
        let flights: Vec<_> = joined
            .into_iter()
            .enumerate()
            .map(|(n, j)| {
                s.spawn(move || {
                    let told = sets(&j);
                    let kinds = [kind(&told, PHOTO), kind(&told, HEIGHT)];
                    // Not all in the same instant, as people do not.
                    std::thread::sleep(Duration::from_millis(200 * n as u64 / clients as u64));
                    let (mut out, mut id) = (Flight::default(), 0u64);
                    let mut turn = n as f64;
                    while !stop.load(Ordering::SeqCst) {
                        turn += 0.3;
                        let p = [at[0] + 300.0 * turn.cos(), at[1] + 300.0 * turn.sin()];
                        let mut items = Vec::new();
                        for (k, r) in [(kinds[0], 2), (kinds[1], 1)] {
                            for c in 0..4 * r {
                                id += 1;
                                let mut i = over(k, (c % 3) as i8, p, id);
                                i.x += c / 3 % 2;
                                i.y += c / 6;
                                items.push(i);
                            }
                        }
                        if !still {
                            j.link.fetch(Queue::View, items).unwrap();
                        }
                        let until = Instant::now() + Duration::from_millis(200);
                        while Instant::now() < until {
                            while j.link.try_recv().is_some() {}
                            while let Some(f) = j.link.fetched() {
                                out.pieces += 1;
                                out.bytes += f.bytes.len();
                            }
                            std::thread::sleep(Duration::from_millis(2));
                        }
                    }
                    out
                })
            })
            .collect();
        // A panic in it stops the flights too.
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(during));
        stop.store(true, Ordering::SeqCst);
        if let Err(e) = done {
            std::panic::resume_unwind(e);
        }
        flights.into_iter().map(|f| f.join().unwrap()).collect()
    })
}

/// `edits` moves of a structure, one after the other: each one's delay.
fn edits(j: &Joined, code: &str, s: &(String, [f64; 3]), edits: u64, from: u64) -> Vec<Duration> {
    let mut out = Vec::new();
    for k in from..from + edits {
        let p = [s.1[0], s.1[1], s.1[2] + 0.001 * (k % 7) as f64];
        let started = Instant::now();
        let ask = ClientMsg::RequestOn {
            id: k,
            model: code.into(),
            op: moved(&s.0, p),
            line: "main".into(),
        };
        j.link.send(ask).unwrap();
        let done = message(j, |m| match m {
            ServerMsg::Response { id, result, .. } if *id == k => Some(result.clone()),
            _ => None,
        });
        done.unwrap();
        out.push(started.elapsed());
        std::thread::sleep(Duration::from_millis(20));
    }
    out.sort();
    out
}

struct Load {
    alone: Vec<Duration>,
    /// The others joined, asking for nothing.
    still: Vec<Duration>,
    beside: Vec<Duration>,
    flights: Vec<Flight>,
    took: Duration,
}

/// Edits alone, then while `clients` fly.
fn load(t: &TestNet, clients: usize, each: u64, px: f64) -> Load {
    let code = t.codes[0].clone();
    let s = structures(t, &code)[3].clone();
    let file: PathBuf = t.dir.join("country.ohlbg");
    background(&t.dir, &file, &[plan_of(s.1)], px);
    let net = Network::connect(&t.url).unwrap();
    for n in 0..clients {
        add_user(&net, &pilot(n), "viewer", Scope::network());
    }
    drop(net);
    let options = NetOptions {
        background: Some(file),
        ..net_options(&t.url)
    };
    let all_at_once = crate::server::Options {
        max_per_address: 64,
        ..local("abcd2345")
    };
    let server = Server::start_network(all_at_once, options).unwrap();
    let bob = join(&server, "bob");
    edits(&bob, &code, &s, 5, 0);
    let alone = edits(&bob, &code, &s, each, 100);
    let mut still = Vec::new();
    fly(&server, clients, true, plan_of(s.1), || {
        still = edits(&bob, &code, &s, each, 5_000);
    });
    let mut beside = Vec::new();
    let mut took = Duration::ZERO;
    let flights = fly(&server, clients, false, plan_of(s.1), || {
        let started = Instant::now();
        // The flights at their height first.
        std::thread::sleep(Duration::from_millis(500));
        beside = edits(&bob, &code, &s, each, 10_000);
        took = started.elapsed();
    });
    Load {
        alone,
        still,
        beside,
        flights,
        took,
    }
}

#[test]
fn edits_go_on_while_others_fly_over_the_photos() {
    let Some(t) = test_network("background-load", 60) else {
        return;
    };
    let l = load(&t, 4, 10, 2.0);
    assert_eq!(l.beside.len(), 10);
    for f in &l.flights {
        assert!(f.pieces > 0 && f.bytes > 0, "nobody is left without");
    }
}

/// Times for docs/development/performance.md: 20 clients flying while one
/// edits. By hand, in release:
/// `cargo test --release -p ohl-server --features network --lib
/// twenty_fly -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, in release"]
fn twenty_fly_while_one_edits() {
    let Some(t) = test_network("background-twenty", 240) else {
        return;
    };
    let l = load(&t, 20, 300, 1.0);
    let ms =
        |d: &[Duration], part: f64| 1e3 * d[((d.len() - 1) as f64 * part) as usize].as_secs_f64();
    let all = [
        ("alone", &l.alone),
        ("20 joined, still", &l.still),
        ("20 flying", &l.beside),
    ];
    for (what, d) in all {
        println!(
            "an edit, {what}: p50 {:.2} ms, p95 {:.2} ms, most {:.2} ms",
            ms(d, 0.5),
            ms(d, 0.95),
            ms(d, 1.0)
        );
    }
    let secs = l.took.as_secs_f64();
    let all: usize = l.flights.iter().map(|f| f.bytes).sum();
    let pieces: Vec<usize> = l.flights.iter().map(|f| f.pieces).collect();
    println!(
        "in {secs:.1} s: {:.1} MB/s, {:.0} pieces/s in all; a client {}–{} pieces",
        all as f64 / 1e6 / secs,
        pieces.iter().sum::<usize>() as f64 / secs,
        pieces.iter().min().unwrap(),
        pieces.iter().max().unwrap()
    );
}
