// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The 3D view of a country going up into the sky
//! (docs/development/performance.md, "Going up over a country"): opened
//! as the window opens it (its LiDAR read by place, its ground made after
//! the opening and kept where `OHL_GROUND_FOLDER` names a folder), one
//! route worked on, then four more (of other sizes, far from each other,
//! as Apply in Versions › Working on… sets them) and at once up, in first
//! person, while their ground is made (`OHL_BENCH_RISE` seconds); then,
//! everything there, the camera from
//! near the ground over the first route up to the whole country: at each
//! distance the way up to it, turning by the mouse and panning — about the
//! route, then in first person with the mouse captured (the crosshair
//! aims: the snap marker looked for there) — without
//! waiting between (as a user flies), then what is drawn and held, and
//! the same once nothing is left to make there; at the end back down,
//! settled. Each frame's time by part (the spans), the frames over
//! 100 ms, the LiDAR points drawn and asked for, the chunks drawn by
//! level, the ground's pieces, what the graphics card holds, the memory.
//!
//! ```bash
//! OHL_BENCH_FILE=/path/to/copy.ohl OHL_GROUND_FOLDER=/path/to/folder OHL_BENCH_ROUTE=ID \
//!   cargo test --profile bench-fast -p ohl-app country_sky_benchmark -- --ignored --nocapture
//! # OHL_BENCH_THEN=ID,ID,…   the other routes worked on (default: four chosen)
//! # OHL_BENCH_HEIGHTS=KM,…   the camera's distances (default 0.3,1,3,10,30,100,300)
//! # OHL_BENCH_FLY=orbit|first  the camera turned about the route, or first person (default both)
//! # OHL_BENCH_HIDE=NAME,…     the layers of these names hidden (what each costs)
//! # OHL_BENCH_RISE=S         the way up at once after the routes, s (default 30; 0: none)
//! # OHL_BENCH_PITCH=DEG      how far down first person looks (default 35)
//! # OHL_BENCH_TOOL=KEY       the tool held in first person (default select; e.g. measure_distance)
//! # OHL_BENCH_HAND=wheel,keys  up by the input alone, as a user goes: at once after the
//! #                            routes are applied, then with everything there
//! # OHL_BENCH_SIZE=WxH@P     the window, points and pixels per point (default 1500x950@2)
//! # OHL_BENCH_PLAN=1         the plan open beside the 3D view
//! # OHL_BENCH_CLICKS=KM,…    clicks of the measuring tool from these heights
//! # OHL_BENCH_SNAPS=all      everything that can be snapped to
//! # OHL_BENCH_SHOTS=DIR      pictures settled near the ground, at the start and back
//! # OHL_BENCH_FRAMES=MS      every frame slower said with its parts (default 100)
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use eframe::egui;
use egui_kittest::Harness;

use crate::app::{App, Tab};
use crate::model::{self, Sources, ViewPrefs};

