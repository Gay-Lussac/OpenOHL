// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The frames of the views with a server's terrain background in them
//! (docs/development/performance.md, "The server's photos in the views"):
//! without it, with nothing kept on this computer (cold), and with
//! everything kept from before (warm). The same ways are flown and panned
//! in turns, at 60 frames a second: the time between two frames is the
//! threads', as in the program.
//!
//! The server is played: photos and heights invented for every place of the
//! country, sent as fast as they are asked for.
//!
//! ```bash
//! OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app country_photos_benchmark -- --ignored --nocapture
//! # OHL_BENCH_ROUTE=ID    the route worked on and flown along (default: the longest)
//! # OHL_BENCH_ROUNDS=N    how often each run is made (default 3)
//! # OHL_BENCH_ONLY=TEXT   the runs whose name holds it
//! # OHL_BENCH_CLOSED=1    with the Model panel closed
//! # OHL_BENCH_SHOTS=DIR   a picture at the end of each run, as PNG
//! ```

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use ohl_background::{TILE, cache, height, photo};
use ohl_server::fetch::{self, BackgroundKind, FetchItem, Fetched, Header, State};

use crate::app::{App, Tab};
use crate::country_bench::{Frame, along, camera, frame, load, median, way};
use crate::model::{self, Sources, ViewPrefs};
use crate::scene::Layer;
use crate::server_tiles::{self, ServerTiles};

const PHOTO: f64 = 0.25;
const HEIGHT: f64 = 2.0;

/// The sets of a square country `wide` m across from its north-west corner.
pub(crate) fn kinds(corner: [f64; 2], wide: f64) -> Vec<BackgroundKind> {
    let of = |kind: &str, cell: f64| BackgroundKind {
        kind: kind.into(),
        of: format!("invented {kind}"),
        crs: String::new(),
        x0: corner[0],
        y0: corner[1],
        cell,
        side: TILE,
        finest: 0,
        coarsest: (wide / cell / f64::from(TILE)).log2().ceil() as i8,
        everywhere: 4,
        credit: "Invented Survey".into(),
    };
    vec![of(fetch::PHOTO, PHOTO), of(fetch::HEIGHT, HEIGHT)]
}

/// A few pictures of fields, taken in turns.
fn pictures() -> Vec<Vec<u8>> {
    let n = TILE as usize;
    let of = |k: usize| {
        let mut rgb = Vec::with_capacity(3 * n * n);
        for y in 0..n {
            for x in 0..n {
                let field = (x / 90 + 3 * (y / 70) + k) % 5;
                let noise = ((x * 7919 + y * 104_729 + k * 31) % 97) / 6;
                rgb.push((90 + 12 * field + noise) as u8);
                rgb.push((112 + 7 * field + noise) as u8);
                rgb.push((70 + 6 * field + noise) as u8);
            }
        }
        let p = photo::Picture {
            w: n,
            h: n,
            rgb,
            gaps: None,
        };
        photo::encode(&p, 80).unwrap().unwrap()
    };
    (0..12).map(of).collect()
}

/// One of the [`pictures`] for each tile.
pub(crate) fn in_turns() -> impl Fn(&FetchItem) -> Vec<u8> + Send {
    let pictures = pictures();
    move |item| {
        let k = (item.x * 5 + item.y * 7 + i32::from(item.level)).rem_euclid(12);
        pictures[k as usize].clone()
    }
}

/// The server: answers the newest list, tile by tile.
fn serve(
    kinds: &[BackgroundKind],
    ground: impl Fn(f64, f64) -> f64,
    photo: impl Fn(&FetchItem) -> Vec<u8>,
    lists: &Receiver<Vec<FetchItem>>,
    send: &Sender<Fetched>,
) {
    let mut answered: BTreeSet<u64> = BTreeSet::new();
    while let Ok(mut list) = lists.recv() {
        let mut at = 0;
        while at < list.len() {
            if let Some(newer) = lists.try_iter().last() {
                (list, at) = (newer, 0);
                continue;
            }
            let item = &list[at];
            at += 1;
            if !answered.insert(item.id) {
                continue;
            }
            let bytes = if item.kind == fetch::PHOTO {
                photo(item)
            } else {
                let s = kinds[1].cell * f64::from(item.level).exp2();
                let across = f64::from(height::CELLS) * s;
                let x0 = kinds[1].x0 + f64::from(item.x) * across;
                let y0 = kinds[1].y0 - f64::from(item.y) * across;
                let z = |k: usize| {
                    let (i, j) = ((k % height::SIDE) as f64, (k / height::SIDE) as f64);
                    ground(x0 + i * s, y0 - j * s) as f32
                };
                let all: Vec<f32> = (0..height::SIDE * height::SIDE).map(z).collect();
                height::encode(&all)
            };
            let digest = cache::digest(&bytes);
            let same = item.have.as_ref() == Some(&digest);
            let header = Header {
                id: item.id,
                queue: fetch::Queue::View,
                state: if same { State::Have } else { State::Sent },
                lengths: if same {
                    Vec::new()
                } else {
                    vec![bytes.len() as u64]
                },
                digest: Some(digest),
                digests: None,
            };
            let bytes = if same { Vec::new() } else { bytes };
            if send.send(Fetched { header, bytes }).is_err() {
                return;
            }
        }
    }
}

/// `photo`s and the heights of `ground` for every place, from a server
/// played.
pub(crate) fn played(
    kinds: &[BackgroundKind],
    ground: impl Fn(f64, f64) -> f64 + Send + 'static,
    photo: impl Fn(&FetchItem) -> Vec<u8> + Send + 'static,
) -> ServerTiles {
    let (ask, lists) = channel();
    let (send, got) = channel();
    let of = kinds.to_vec();
    std::thread::spawn(move || serve(&of, ground, photo, &lists, &send));
    ServerTiles::played(kinds, ask, got)
}

const FRAME: Duration = Duration::from_micros(16_667);

/// Frames until nothing is left to make; how long, whether it ended.
fn settle(h: &mut Harness<'static, App>) -> f64 {
    let t = Instant::now();
    let mut quiet = 0;
    while quiet < 5 && t.elapsed().as_secs() < 120 {
        h.step();
        let r = h.state_mut().ready().unwrap();
        let rest = r.view3d.pending() == 0
            && r.model.solving.is_empty()
            && r.model.ground_waits().is_none()
            && !r.profile.pending()
            && r.model.server_tiles.at_rest();
        quiet = if rest { quiet + 1 } else { 0 };
        std::thread::sleep(Duration::from_millis(4));
    }
    t.elapsed().as_secs_f64()
}

#[derive(Clone, Copy, PartialEq)]
enum With {
    Off,
    Cold,
    Warm,
}