/// A frame: the app's own time, cutting its shapes into triangles,
/// waiting for the graphics card, ms; its parts.
#[derive(Default, Clone)]
struct Frame {
    app: f64,
    tess: f64,
    gpu: f64,
    parts: Vec<(&'static str, f64)>,
}

impl Frame {
    fn total(&self) -> f64 {
        self.app + self.tess + self.gpu
    }
}

fn median(v: impl Iterator<Item = f64>) -> f64 {
    let mut v: Vec<f64> = v.collect();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// One frame stepped and measured.
fn frame(h: &mut Harness<'static, App>, device: &eframe::wgpu::Device) -> Frame {
    let _ = crate::perf::take();
    let t = Instant::now();
    h.step();
    let app = t.elapsed().as_secs_f64() * 1e3;
    let parts = crate::perf::take()
        .into_iter()
        .map(|(n, d, _)| (n, d.as_secs_f64() * 1e3))
        .collect();
    let t = Instant::now();
    let _ = device.poll(eframe::wgpu::PollType::wait_indefinitely());
    let gpu = t.elapsed().as_secs_f64() * 1e3;
    let shapes = h.output().shapes.clone();
    let ppp = h.output().pixels_per_point;
    let t = Instant::now();
    let _ = h.ctx.tessellate(shapes, ppp);
    let tess = t.elapsed().as_secs_f64() * 1e3;
    Frame {
        app,
        tess,
        gpu,
        parts,
    }
}

/// Every frame slower than this said with its parts, ms.
fn said_over() -> f64 {
    ohl_core::env::var("OHL_BENCH_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100.0)
}

fn parts_said(parts: &[(&'static str, f64)], at_least: f64) -> String {
    let mut p = parts.to_vec();
    p.sort_by(|a, b| b.1.total_cmp(&a.1));
    p.iter()
        .filter(|p| p.1 >= at_least)
        .take(12)
        .map(|(n, ms)| format!("{n} {ms:.0}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `n` frames, `motion` before each; said, and the frames over 100 ms
/// returned with the worst.
fn run(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
    name: &str,
    n: usize,
    mut motion: impl FnMut(&mut Harness<'static, App>, usize),
) -> (usize, f64) {
    let over = said_over();
    let mut frames = Vec::new();
    for k in 0..n {
        motion(h, k);
        let f = frame(h, device);
        if f.total() > over {
            println!(
                "      {name}, frame {k}: {:.0} ms (app {:.0}, tess {:.0}, gpu {:.0}): {}",
                f.total(),
                f.app,
                f.tess,
                f.gpu,
                parts_said(&f.parts, 5.0)
            );
        }
        frames.push(f);
    }
    said(name, &frames)
}

/// `frames` said: their median, the slowest, how many are slow, their
/// parts; how many are over 100 ms and the slowest.
fn said(name: &str, frames: &[Frame]) -> (usize, f64) {
    let n = frames.len();
    let worst = frames
        .iter()
        .max_by(|a, b| a.total().total_cmp(&b.total()))
        .cloned()
        .unwrap_or_default();
    let count = |ms: f64| frames.iter().filter(|f| f.total() > ms).count();
    println!(
        "  {name:<34} {n:>3} frames: median {:>6.1} ms (app {:.1}, tess {:.1}, gpu {:.1}), worst \
         {:>6.1} (app {:.1}, tess {:.1}, gpu {:.1}); over 33 ms {}, over 100 ms {}",
        median(frames.iter().map(Frame::total)),
        median(frames.iter().map(|f| f.app)),
        median(frames.iter().map(|f| f.tess)),
        median(frames.iter().map(|f| f.gpu)),
        worst.total(),
        worst.app,
        worst.tess,
        worst.gpu,
        count(33.0),
        count(100.0),
    );
    // Each part: its median over the frames and its longest.
    let mut by: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for f in frames {
        for (p, ms) in &f.parts {
            by.entry(p).or_default().push(*ms);
        }
    }
    let mut rows: Vec<(&str, f64, f64)> = by
        .into_iter()
        .map(|(p, v)| {
            let mut all = v.clone();
            all.resize(frames.len(), 0.0);
            (
                p,
                median(all.into_iter()),
                v.iter().copied().fold(0.0, f64::max),
            )
        })
        .filter(|r| r.0 != "app ui" && (r.1 >= 1.0 || r.2 >= 8.0))
        .collect();
    rows.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (p, m, w) in rows.iter().take(10) {
        println!("      {p:<36} median {m:>6.1}  longest {w:>6.1}");
    }
    (count(100.0), worst.total())
}

/// `frames` said as a user feels them: the median, the 90th percentile and
/// the slowest, the share of them slower than 60 and than 30 pictures a
/// second; the parts of those in the slowest tenth.
fn felt(name: &str, frames: &[Frame]) {
    let mut all: Vec<&Frame> = frames.iter().collect();
    all.sort_by(|a, b| a.total().total_cmp(&b.total()));
    let n = all.len();
    let at = |q: f64| all[((n as f64 * q) as usize).min(n - 1)].total();
    let share = |ms: f64| 100 * all.iter().filter(|f| f.total() > ms).count() / n;
    println!(
        "  {name:<34} {n:>4} frames: median {:>5.1} ms, 90 % {:>5.1}, longest {:>6.1}; over 17 ms \
         {:>2} %, over 33 ms {:>2} %; app {:.1}, tess {:.1}, gpu {:.1}",
        at(0.5),
        at(0.9),
        at(1.0),
        share(17.0),
        share(33.0),
        median(frames.iter().map(|f| f.app)),
        median(frames.iter().map(|f| f.tess)),
        median(frames.iter().map(|f| f.gpu)),
    );
    let slow = &all[(n * 9 / 10).min(n - 1)..];
    let mut by: BTreeMap<&str, f64> = BTreeMap::new();
    for (p, ms) in slow.iter().flat_map(|f| &f.parts) {
        *by.entry(p).or_default() += ms / slow.len() as f64;
    }
    let mut by: Vec<_> = by.into_iter().filter(|r| r.1 >= 1.5).collect();
    by.sort_by(|a, b| b.1.total_cmp(&a.1));
    let gpu = slow.iter().map(|f| f.gpu).sum::<f64>() / slow.len() as f64;
    let parts: Vec<_> = by
        .iter()
        .take(9)
        .map(|(p, ms)| format!("{p} {ms:.0}"))
        .collect();
    println!(
        "      the slowest tenth, on average: gpu {gpu:.0}, {}",
        parts.join(", ")
    );
}

/// Up as a user goes, by the input alone, from 300 m for `seconds`: with
/// the wheel over the view and drags that turn it (`wheel`), or in first
/// person with the keys held and the mouse moved. The frames by the eye's
/// height over `target`.
fn by_hand(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
    target: [f64; 3],
    wheel: bool,
    seconds: f64,
    when: &str,
) {
    use egui::{Event, Modifiers, PointerButton};
    let how = if wheel { "by the wheel" } else { "by the keys" };
    capture(h, !wheel);
    hold(h, true);
    let r = h.state_mut().ready().unwrap();
    r.view3d.camera = Some(if wheel {
        camera(target, 500.0)
    } else {
        eye_at(target, 300.0, 0.0)
    });
    // (Fast, as set for a country, and with Ctrl held four times that.)
    r.view3d.controls.speed = 4.0 * 523.0;
    h.step();
    let mid = h.state_mut().ready().unwrap().view3d.rect.unwrap().center();
    let tool = h.state_mut().ready().unwrap().hotbar.tool().key_name();
    println!("== up {how}, {tool} held, {when}; load {}", load());
    let key = |pressed| Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    if wheel {
        h.input_mut().events.push(Event::PointerMoved(mid));
    } else {
        h.input_mut().events.push(key(true));
    }
    let over = said_over();
    let mut by: BTreeMap<usize, Vec<Frame>> = BTreeMap::new();
    let started = Instant::now();
    let (mut k, mut up, mut down) = (0usize, 300.0, false);
    while started.elapsed().as_secs_f64() < seconds {
        let t = k as f32 / 60.0;
        let i = h.input_mut();
        if wheel {
            // A second of the wheel, then a second of turning.
            let turning = k / 60 % 2 == 1;
            let pos = mid + 120.0 * egui::vec2((1.7 * t).sin(), 0.4 * (2.3 * t).cos());
            if turning != down {
                i.events.push(button(pos, turning));
                down = turning;
            }
            i.events.push(Event::PointerMoved(pos));
            if !turning && k.is_multiple_of(4) && up < 400e3 {
                i.events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -60.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                });
            }
        } else {
            i.events.push(Event::MouseMoved(
                4.0 * egui::vec2((1.1 * t).sin(), 0.3 * (0.7 * t).cos()),
            ));
        }
        let one = Instant::now();
        let f = frame(h, device);
        let c = h.state_mut().ready().unwrap().view3d.camera.unwrap();
        up = c.eye()[2] - target[2];
        if f.total() > over {
            println!(
                "      {up:.0} m, frame {k}: {:.0} ms (app {:.0}, tess {:.0}, gpu {:.0}): {}",
                f.total(),
                f.app,
                f.tess,
                f.gpu,
                parts_said(&f.parts, 5.0)
            );
        }
        let band = [1e3, 3e3, 10e3, 30e3, 100e3];
        let band = band.iter().filter(|b| up > **b).count();
        by.entry(band).or_default().push(f);
        k += 1;
        let ms = one.elapsed().as_secs_f64() * 1e3;
        if ms < 16.6 {
            std::thread::sleep(std::time::Duration::from_secs_f64((16.6 - ms) / 1e3));
        }
    }
    if wheel {
        h.input_mut().events.push(button(mid, false));
    } else {
        h.input_mut().events.push(key(false));
    }
    h.step();
    let names = [
        "to 1 km",
        "1 to 3 km",
        "3 to 10 km",
        "10 to 30 km",
        "30 to 100 km",
        "over 100 km",
    ];
    for (band, frames) in &by {
        felt(&format!("{how}, {}", names[*band]), frames);
    }
    println!("  after it, {up:.0} m up: {}", drawn(h));
    capture(h, false);
}

/// Holds the benchmark's tool (`OHL_BENCH_TOOL`), or Select.
fn hold(h: &mut Harness<'static, App>, on: bool) {
    let held = ohl_core::env::var("OHL_BENCH_TOOL").ok();
    let held = crate::tools::Tool::ALL
        .into_iter()
        .find(|t| on && held.as_deref() == Some(t.key_name()));
    let r = h.state_mut().ready().unwrap();
    r.hotbar.hold(held.unwrap_or(crate::tools::Tool::Select));
}

/// The process's memory, MB (resident).
fn memory() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .unwrap_or(0.0)
        / 1024.0
}

fn load() -> String {
    let out = std::process::Command::new("uptime").output().unwrap();
    let t = String::from_utf8_lossy(&out.stdout).into_owned();
    t.rsplit("load averages:")
        .next()
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// Whether nothing is left to build, read or solve.
fn at_rest(h: &mut Harness<'static, App>) -> bool {
    let r = h.state_mut().ready().unwrap();
    r.view3d.pending() + r.model.solving.len() == 0 && !r.profile.pending()
}

/// Frames until nothing is left to make, at most `s` seconds: how many,
/// how long, the slowest, the frames over 100 ms.
fn settle(h: &mut Harness<'static, App>, s: f64) -> (usize, f64, f64, usize) {
    let t = Instant::now();
    let over = said_over();
    let (mut n, mut worst, mut over_100) = (0, 0f64, 0);
    loop {
        let _ = crate::perf::take();
        let one = Instant::now();
        h.step();
        let ms = one.elapsed().as_secs_f64() * 1e3;
        worst = worst.max(ms);
        over_100 += usize::from(ms > 100.0);
        n += 1;
        if ms > over {
            let parts: Vec<(&'static str, f64)> = crate::perf::take()
                .into_iter()
                .map(|(n, d, _)| (n, d.as_secs_f64() * 1e3))
                .collect();
            println!(
                "      settling, frame {n}: {ms:.0} ms: {}",
                parts_said(&parts, 5.0)
            );
        }
        if (at_rest(h) && n > 3) || t.elapsed().as_secs_f64() > s {
            return (n, t.elapsed().as_secs_f64(), worst, over_100);
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn camera(target: [f64; 3], distance: f64) -> ohl_render::Camera {
    ohl_render::Camera {
        target,
        distance,
        yaw: (-120f64).to_radians(),
        pitch: 35f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    }
}

/// The middle of a route's longest alignment, on its centreline.
fn middle_of(m: &model::Model, route: &str) -> Option<[f64; 3]> {
    let length = |p: &[[f64; 3]]| {
        p.windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum::<f64>()
    };
    let way = m
        .alignment_views()
        .iter()
        .filter(|v| v.route == route)
        .map(|v| v.centreline(&m.line))
        .max_by(|a, b| length(a).total_cmp(&length(b)))?;
    let mut d = 0.5 * length(&way);
    for w in way.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if d <= l && l > 0.0 {
            let t = d / l;
            return Some([0, 1, 2].map(|k| w[0][k] + t * (w[1][k] - w[0][k])));
        }
        d -= l;
    }
    way.last().copied()
}

/// Four routes more than `first`: one in each quarter of the routes by
/// their structures, each the farthest from those chosen before (by the
/// middle of their structures).
fn four_more(m: &model::Model, first: &str) -> Vec<String> {
    let of = m.routes_of();
    let mut middle: BTreeMap<&str, ([f64; 2], usize)> = BTreeMap::new();
    for st in m.line.structures.iter() {
        for r in of.structures.get(&st.id).into_iter().flatten() {
            let e = middle.entry(r.as_str()).or_insert(([0.0; 2], 0));
            e.0 = [e.0[0] + st.position[0], e.0[1] + st.position[1]];
            e.1 += 1;
        }
    }
    let at: BTreeMap<&str, ([f64; 2], usize)> = middle
        .into_iter()
        .map(|(r, (p, n))| (r, ([p[0] / n as f64, p[1] / n as f64], n)))
        .collect();
    let Some(&(here, _)) = at.get(first) else {
        return Vec::new();
    };
    let mut others: Vec<(&str, [f64; 2], usize)> = at
        .iter()
        .filter(|(r, (_, n))| **r != first && *n >= 4)
        .map(|(r, (p, n))| (*r, *p, *n))
        .collect();
    others.sort_by_key(|o| (o.2, o.0));
    let mut chosen = vec![here];
    let mut out = Vec::new();
    let quarter = others.len().div_ceil(4).max(1);
    for band in others.chunks(quarter) {
        let far = band.iter().max_by(|a, b| {
            let d = |p: [f64; 2]| {
                chosen
                    .iter()
                    .map(|c| (p[0] - c[0]).hypot(p[1] - c[1]))
                    .fold(f64::INFINITY, f64::min)
            };
            d(a.1).total_cmp(&d(b.1))
        });
        if let Some((r, p, _)) = far {
            chosen.push(*p);
            out.push((*r).to_owned());
        }
    }
    out
}

/// What is drawn and held, in words.
fn drawn(h: &mut Harness<'static, App>) -> String {
    let r = h.state_mut().ready().unwrap();
    let v = &r.view3d;
    let mut s = String::new();
    for l in crate::lod::CHUNKED {
        if let Some(st) = v.lod_stats(l)
            && st.chunks > 0
        {
            s += &format!(
                "{} {:?} of {}{}; ",
                l.name(),
                st.drawn,
                st.chunks,
                if st.pending > 0 {
                    format!(" ({} to build)", st.pending)
                } else {
                    String::new()
                }
            );
        }
    }
    if let Some(p) = v.stream_stats() {
        s += &format!(
            "LiDAR {} points in {} nodes ({} chosen, {} asked for, {} waiting; held {} nodes, {} \
             points); ",
            p.points, p.drawn, p.selected, p.wanted, p.pending, p.cached.0, p.cached.1
        );
    }
    let held = v.held_counts();
    let d = v.drawn_counts(&r.visible);
    s += &format!(
        "drawn {} seg {} pts {} tri; chunks held {} seg {} pts {} tri ({:.0} MB); height model \
         {:?}; ",
        d[0],
        d[1],
        d[2],
        held[0],
        held[1],
        held[2],
        (held[0] * 32 + held[1] * 20 + held[2] * 48) as f64 / 1e6,
        v.height.stats,
    );
    if let Some(g) = &r.model.ground {
        s += &format!("ground pieces {} of {}; ", g.pieces().len(), g.num_parts());
    }
    s += &format!("memory {:.0} MB", memory());
    s
}

/// Clicks of the measuring tool on the ground 30 m beside structures of the
/// country, along lines of sight 35° down from `heights` above them, on
/// ground not asked about before (on the ground itself: a view this high
/// clicks the structure beside, within some pixels): the time until the
/// point is there, the slowest frame, and how far the point is from the one
/// on the same line from 2 km away.
fn clicks(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
    target: [f64; 3],
    heights: &[f64],
) {
    let tool = crate::tools::Tool::MeasureDistance;
    h.state_mut().ready().unwrap().hotbar.hold(tool);
    println!("== a click of the measuring tool; load {}", load());
    let ctx = h.ctx.clone();
    for (k, &up) in heights.iter().enumerate() {
        let r = h.state_mut().ready().unwrap();
        r.measuring.cancel();
        r.status = None;
        let all = &r.model.line.structures;
        let mut aimed = all[(k + 1) * all.len() / (heights.len() + 2)].position;
        aimed[0] += 30.0;
        let (sin, cos) = 35f64.to_radians().sin_cos();
        let along = [0.0, cos, -sin];
        let from = |away: f64| crate::edit::GroundRay {
            from: [0, 1, 2].map(|i| aimed[i] - away * along[i]),
            along,
            // (The view over the first route.)
            fallback_z: target[2],
            clip: None,
        };
        let nothing = crate::selection::Use {
            target: crate::selection::Selection::None,
            at: None,
            on: None,
        };
        let t = Instant::now();
        if let Some((used, _)) = r.click_on_ground(&ctx, nothing, None, from(up / sin)) {
            r.use_tool(used);
        }
        let first = t.elapsed().as_secs_f64() * 1e3;
        let mut worst = 0f64;
        let mut n = 0;
        let at = loop {
            let r = h.state_mut().ready().unwrap();
            if let Some(p) = r.measuring.picks.first() {
                break Some(p.at);
            }
            if r.status.is_some() || t.elapsed().as_secs() > 60 {
                break None;
            }
            worst = worst.max(frame(h, device).total());
            n += 1;
        };
        let took = t.elapsed().as_secs_f64();
        let r = h.state_mut().ready().unwrap();
        let low = from(2_000.0).meets(r.model.ground.as_deref(), &|| false);
        println!(
            "  from {} km: after {took:.2} s, the click {first:.1} ms, {n} frames, the slowest \
             {worst:.0} ms; {}",
            up / 1e3,
            match (at, low) {
                (Some(p), Some(q)) => format!(
                    "the point at {:.2} m, {:.2} m from that from 2 km away ({:.2} m)",
                    p[2],
                    [0, 1, 2]
                        .map(|i| (p[i] - q[i]).powi(2))
                        .iter()
                        .sum::<f64>()
                        .sqrt(),
                    q[2]
                ),
                (p, q) => format!("{p:?}; from 2 km away {q:?}; {:?}", r.status),
            }
        );
    }
    h.state_mut().ready().unwrap().measuring.cancel();
}

/// First person: the mouse captured, points and lines snapped to as set
/// by a user who edits (structures, spans, jumpers, attachments); or free
/// again.
fn capture(h: &mut Harness<'static, App>, on: bool) {
    use crate::selection::Snap;
    let r = h.state_mut().ready().unwrap();
    r.snaps.0 = [Snap::Structure, Snap::Span, Snap::Jumper, Snap::Attachment].into();
    if ohl_core::env::var("OHL_BENCH_SNAPS").is_ok_and(|v| v == "all") {
        r.snaps.0 = Snap::ALL.into_iter().collect();
    }
    let scheme = if on { "minecraft" } else { "orbit" };
    r.view3d.controls = crate::controls::Controls::by_name(scheme).unwrap();
    r.view3d.captured = on;
    hold(h, on);
}

/// First person's camera, the eye `up` m over `target`'s ground, flown on
/// `on` m, looking [`pitch`] down (what is looked at far enough that
/// nothing in view is cut off).
fn eye_at(target: [f64; 3], up: f64, on: f64) -> ohl_render::Camera {
    let pitch = pitch();
    let mut c = camera(target, up / 35f64.to_radians().sin());
    let eye = c.eye();
    c.pitch = pitch;
    c.target = target;
    let there = c.eye();
    c.target = [0, 1, 2].map(|k| target[k] + eye[k] - there[k]);
    c.fly(on, 0.0, 0.0);
    c
}

/// How far down first person looks, radians (`OHL_BENCH_PITCH`).
fn pitch() -> f64 {
    ohl_core::env::var("OHL_BENCH_PITCH")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(35.0)
        .to_radians()
}

/// Up at once after the routes were chosen, in first person, from 300 m to
/// 100 km in `seconds`, looking left and right, while the routes' ground
/// is made and drawn: the frames by the height they were drawn at.
fn rise_at_once(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
    target: [f64; 3],
    seconds: f64,
) {
    h.state_mut().show_tab(Tab::View3d);
    capture(h, true);
    println!("== up at once, first person; load {}", load());
    let over = said_over();
    let started = Instant::now();
    let mut by: BTreeMap<usize, Vec<Frame>> = BTreeMap::new();
    let mut k = 0usize;
    loop {
        let t = started.elapsed().as_secs_f64() / seconds;
        if t > 1.0 {
            break;
        }
        let up = 300.0 * (100e3f64 / 300.0).powf(t);
        let yaw = 0.5 * (t * seconds).sin();
        let mut c = eye_at(target, up, 0.0);
        c.look(yaw, 0.0);
        h.state_mut().ready().unwrap().view3d.camera = Some(c);
        let f = frame(h, device);
        if f.total() > over {
            println!(
                "      up at once, {up:.0} m, frame {k}: {:.0} ms (app {:.0}, tess {:.0}, gpu \
                 {:.0}): {}",
                f.total(),
                f.app,
                f.tess,
                f.gpu,
                parts_said(&f.parts, 5.0)
            );
        }
        let band = [1e3, 3e3, 10e3, 30e3].iter().filter(|b| up > **b).count();
        by.entry(band).or_default().push(f);
        k += 1;
        // (As a screen of 60 pictures a second waits.)
        let ms = by[&band].last().unwrap().total();
        if ms < 16.0 {
            std::thread::sleep(std::time::Duration::from_secs_f64((16.0 - ms) / 1e3));
        }
    }
    let names = [
        "to 1 km",
        "1 to 3 km",
        "3 to 10 km",
        "10 to 30 km",
        "30 to 100 km",
    ];
    for (band, frames) in &by {
        said(&format!("up at once, {}", names[*band]), frames);
    }
    println!("  after it: {}", drawn(h));
    capture(h, false);
}

/// The flight in first person: the mouse captured, points and lines
/// snapped to as set by a user who edits (structures, spans, jumpers,
/// attachments), the eye straight up from `heights`' first to its last
/// (the view 35° down), at each looking around with the mouse and flying
/// on; a row of the table for each height.
fn first_person(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
    target: [f64; 3],
    heights: &[f64],
    table: &mut Vec<(String, usize, f64, String)>,
) {
    capture(h, true);
    let at = |up: f64, on: f64| eye_at(target, up, on);
    let mut previous = heights[0];
    h.state_mut().ready().unwrap().view3d.camera = Some(at(previous, 0.0));
    settle(h, 120.0);
    for &up in heights {
        let here = format!(
            "{} up",
            if up < 1e3 {
                format!("{up:.0} m")
            } else {
                format!("{:.0} km", up / 1e3)
            }
        );
        println!("== first person, {here}; load {}", load());
        let (mut over, mut worst) = (0, 0f64);
        let mut add = |r: (usize, f64)| {
            over += r.0;
            worst = worst.max(r.1);
        };
        if up > previous {
            add(run(h, device, &format!("up to {here}"), 40, |h, k| {
                let t = (k + 1) as f64 / 40.0;
                h.state_mut().ready().unwrap().view3d.camera =
                    Some(at(previous * (up / previous).powf(t), 0.0));
            }));
        }
        add(run(
            h,
            device,
            &format!("{here}, looking around"),
            80,
            |h, k| {
                let x = if (k / 40) % 2 == 0 { 5.0 } else { -5.0 };
                h.event(egui::Event::MouseMoved(egui::vec2(x, 0.1 * x)));
            },
        ));
        add(run(h, device, &format!("{here}, flying on"), 40, |h, k| {
            h.state_mut().ready().unwrap().view3d.camera = Some(at(up, 0.005 * up * k as f64));
        }));
        let captured = h.state_mut().ready().unwrap().view3d.captured;
        let (n, s, slowest, o) = settle(h, 120.0);
        let settled = drawn(h);
        println!(
            "  settled in {n} frames, {s:.2} s (the slowest {slowest:.0} ms, {o} over 100 ms), the \
             mouse captured {captured}: {settled}"
        );
        table.push((format!("first person, {here}"), over, worst, settled));
        previous = up;
    }
    capture(h, false);
}

/// See the module.
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_sky_benchmark() {
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    let Some(first) = var("OHL_BENCH_ROUTE") else {
        eprintln!("OHL_BENCH_ROUTE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    crate::country_bench::as_the_window();
    if var(ohl_io::ground_file::VARIABLE).is_some() {
        ohl_io::ground_file::begin(None);
    }
    let shots = var("OHL_BENCH_SHOTS").map(std::path::PathBuf::from);
    println!("load {}", load());
    let t = Instant::now();
    let m = model::load(
        Sources {
            file: file.into(),
            point_budget: 2_000_000,
            corridor: 60.0,
            ground_later: Some(model::SAMPLED_ABOVE),
            streamed_above: Some(model::SAMPLED_ABOVE),
            view: Some(ViewPrefs {
                work_routes: vec![first.clone()],
                ..ViewPrefs::default()
            }),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    let size: Vec<f32> = var("OHL_BENCH_SIZE")
        .map(|v| v.split(['x', '@']).filter_map(|n| n.parse().ok()).collect())
        .filter(|v: &Vec<f32>| v.len() == 3)
        .unwrap_or(vec![1500.0, 950.0, 2.0]);
    let state = std::cell::RefCell::new(None);
    let mut h = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(size[2])
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(1)
        .wgpu()
        .build_eframe(|cc| {
            state.replace(cc.wgpu_render_state.clone());
            App::with_model(m, cc.wgpu_render_state.clone())
        });
    let device = state.take().expect("a GPU").device.clone();
    if var("OHL_BENCH_PLAN").is_some() {
        h.state_mut().plan_beside();
    }
    crate::perf::enable(true);
    let wait_ground = |h: &mut Harness<'static, App>, what: &str| {
        let at = Instant::now();
        let (mut n, mut worst, mut over_100) = (0, 0f64, 0);
        loop {
            let _ = crate::perf::take();
            let one = Instant::now();
            h.step();
            let ms = one.elapsed().as_secs_f64() * 1e3;
            n += 1;
            worst = worst.max(ms);
            over_100 += usize::from(ms > 100.0);
            if ms > said_over() {
                let parts: Vec<(&'static str, f64)> = crate::perf::take()
                    .into_iter()
                    .map(|(n, d, _)| (n, d.as_secs_f64() * 1e3))
                    .collect();
                println!(
                    "      {what}, frame {n} at {:.2} s: {ms:.0} ms: {}",
                    at.elapsed().as_secs_f64(),
                    parts_said(&parts, 5.0)
                );
            }
            let ground = h
                .state_mut()
                .ready()
                .unwrap()
                .model
                .ground_waits()
                .is_none();
            if (ground && at_rest(h)) || at.elapsed().as_secs() > 900 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        println!(
            "{what}: the ground there and all drawn after {:.2} s ({n} frames, {over_100} over 100 \
             ms, the slowest {worst:.0} ms); load {}",
            at.elapsed().as_secs_f64(),
            load()
        );
    };
    wait_ground(&mut h, "opened, one route");
    println!(
        "  opened in {:.1} s; {}",
        t.elapsed().as_secs_f64(),
        drawn(&mut h)
    );
    // Four more routes worked on.
    let then: Vec<String> = match var("OHL_BENCH_THEN") {
        Some(t) => t.split(',').map(str::to_owned).collect(),
        None => four_more(&h.state_mut().ready().unwrap().model, &first),
    };
    let routes: BTreeSet<String> = std::iter::once(first.clone())
        .chain(then.iter().cloned())
        .collect();
    {
        let m = &h.state_mut().ready().unwrap().model;
        let here = middle_of(m, &first).unwrap_or_default();
        let views = m.alignment_views();
        for r in &routes {
            let n: usize = views
                .iter()
                .filter(|v| &v.route == r)
                .map(|v| v.structures.len())
                .sum();
            let d =
                middle_of(m, r).map_or(f64::NAN, |p| (p[0] - here[0]).hypot(p[1] - here[1]) / 1e3);
            println!("  route {r}: {n} structures, {d:.0} km from the first");
        }
    }
    // (As Apply in Versions › Working on…: the profile on the first.)
    let r = h.state_mut().ready().unwrap();
    r.profile.show = routes
        .first()
        .map(|id| crate::profile::Show::Route(id.clone()));
    r.model.set_work_routes(routes.clone());
    let hand: Vec<String> = var("OHL_BENCH_HAND")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let secs = 45.0;
    for how in &hand {
        let target = middle_of(&h.state_mut().ready().unwrap().model, &first).unwrap();
        h.state_mut().show_tab(Tab::View3d);
        by_hand(
            &mut h,
            &device,
            target,
            how == "wheel",
            secs,
            "at once after Apply",
        );
        // (The other way: from one route again.)
        if hand.len() > 1 && Some(how) != hand.last() {
            let r = h.state_mut().ready().unwrap();
            r.model.set_work_routes([first.clone()].into());
            wait_ground(&mut h, "one route again");
            let r = h.state_mut().ready().unwrap();
            r.model.set_work_routes(routes.clone());
        }
    }
    let rise: f64 = var("OHL_BENCH_RISE")
        .and_then(|v| v.parse().ok())
        .unwrap_or(30.0);
    if rise > 0.0 {
        let target = middle_of(&h.state_mut().ready().unwrap().model, &first).unwrap();
        rise_at_once(&mut h, &device, target, rise);
    }
    wait_ground(&mut h, "five routes worked on");
    h.state_mut().show_tab(Tab::View3d);
    if let Some(hide) = var("OHL_BENCH_HIDE") {
        let r = h.state_mut().ready().unwrap();
        r.visible
            .retain(|l| !hide.split(',').any(|n| n == l.name()));
        println!("hidden: {hide}");
    }
    h.step();
    let target = middle_of(&h.state_mut().ready().unwrap().model, &first).unwrap();
    let heights: Vec<f64> = var("OHL_BENCH_HEIGHTS")
        .unwrap_or_else(|| "0.3,1,3,10,30,100,300".into())
        .split(',')
        .filter_map(|k| k.trim().parse::<f64>().ok())
        .map(|k| k * 1e3)
        .collect();
    let name = |d: f64| {
        if d < 1e3 {
            format!("{d:.0} m")
        } else {
            format!("{:.0} km", d / 1e3)
        }
    };
    let shot = |h: &mut Harness<'static, App>, name: &str| {
        if let Some(dir) = &shots {
            std::fs::create_dir_all(dir).unwrap();
            h.step();
            let image = h.render().unwrap();
            image.save(dir.join(format!("{name}.png"))).unwrap();
        }
    };
    h.state_mut().ready().unwrap().view3d.camera = Some(camera(target, heights[0]));
    let (n, s, worst, over) = settle(&mut h, 300.0);
    println!(
        "near the ground ({}): settled in {n} frames, {s:.2} s, the slowest {worst:.0} ms, {over} \
         over 100 ms; {}",
        name(heights[0]),
        drawn(&mut h)
    );
    shot(&mut h, "near-start");
    let rect = h.state_mut().ready().unwrap().view3d.rect.unwrap();
    for how in &hand {
        by_hand(
            &mut h,
            &device,
            target,
            how == "wheel",
            secs,
            "everything there",
        );
    }
    if let Some(v) = var("OHL_BENCH_CLICKS") {
        let at: Vec<f64> = v
            .split(',')
            .filter_map(|k| k.trim().parse::<f64>().ok())
            .map(|k| k * 1e3)
            .collect();
        clicks(&mut h, &device, target, &at);
    }
    let mut table = Vec::new();
    let fly = var("OHL_BENCH_FLY");
    if fly.as_deref() != Some("orbit") {
        first_person(&mut h, &device, target, &heights, &mut table);
        h.state_mut().ready().unwrap().view3d.camera = Some(camera(target, heights[0]));
        settle(&mut h, 300.0);
    }
    let mut previous = heights[0];
    for &d in heights.iter().filter(|_| fly.as_deref() != Some("first")) {
        let here = name(d);
        println!("== {here}; load {}", load());
        let (mut over, mut worst) = (0, 0f64);
        let mut add = |r: (usize, f64)| {
            over += r.0;
            worst = worst.max(r.1);
        };
        if d != previous {
            let from = previous;
            add(run(
                &mut h,
                &device,
                &format!("up to {here}"),
                40,
                |h, k| {
                    let t = (k + 1) as f64 / 40.0;
                    let c = h
                        .state_mut()
                        .ready()
                        .unwrap()
                        .view3d
                        .camera
                        .as_mut()
                        .unwrap();
                    c.distance = from * (d / from).powf(t);
                },
            ));
        }
        // Turning by the mouse: its button held, the pointer moving over
        // the view back and forth (5 points a frame).
        let from = rect.center() - egui::vec2(200.0, 0.0);
        h.hover_at(from);
        h.drag_at(from);
        h.step();
        add(run(
            &mut h,
            &device,
            &format!("{here}, turning by the mouse"),
            80,
            |h, k| {
                let x = (k as f32 * 5.0) % 800.0;
                let x = if x > 400.0 { 800.0 - x } else { x };
                h.hover_at(from + egui::vec2(x, 0.1 * x));
            },
        ));
        h.drop_at(from);
        // Panning: the camera moved sideways by 1 % of its distance a
        // frame, there and back, the pointer over the view.
        h.hover_at(rect.center());
        let at = h.state_mut().ready().unwrap().view3d.camera.unwrap().target;
        add(run(
            &mut h,
            &device,
            &format!("{here}, panning"),
            40,
            |h, k| {
                let k = k as f64;
                let off = 0.01 * d * if k < 20.0 { k } else { 40.0 - k };
                let c = h
                    .state_mut()
                    .ready()
                    .unwrap()
                    .view3d
                    .camera
                    .as_mut()
                    .unwrap();
                c.target = [at[0] + off, at[1] + 0.5 * off, at[2]];
            },
        ));
        let moving = drawn(&mut h);
        println!("  after moving: {moving}");
        let (n, s, slowest, o) = settle(&mut h, 120.0);
        let settled = drawn(&mut h);
        println!(
            "  settled in {n} frames, {s:.2} s (the slowest {slowest:.0} ms, {o} over 100 ms): \
             {settled}"
        );
        table.push((here, over, worst, settled));
        previous = d;
    }
    // Back down near the ground, settled: the same picture as at first
    // (from the highest, where only first person was flown).
    let from = if fly.as_deref() == Some("first") {
        heights[heights.len() - 1]
    } else {
        previous
    };
    let down = heights[0];
    run(&mut h, &device, "back down", 40, |h, k| {
        let t = (k + 1) as f64 / 40.0;
        let c = h
            .state_mut()
            .ready()
            .unwrap()
            .view3d
            .camera
            .as_mut()
            .unwrap();
        c.distance = from * (down / from).powf(t);
    });
    h.state_mut().ready().unwrap().view3d.camera = Some(camera(target, down));
    let (n, s, worst, over) = settle(&mut h, 300.0);
    println!(
        "back near the ground: settled in {n} frames, {s:.2} s, the slowest {worst:.0} ms, {over} \
         over 100 ms; {}",
        drawn(&mut h)
    );
    shot(&mut h, "near-back");
    println!("\nby distance (moving: frames over 100 ms, the slowest; settled: what is drawn)");
    for (here, over, worst, settled) in &table {
        println!("  {here:>7}: {over} over 100 ms, the slowest {worst:.0} ms; {settled}");
    }
    println!("memory {:.0} MB; load {}", memory(), load());
}