type Move<'a> = (&'a str, Tab, Box<dyn Fn(&mut Harness<'static, App>, usize)>);

/// See the module.
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_photos_benchmark() {
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    crate::country_bench::as_the_window();
    let rounds = var("OHL_BENCH_ROUNDS").and_then(|v| v.parse().ok());
    let only = var("OHL_BENCH_ONLY").unwrap_or_default();
    let shots = var("OHL_BENCH_SHOTS").map(std::path::PathBuf::from);
    let open = |route: Option<String>| {
        let view = ViewPrefs {
            work_routes: vec![route.unwrap_or_else(|| "none of them".into())],
            ..ViewPrefs::default()
        };
        let from = Sources {
            file: file.clone().into(),
            point_budget: 2_000_000,
            corridor: 60.0,
            ground_later: Some(model::SAMPLED_ABOVE),
            streamed_above: Some(model::SAMPLED_ABOVE),
            view: Some(view),
            ..Sources::default()
        };
        model::load(from, &|_| {}).unwrap()
    };
    let route =
        var("OHL_BENCH_ROUTE").unwrap_or_else(|| crate::country_bench::longest_route(&open(None)));
    let m = open(Some(route));
    let way = way(&m);
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for s in &m.line.structures {
        for k in 0..2 {
            lo[k] = lo[k].min(s.position[k]);
            hi[k] = hi[k].max(s.position[k]);
        }
    }
    let wide = (hi[0] - lo[0]).max(hi[1] - lo[1]) + 20e3;
    let kinds = kinds([lo[0] - 10e3, hi[1] + 10e3], wide);
    println!(
        "{} structures, {:.0} km across; the server's levels to {} and {}; load {}",
        m.line.structures.len(),
        wide / 1e3,
        kinds[0].coarsest,
        kinds[1].coarsest,
        load()
    );
    let folder = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-photos-bench-{}", std::process::id())),
    );
    let use_folder = |d: &Path| server_tiles::FOLDER.with(|f| *f.borrow_mut() = Some(d.into()));
    let state = std::cell::RefCell::new(None);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .with_pixels_per_point(2.0)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(1)
        .wgpu()
        .build_eframe(|cc| {
            state.replace(cc.wgpu_render_state.clone());
            App::with_model(m, cc.wgpu_render_state.clone())
        });
    let device = state.take().expect("a GPU").device.clone();
    crate::perf::enable(true);
    println!("opened to all drawn: {:.1} s", settle(&mut h));
    if var("OHL_BENCH_CLOSED").is_some() {
        h.state_mut().close_tab(Tab::Model);
        println!("the Model panel closed");
    }

    let length: f64 = way
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let fly = |d: f64, step: f64| {
        let way = way.clone();
        move |h: &mut Harness<'static, App>, k: usize| {
            let at = along(&way, 0.1 * length + step * k as f64);
            h.state_mut().ready().unwrap().view3d.camera = Some(camera(at, d));
        }
    };
    let pan = |across: f64, step: f64| {
        let way = way.clone();
        move |h: &mut Harness<'static, App>, k: usize| {
            let at = along(&way, 0.1 * length + step * k as f64);
            let plan = &mut h.state_mut().ready().unwrap().plan;
            plan.set_view([at[0], at[1]], 700.0 / across);
        }
    };
    let middle = along(&way, 0.4 * length);
    let turn = move |h: &mut Harness<'static, App>, k: usize| {
        let mut c = camera(middle, 1500.0);
        c.yaw += 0.02 * k as f64;
        h.state_mut().ready().unwrap().view3d.camera = Some(c);
    };
    let zoom = move |h: &mut Harness<'static, App>, k: usize| {
        let d = 200e3 * (150.0f64 / 200e3).powf(k as f64 / 179.0);
        h.state_mut().ready().unwrap().view3d.camera = Some(camera(middle, d));
    };
    let moves: Vec<Move<'_>> = vec![
        (
            "3D flying at 0.6 km",
            Tab::View3d,
            Box::new(fly(600.0, 15.0)),
        ),
        ("3D flying at 3 km", Tab::View3d, Box::new(fly(3e3, 60.0))),
        (
            "3D flying at 30 km",
            Tab::View3d,
            Box::new(fly(30e3, 400.0)),
        ),
        ("3D turning at 1.5 km", Tab::View3d, Box::new(turn)),
        ("3D zoom 200 km to 150 m", Tab::View3d, Box::new(zoom)),
        (
            "plan panning, 400 m wide",
            Tab::Plan,
            Box::new(pan(400.0, 4.0)),
        ),
        (
            "plan panning, 3 km wide",
            Tab::Plan,
            Box::new(pan(3e3, 30.0)),
        ),
        (
            "plan panning, 30 km wide",
            Tab::Plan,
            Box::new(pan(30e3, 300.0)),
        ),
    ];
    let rounds: usize = rounds.unwrap_or(3);
    for (name, tab, go) in moves.iter().filter(|m| m.0.contains(&only)) {
        h.state_mut().show_tab(*tab);
        let mut times: [Vec<Frame>; 3] = Default::default();
        let mut said = [String::new(), String::new()];
        for _ in 0..rounds {
            for (n, with) in [With::Off, With::Cold, With::Warm].into_iter().enumerate() {
                if with == With::Cold {
                    let _ = std::fs::remove_dir_all(&folder);
                }
                use_folder(&folder);
                let r = h.state_mut().ready().unwrap();
                r.view3d.ground.hide();
                r.model.server_tiles = if with == With::Off {
                    ServerTiles::default()
                } else {
                    played(&kinds, |x, y| ohl_synth::ground(1, x, y), in_turns())
                };
                for l in [Layer::ServerPhotos, Layer::ServerGround] {
                    if with == With::Off {
                        r.visible.remove(&l);
                    } else {
                        r.visible.insert(l);
                    }
                }
                go(&mut h, 0);
                let first = settle(&mut h);
                for k in 0..180 {
                    let t = Instant::now();
                    go(&mut h, k);
                    let (f, _, _) = frame(&mut h, &device);
                    times[n].push(f);
                    std::thread::sleep(FRAME.saturating_sub(t.elapsed()));
                }
                let last = settle(&mut h);
                if with != With::Off {
                    let r = h.state_mut().ready().unwrap();
                    said[n - 1] = format!(
                        "all there after {first:.1} s at its start, {last:.1} s at its end; {:?}; \
                         {:?}; plan {} tiles",
                        r.model.server_tiles.stats(),
                        r.view3d.ground.stats,
                        r.plan.photos_drawn(),
                    );
                    if let Some(dir) = &shots {
                        std::fs::create_dir_all(dir).unwrap();
                        let image = h.render().unwrap();
                        let file = name.replace([' ', ','], "-");
                        image.save(dir.join(format!("{file}-{n}.png"))).unwrap();
                    }
                    // (Written to the end, for the warm one.)
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
        println!("{name}");
        for (n, what) in ["off", "cold", "warm"].iter().enumerate() {
            let mut t: Vec<f64> = times[n].iter().map(Frame::total).collect();
            t.sort_by(f64::total_cmp);
            let over = |ms: f64| t.iter().filter(|v| **v > ms).count();
            println!(
                "  {what:<5} median {:>5.1}  p95 {:>5.1}  p99 {:>5.1}  longest {:>6.1} ms; over 16.7 ms {} of \
                 {}, over 33 ms {}{}",
                median(t.iter().copied()),
                t[t.len() * 95 / 100],
                t[t.len() * 99 / 100],
                t[t.len() - 1],
                over(16.7),
                t.len(),
                over(33.0),
                if n > 0 {
                    format!("; {}", said[n - 1])
                } else {
                    String::new()
                }
            );
            let part = |of: fn(&Frame) -> f64| median(times[n].iter().map(of));
            println!(
                "        app {:.1}, tess {:.1}, gpu {:.1}; load {}",
                part(|f| f.app),
                part(|f| f.tess),
                part(|f| f.gpu),
                load()
            );
            // The slowest frames, with what took longest in them.
            let mut slow: Vec<&Frame> = times[n].iter().collect();
            slow.sort_by(|a, b| b.total().total_cmp(&a.total()));
            for f in slow.iter().take(4) {
                let mut p = f.phases.clone();
                p.sort_by(|a, b| b.1.total_cmp(&a.1));
                let p: Vec<String> = p
                    .iter()
                    .take(8)
                    .map(|(n, t)| format!("{n} {t:.1}"))
                    .collect();
                println!(
                    "        {:.1} ms: app {:.1}, tess {:.1}, gpu {:.1}: {}",
                    f.total(),
                    f.app,
                    f.tess,
                    f.gpu,
                    p.join(", ")
                );
            }
        }
    }
    println!(
        "load {}; memory {:.0} MB",
        load(),
        crate::country_bench::memory()
    );
}
