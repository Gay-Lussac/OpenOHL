// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The views with the routes of a whole country worked on
//! (docs/development/performance.md, "The views with a country's network"):
//! what a user does — turning, panning, flying along a route, zooming from
//! the whole network to one pylon, moving the mouse, an object selected,
//! the window Working on… — each a run of frames of the whole window in
//! its default layout (the profile under the 3D view), the median and the
//! worst frame, and where the worst frame's time went.
//!
//! ```bash
//! OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app country_view_benchmark -- --ignored --nocapture
//! # OHL_BENCH_ROUTES=all|one|most  the routes ticked (default all; most: all but one)
//! # OHL_BENCH_ROUTE=ID             that route worked on, the views centred on it (default: the longest)
//! # OHL_BENCH_VIEW=large|small     3000 × 1900 pixels at two per point, or 1600 × 1000 (default large)
//! # OHL_BENCH_FAR=KM               the render distance of every layer (default: the table's)
//! # OHL_BENCH_BARS=N               every structure with an outline of about N bars
//! # OHL_BENCH_ONLY=TEXT            the runs whose name holds it
//! # OHL_BENCH_SHOTS=DIR            a picture of each view, as PNG
//! # OHL_BENCH_PROFILE=closed       the profile's page closed
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use eframe::egui;
use egui_kittest::Harness;

use crate::app::{App, Tab};
use crate::model::{self, Sources, ViewPrefs};
use crate::selection::Selection;

/// A frame: the app's own time, tessellating its shapes, waiting for the
/// graphics card's image of the 3D view, ms; the phases.
#[derive(Default, Clone)]
pub(crate) struct Frame {
    pub(crate) app: f64,
    pub(crate) tess: f64,
    pub(crate) gpu: f64,
    pub(crate) phases: Vec<(&'static str, f64)>,
}

impl Frame {
    pub(crate) fn total(&self) -> f64 {
        self.app + self.tess + self.gpu
    }
}

/// A run of frames measured.
struct Run {
    name: String,
    frames: Vec<Frame>,
    shapes: usize,
    vertices: usize,
    drawn: [u64; 3],
    draws: usize,
}

pub(crate) fn median(v: impl Iterator<Item = f64>) -> f64 {
    let mut v: Vec<f64> = v.collect();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// One frame stepped and measured.
pub(crate) fn frame(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
) -> (Frame, usize, usize) {
    let _ = crate::perf::take();
    let t = Instant::now();
    h.step();
    let app = t.elapsed().as_secs_f64() * 1e3;
    let phases = crate::perf::take()
        .into_iter()
        .map(|(n, d, _)| (n, d.as_secs_f64() * 1e3))
        .collect();
    let t = Instant::now();
    let _ = device.poll(eframe::wgpu::PollType::wait_indefinitely());
    let gpu = t.elapsed().as_secs_f64() * 1e3;
    let shapes = h.output().shapes.clone();
    let n = shapes.len();
    let ppp = h.output().pixels_per_point;
    let t = Instant::now();
    let out = h.ctx.tessellate(shapes, ppp);
    let tess = t.elapsed().as_secs_f64() * 1e3;
    let vertices = out
        .iter()
        .map(|p| match &p.primitive {
            egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
            egui::epaint::Primitive::Callback(_) => 0,
        })
        .sum();
    (
        Frame {
            app,
            tess,
            gpu,
            phases,
        },
        n,
        vertices,
    )
}

/// `n` frames, `motion` before each.
fn run(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
    name: &str,
    n: usize,
    mut motion: impl FnMut(&mut Harness<'static, App>, usize),
) -> Run {
    let mut out = Run {
        name: name.to_owned(),
        frames: Vec::new(),
        shapes: 0,
        vertices: 0,
        drawn: [0; 3],
        draws: 0,
    };
    // Every frame slower than OHL_BENCH_FRAMES ms said with its parts.
    let over: Option<f64> = ohl_core::env::var("OHL_BENCH_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok());
    for k in 0..n {
        motion(h, k);
        let (f, shapes, vertices) = frame(h, device);
        if over.is_some_and(|o| f.app > o) {
            let mut parts = f.phases.clone();
            parts.sort_by(|a, b| b.1.total_cmp(&a.1));
            let parts: Vec<String> = parts
                .iter()
                .filter(|p| p.1 >= 10.0)
                .take(20)
                .map(|(n, ms)| format!("{n} {ms:.0}"))
                .collect();
            println!(
                "      {name}, frame {k}: {:.0} ms: {}",
                f.app,
                parts.join(", ")
            );
        }
        out.frames.push(f);
        out.shapes = out.shapes.max(shapes);
        out.vertices = out.vertices.max(vertices);
        let r = h.state_mut().ready().unwrap();
        if r.view3d.drawn {
            let d = r.view3d.drawn_counts(&r.visible);
            if d.iter().sum::<u64>() >= out.drawn.iter().sum::<u64>() {
                out.drawn = d;
                out.draws = r.view3d.draw_calls(&r.visible);
            }
        }
    }
    println!("{}", out.words());
    out
}

impl Run {
    fn words(&self) -> String {
        let worst = self
            .frames
            .iter()
            .max_by(|a, b| a.total().total_cmp(&b.total()))
            .cloned()
            .unwrap_or_default();
        let over = |ms: f64| self.frames.iter().filter(|f| f.total() > ms).count();
        let mut s = format!(
            "{:<44} {:>3} frames: median {:>7.1} ms (app {:.1}, tess {:.1}, gpu {:.1}), worst \
             {:>7.1} (app {:.1}, tess {:.1}, gpu {:.1}); over 16 ms {}, over 33 ms {}, over 50 ms {}; {} shapes, \
             {} vertices; 3D {} seg {} pts {} tri in {} draws\n",
            self.name,
            self.frames.len(),
            median(self.frames.iter().map(Frame::total)),
            median(self.frames.iter().map(|f| f.app)),
            median(self.frames.iter().map(|f| f.tess)),
            median(self.frames.iter().map(|f| f.gpu)),
            worst.total(),
            worst.app,
            worst.tess,
            worst.gpu,
            over(16.0),
            over(33.0),
            over(50.0),
            self.shapes,
            self.vertices,
            self.drawn[0],
            self.drawn[1],
            self.drawn[2],
            self.draws,
        );
        let names: Vec<&'static str> = {
            let mut v = Vec::new();
            for f in &self.frames {
                for (n, _) in &f.phases {
                    if !v.contains(n) {
                        v.push(*n);
                    }
                }
            }
            v
        };
        let of = |f: &Frame, n: &str| f.phases.iter().find(|p| p.0 == n).map_or(0.0, |p| p.1);
        for n in names {
            let (m, w) = (median(self.frames.iter().map(|f| of(f, n))), of(&worst, n));
            if m >= 0.3 || w >= 1.0 {
                s += &format!("    {n:<28} median {m:>7.2}  in the worst {w:>7.2}\n");
            }
        }
        // Each frame over 33 ms (two at 60 a second), with its three
        // longest phases: what dropped the frame.
        for (k, f) in self.frames.iter().enumerate() {
            if f.total() > 33.0 {
                let mut p = f.phases.clone();
                p.sort_by(|a, b| b.1.total_cmp(&a.1));
                let p: Vec<String> = p
                    .iter()
                    .filter(|p| p.0 != "app ui")
                    .take(4)
                    .map(|(n, d)| format!("{n} {d:.0}"))
                    .collect();
                s += &format!(
                    "    over 33 ms: frame {k} {:.0} ms (app {:.0}, tess {:.0}, gpu {:.0}): {}\n",
                    f.total(),
                    f.app,
                    f.tess,
                    f.gpu,
                    p.join(", ")
                );
            }
        }
        s.pop();
        s
    }
}

/// The process's memory, MB (resident).
pub(crate) fn memory() -> f64 {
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

/// The cores left free as OHL-Design leaves them for its window's thread.
pub(crate) fn as_the_window() {
    ohl_core::parallel::leave_free(crate::CORES_LEFT_FREE);
}

pub(crate) fn load() -> String {
    let out = std::process::Command::new("uptime").output().unwrap();
    let t = String::from_utf8_lossy(&out.stdout).into_owned();
    t.rsplit("load averages:")
        .next()
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// Frames until nothing is left to build or solve, at most `s` seconds:
/// how many, how long, the slowest.
pub(crate) fn settle(h: &mut Harness<'static, App>, s: f64) -> (usize, f64, f64) {
    let t = Instant::now();
    let (mut n, mut worst) = (0, 0f64);
    // Every frame slower than OHL_BENCH_FRAMES ms said with its parts.
    let over: Option<f64> = ohl_core::env::var("OHL_BENCH_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok());
    loop {
        let _ = crate::perf::take();
        let one = Instant::now();
        h.step();
        let ms = one.elapsed().as_secs_f64() * 1e3;
        worst = worst.max(ms);
        n += 1;
        if over.is_some_and(|o| ms > o) {
            let mut parts = crate::perf::take();
            parts.sort_by_key(|p| std::cmp::Reverse(p.1));
            let parts: Vec<String> = parts
                .iter()
                .filter(|p| p.1.as_millis() >= 10)
                .take(20)
                .map(|(n, d, _)| format!("{n} {:.0}", d.as_secs_f64() * 1e3))
                .collect();
            println!(
                "      settling, frame {n}: {ms:.0} ms: {}",
                parts.join(", ")
            );
        }
        let r = h.state_mut().ready().unwrap();
        let left = r.view3d.pending() + r.model.solving.len() + usize::from(r.profile.pending());
        if (left == 0 && n > 3) || t.elapsed().as_secs_f64() > s {
            return (n, t.elapsed().as_secs_f64(), worst);
        }
    }
}

pub(crate) fn camera(target: [f64; 3], distance: f64) -> ohl_render::Camera {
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

/// The route with the longest alignment.
pub(crate) fn longest_route(m: &model::Model) -> String {
    m.alignment_views()
        .iter()
        .max_by_key(|v| v.structures.len())
        .map(|v| v.route.clone())
        .unwrap()
}

/// The structures of the longest alignment, in its order: what is flown
/// along. The middle of the network by its structures.
pub(crate) fn way(m: &model::Model) -> Vec<[f64; 3]> {
    let views = m.alignment_views();
    let length = |p: &[[f64; 3]]| {
        p.windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum::<f64>()
    };
    let scope = m.scope();
    views
        .iter()
        .filter(|v| {
            scope
                .as_ref()
                .is_none_or(|s| v.structures.iter().any(|x| s.structures.contains(x)))
        })
        .map(|v| v.centreline(&m.line))
        .max_by(|a, b| length(a).total_cmp(&length(b)))
        .unwrap_or_default()
}

/// The place `d` m along `way`.
pub(crate) fn along(way: &[[f64; 3]], mut d: f64) -> [f64; 3] {
    for w in way.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if d <= l && l > 0.0 {
            let t = d / l;
            return [0, 1, 2].map(|k| w[0][k] + t * (w[1][k] - w[0][k]));
        }
        d -= l;
    }
    way.last().copied().unwrap_or_default()
}

/// An outline of about `n` bars for `s` (a lattice tower: four legs up to
/// its highest point, panels of rings and diagonals, an arm of four bars
/// out to each attachment point).
pub(crate) fn outline(s: &ohl_line::Structure, n: usize) -> Vec<Vec<[f64; 3]>> {
    let at = s.position;
    let top = s
        .points
        .iter()
        .map(|p| p.position[2])
        .fold(at[2] + 20.0, f64::max);
    let mut out = Vec::new();
    let corner = |k: usize, t: f64| {
        let half = 4.0 - 3.2 * t;
        let (x, y) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k % 4];
        [
            at[0] + half * x,
            at[1] + half * y,
            at[2] + t * (top - at[2]),
        ]
    };
    for p in &s.points {
        let t = ((p.position[2] - at[2]) / (top - at[2])).clamp(0.0, 1.0);
        for k in 0..4 {
            out.push(vec![
                corner(k, (t - 0.05 * (k % 2) as f64).max(0.0)),
                p.position,
            ]);
        }
    }
    // Panels of 12 bars: legs, ring, diagonals.
    let panels = (n.saturating_sub(out.len()) / 12).max(1);
    for j in 0..panels {
        let (a, b) = (j as f64 / panels as f64, (j + 1) as f64 / panels as f64);
        for k in 0..4 {
            out.push(vec![corner(k, a), corner(k, b)]);
            out.push(vec![corner(k, b), corner(k + 1, b)]);
            out.push(vec![corner(k, a), corner(k + 1, b)]);
        }
    }
    out
}

/// See the module.
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_view_benchmark() {
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    as_the_window();
    // A route named: that one worked on and flown along, unless said.
    let ticked = var("OHL_BENCH_ROUTES").unwrap_or_else(|| {
        if var("OHL_BENCH_ROUTE").is_some() {
            "one".into()
        } else {
            "all".into()
        }
    });
    let large = var("OHL_BENCH_VIEW").is_none_or(|v| v == "large");
    let only = var("OHL_BENCH_ONLY");
    let wanted = |name: &str| only.as_ref().is_none_or(|o| name.contains(o.as_str()));
    let shots = var("OHL_BENCH_SHOTS").map(std::path::PathBuf::from);
    println!("load {}", load());
    let t = Instant::now();
    let open = |view: ViewPrefs| {
        model::load(
            Sources {
                file: file.clone().into(),
                point_budget: 0,
                corridor: 60.0,
                view: Some(view),
                // As the window: a large cloud's ground made after the
                // opening, its points read by place.
                ground_later: Some(model::SAMPLED_ABOVE),
                streamed_above: Some(model::SAMPLED_ABOVE),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap()
    };
    let some = |ids: BTreeSet<String>| ViewPrefs {
        work_routes: ids.into_iter().collect(),
        ..ViewPrefs::default()
    };
    let mut m = match ticked.as_str() {
        "one" => {
            let id = var("OHL_BENCH_ROUTE")
                .unwrap_or_else(|| longest_route(&open(some(["none of them".to_owned()].into()))));
            open(some([id].into()))
        }
        "most" => {
            let of = open(some(["none of them".to_owned()].into()));
            open(some(
                of.line
                    .routes
                    .iter()
                    .skip(1)
                    .map(|r| r.id.clone())
                    .collect(),
            ))
        }
        _ => open(ViewPrefs {
            every_route: true,
            ..ViewPrefs::default()
        }),
    };
    let ids: BTreeSet<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    if let Some(n) = var("OHL_BENCH_BARS").and_then(|v| v.parse::<usize>().ok()) {
        for s in &mut m.line.structures {
            s.members = outline(s, n).into();
        }
    }
    println!(
        "{} of {} routes; {} structures, {} sections, {} jumpers; {} cases; opened in {:.1} s",
        if m.work_routes.is_empty() {
            ids.len()
        } else {
            m.work_routes.len()
        },
        ids.len(),
        m.line.structures.len(),
        m.line.sections.len(),
        m.line.jumpers.len(),
        m.cases.len(),
        t.elapsed().as_secs_f64()
    );
    let (size, ppp) = if large {
        (egui::vec2(1500.0, 950.0), 2.0)
    } else {
        (egui::vec2(1600.0, 1000.0), 1.0)
    };
    let state = std::cell::RefCell::new(None);
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(ppp)
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| {
            state.replace(cc.wgpu_render_state.clone());
            App::with_model(m, cc.wgpu_render_state.clone())
        });
    if let Some(km) = var("OHL_BENCH_FAR").and_then(|v| v.parse::<f64>().ok()) {
        let lod = &mut h.state_mut().lod;
        for l in crate::lod::CHUNKED {
            let mut row = lod.row(l);
            row.render_distance = km * 1e3;
            lod.set(l, row).unwrap();
        }
    }
    let device = state.take().expect("a GPU").device.clone();
    if var("OHL_BENCH_PROFILE").is_some_and(|v| v == "closed") {
        h.state_mut().close_tab(Tab::Profile);
        println!("the profile closed");
    }
    crate::perf::enable(true);
    let (n, s, worst) = settle(&mut h, 300.0);
    println!(
        "opened to everything drawn: {n} frames in {s:.2} s, the slowest {worst:.0} ms; memory \
         {:.0} MB",
        memory()
    );
    for (n, d, k) in crate::perf::take() {
        if d.as_millis() >= 20 {
            println!("    {n:<28} {:>8.0} ms in {k}", d.as_secs_f64() * 1e3);
        }
    }
    // What can be clicked made again and again (for a profiler).
    if let Some(n) = var("OHL_BENCH_PICKSETS").and_then(|v| v.parse::<usize>().ok()) {
        let r = h.state_mut().ready().unwrap();
        let snaps = r.snaps.clone();
        for _ in 0..n {
            r.model.kept.pick_set.forget();
            let t = Instant::now();
            let set = crate::selection::pick_set(&r.model, r.case, &snaps);
            println!(
                "what can be clicked made in {:.0} ms: {:?}",
                t.elapsed().as_secs_f64() * 1e3,
                set.counts()
            );
        }
    }
    let (way, whole, mid) = {
        let m = &h.state_mut().ready().unwrap().model;
        let way = way(m);
        let scope = m.scope();
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for s in &m.line.structures {
            if scope
                .as_ref()
                .is_some_and(|x| !x.structures.contains(&s.id))
            {
                continue;
            }
            for k in 0..3 {
                lo[k] = lo[k].min(s.position[k]);
                hi[k] = hi[k].max(s.position[k]);
            }
        }
        let b = ohl_render::Bounds { min: lo, max: hi };
        // Beside the middle of the longest alignment.
        (way, b, 0.0)
    };
    let length: f64 = way
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let centre = along(&way, mid + 0.5 * length);
    println!(
        "the network {:.0} km across; the way flown {:.0} km",
        2e-3 * whole.radius(),
        length * 1e-3
    );
    let shot = |h: &mut Harness<'static, App>, name: &str| {
        if let Some(dir) = &shots {
            std::fs::create_dir_all(dir).unwrap();
            h.step();
            let image = h.render().unwrap();
            image.save(dir.join(format!("{name}.png"))).unwrap();
        }
    };
    let turn = |h: &mut Harness<'static, App>, k: usize| {
        let s = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        let r = h.state_mut().ready().unwrap();
        r.view3d.camera.as_mut().unwrap().orbit(0.004 * s, 0.0);
    };
    h.state_mut().show_tab(Tab::View3d);
    h.step();
    let whole_camera = ohl_render::Camera::fit(&whole);
    for (name, cam) in [
        ("whole", whole_camera),
        ("100km", camera(centre, 100e3)),
        ("30km", camera(centre, 30e3)),
        ("3km", camera(centre, 3e3)),
        ("600m", camera(centre, 600.0)),
    ] {
        let name = format!("3D {name}");
        if !wanted(&name) {
            continue;
        }
        h.state_mut().ready().unwrap().view3d.camera = Some(cam);
        let (n, s, worst) = settle(&mut h, 120.0);
        println!("{name}: settled in {n} frames, {s:.2} s, the slowest {worst:.0} ms");
        shot(&mut h, &name.replace(' ', "-"));
        run(&mut h, &device, &format!("{name}, turning"), 40, turn);
        // Panning: the camera moved sideways by 1 % of its distance a
        // frame, there and back.
        let at = cam.target;
        let d = cam.distance;
        run(&mut h, &device, &format!("{name}, panning"), 40, |h, k| {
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
        });
        h.state_mut().ready().unwrap().view3d.camera = Some(cam);
        // (As a drag does: the pointer over the view.)
        let rect = h.state_mut().ready().unwrap().view3d.rect.unwrap();
        h.hover_at(rect.center());
        run(
            &mut h,
            &device,
            &format!("{name}, turning, the mouse over it"),
            40,
            turn,
        );
        // Turning on, one way (the views back and forth above show what
        // was built already): slowly (0.6° a frame), fast (3°), and by the
        // mouse, its button held and the pointer moving over the view.
        for (how, step) in [("slowly", 0.01), ("fast", 0.05)] {
            run(
                &mut h,
                &device,
                &format!("{name}, turning on {how}"),
                90,
                |h, _| {
                    let r = h.state_mut().ready().unwrap();
                    r.view3d.camera.as_mut().unwrap().orbit(step, 0.0);
                },
            );
        }
        let yaw = h.state_mut().ready().unwrap().view3d.camera.unwrap().yaw;
        let from = rect.center() - egui::vec2(200.0, 0.0);
        h.drag_at(from);
        h.step();
        run(
            &mut h,
            &device,
            &format!("{name}, turning by the mouse"),
            90,
            |h, k| {
                // Back and forth over 400 points, 5 a frame.
                let x = (k as f32 * 5.0) % 800.0;
                let x = if x > 400.0 { 800.0 - x } else { x };
                h.hover_at(from + egui::vec2(x, 0.1 * x));
            },
        );
        h.drop_at(from);
        h.step();
        println!(
            "    turned by the mouse: yaw {:.1}° -> {:.1}°",
            yaw.to_degrees(),
            h.state_mut()
                .ready()
                .unwrap()
                .view3d
                .camera
                .unwrap()
                .yaw
                .to_degrees()
        );
        h.state_mut().ready().unwrap().view3d.camera = Some(cam);
        settle(&mut h, 120.0);
        run(&mut h, &device, &format!("{name}, idle"), 5, |_, _| {});
        // The pointer comes to rest over the view with what can be clicked
        // to be made (as after an edit or another case).
        h.state_mut().ready().unwrap().model.kept.pick_set.forget();
        run(
            &mut h,
            &device,
            &format!("{name}, the pointer comes over it, what can be clicked made"),
            4,
            |h, k| {
                if k == 0 {
                    h.hover_at(rect.center() + egui::vec2(3.0, 2.0));
                }
            },
        );
        // The mouse over the view, its place another each frame.
        run(
            &mut h,
            &device,
            &format!("{name}, mouse moving"),
            20,
            |h, k| {
                let t = k as f32 / 20.0;
                h.hover_at(rect.min + rect.size() * egui::vec2(0.2 + 0.6 * t, 0.4 + 0.2 * t));
            },
        );
        h.hover_at(egui::pos2(1.0, 1.0));
        h.step();
        let r = h.state_mut().ready().unwrap();
        if let Some(set) = r.model.kept.pick_set.peek() {
            println!(
                "    what can be clicked (segments, runs, runs of other cases, poles): {:?}",
                set.counts()
            );
        }
        let held = r.view3d.held_counts();
        println!(
            "    on the graphics card: {} seg {} pts {} tri ({:.0} MB); memory {:.0} MB",
            held[0],
            held[1],
            held[2],
            (held[0] * 32 + held[1] * 20 + held[2] * 48) as f64 / 1e6,
            memory()
        );
    }
    // An object selected: what it draws and lists.
    for (what, sel) in {
        let m = &h.state_mut().ready().unwrap().model;
        let s = m
            .line
            .structures
            .iter()
            .min_by(|a, b| {
                let d = |s: &ohl_line::Structure| {
                    (s.position[0] - centre[0]).hypot(s.position[1] - centre[1])
                };
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        let sec = m
            .line
            .sections
            .iter()
            .find(|x| x.points.iter().any(|p| p.structure == s.id))
            .map(|x| x.id.clone())
            .unwrap_or_default();
        [
            ("a structure", Selection::Structure(s.id.clone())),
            (
                "a span",
                Selection::Span {
                    section: sec,
                    span: 0,
                },
            ),
        ]
    } {
        let name = format!("3D 3km, {what} selected");
        if !wanted(&name) {
            continue;
        }
        let r = h.state_mut().ready().unwrap();
        r.view3d.camera = Some(camera(centre, 3e3));
        settle(&mut h, 120.0);
        run(&mut h, &device, &format!("{name}: the click"), 3, |h, k| {
            if k == 0 {
                let r = h.state_mut().ready().unwrap();
                r.selection = sel.clone();
                r.view3d.dirty.insert(crate::scene::Layer::Selection);
            }
        });
        run(&mut h, &device, &format!("{name}, turning"), 40, turn);
    }
    h.state_mut().ready().unwrap().selection = Selection::None;
    // Flying along the route, and from the whole network to one pylon:
    // no settling between the frames.
    for (d, step) in [(30e3, 600.0), (3e3, 150.0), (600.0, 30.0)] {
        let name = format!("3D flying at {:.1} km", d * 1e-3);
        if !wanted(&name) {
            continue;
        }
        h.state_mut().ready().unwrap().view3d.camera = Some(camera(along(&way, 0.1 * length), d));
        settle(&mut h, 120.0);
        run(&mut h, &device, &name, 150, |h, k| {
            h.state_mut().ready().unwrap().view3d.camera =
                Some(camera(along(&way, 0.1 * length + step * k as f64), d));
        });
    }
    if wanted("3D zoom") {
        let far = whole_camera.distance;
        for (name, from, to) in [
            ("3D zoom in, the whole network to 80 m", far, 80.0),
            ("3D zoom out, 80 m to the whole network", 80.0, far),
        ] {
            run(&mut h, &device, name, 150, |h, k| {
                let t = k as f64 / 149.0;
                let d: f64 = from * (to / from).powf(t);
                h.state_mut().ready().unwrap().view3d.camera = Some(camera(centre, d));
            });
        }
    }
    // The plan.
    h.state_mut().show_tab(Tab::Plan);
    h.state_mut().ready().unwrap().plan.refit();
    h.step();
    h.step();
    let (plan_rect, whole_scale, whole_centre) = {
        let p = &h.state_mut().ready().unwrap().plan;
        (p.drawn.unwrap(), p.scale(), p.centre().unwrap())
    };
    let wide = f64::from(plan_rect.width());
    for (name, c, scale) in [
        ("whole", whole_centre, whole_scale),
        ("100km", [centre[0], centre[1]], wide / 100e3),
        ("30km", [centre[0], centre[1]], wide / 30e3),
        ("3km", [centre[0], centre[1]], wide / 3e3),
        ("400m", [centre[0], centre[1]], wide / 400.0),
    ] {
        let name = format!("plan {name}");
        if !wanted(&name) {
            continue;
        }
        h.state_mut().ready().unwrap().plan.set_view(c, scale);
        h.step();
        h.step();
        shot(&mut h, &name.replace(' ', "-"));
        h.hover_at(plan_rect.center());
        run(&mut h, &device, &format!("{name}, panning"), 30, |h, k| {
            let s = if k.is_multiple_of(2) { 3.0 } else { -3.0 };
            h.state_mut()
                .ready()
                .unwrap()
                .plan
                .set_view([c[0] + s / scale, c[1]], scale);
        });
        run(&mut h, &device, &format!("{name}, idle"), 5, |_, _| {});
        run(
            &mut h,
            &device,
            &format!("{name}, mouse moving"),
            20,
            |h, k| {
                let t = k as f32 / 20.0;
                h.hover_at(
                    plan_rect.min + plan_rect.size() * egui::vec2(0.2 + 0.6 * t, 0.4 + 0.2 * t),
                );
            },
        );
        h.hover_at(egui::pos2(1.0, 1.0));
        h.step();
    }
    if wanted("plan zoom") {
        run(
            &mut h,
            &device,
            "plan zoom in, the whole network to 60 m",
            120,
            |h, k| {
                let t = k as f64 / 119.0;
                let s = whole_scale * (wide / 60.0 / whole_scale).powf(t);
                h.state_mut()
                    .ready()
                    .unwrap()
                    .plan
                    .set_view([centre[0], centre[1]], s);
            },
        );
    }
    h.state_mut().show_tab(Tab::View3d);
    h.state_mut().ready().unwrap().view3d.camera = Some(whole_camera);
    settle(&mut h, 120.0);
    if wanted("Working on") {
        working_on(&mut h, &device, &ids);
    }
    println!("memory {:.0} MB; load {}", memory(), load());
}

/// The window Working on…: opened, a tick, All, the search, its frames,
/// Apply.
fn working_on(
    h: &mut Harness<'static, App>,
    device: &eframe::wgpu::Device,
    ids: &std::collections::BTreeSet<String>,
) {
    use egui_kittest::kittest::Queryable;
    run(h, device, "Working on: opened", 5, |h, k| {
        if k == 0 {
            h.state_mut().ready().unwrap().open_working_on();
        }
    });
    run(h, device, "Working on: open, nothing done", 10, |_, _| {});
    let place = |h: &Harness<'static, App>, label: &str| {
        let area = egui::AreaState::load(&h.ctx, egui::Id::new(crate::working_on::ID))
            .unwrap()
            .rect();
        h.query_all(egui_kittest::kittest::By::new().predicate(move |n| {
            let l = n.label().or_else(|| n.value());
            l.is_some_and(|l| l == label || l.ends_with(&format!(" ({label})")))
        }))
        .map(|n| n.rect())
        .find(|r| area.contains_rect(*r))
        .map(|r| r.left_center() + egui::vec2(12.0, 0.0))
    };
    let click = |h: &mut Harness<'static, App>, name: &str, label: &str| {
        let Some(at) = place(h, label) else {
            println!("{name}: {label:?} not found");
            return;
        };
        run(h, device, name, 6, |h, k| match k {
            0 => h.hover_at(at),
            1 => h.drag_at(at),
            2 => h.drop_at(at),
            _ => {}
        });
    };
    // The first row in the window.
    let first = ids
        .iter()
        .find(|id| place(h, id).is_some())
        .cloned()
        .unwrap_or_default();
    click(h, "Working on: one tick", &first);
    click(h, "Working on: None", "None");
    click(h, "Working on: All", "All");
    if let Some(at) = place(h, "search").or_else(|| place(h, "name, id or kV")) {
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(2);
    }
    run(h, device, "Working on: typing in the search", 12, |h, k| {
        if k % 2 == 0 {
            h.event(egui::Event::Text(
                ["2", "2", "0", "a", "b", "c"][k / 2].into(),
            ));
        }
    });
    let w = h.state_mut().ready().unwrap().working_on.as_mut().unwrap();
    println!("    searched for {:?}", w.search);
    w.search.clear();
    h.run_steps(2);
    // Apply, from one route to every route, then to one.
    let every = h.state_mut().ready().unwrap().model.work_routes.is_empty();
    for (name, routes) in [
        ("Apply: one route", [first.clone()].into()),
        ("Apply: every route", ids.clone()),
        (
            "Apply: half the routes",
            ids.iter().step_by(2).cloned().collect(),
        ),
        ("Apply: every route again", ids.clone()),
    ] {
        let r = h.state_mut().ready().unwrap();
        if r.working_on.is_none() {
            r.open_working_on();
        }
        h.run_steps(3);
        let w = h.state_mut().ready().unwrap().working_on.as_mut().unwrap();
        let branch = w.branch.clone();
        w.ticks.insert(branch, routes);
        h.run_steps(2);
        let t = Instant::now();
        run(h, device, &format!("Working on, {name}"), 6, |h, k| {
            if k == 0 {
                h.key_press(egui::Key::Enter);
            }
        });
        // (On a large line Apply waits for the part of the line the routes
        // need, made off the window's thread: its frames until then.)
        let preparing = |h: &mut Harness<'static, App>| {
            h.state_mut()
                .ready()
                .unwrap()
                .working_on
                .as_ref()
                .is_some_and(crate::working_on::WorkingOn::preparing)
        };
        if preparing(h) {
            let (mut n, mut worst, waiting) = (0, 0f64, Instant::now());
            while preparing(h) && waiting.elapsed().as_secs() < 60 {
                let _ = crate::perf::take();
                let one = Instant::now();
                h.step();
                worst = worst.max(one.elapsed().as_secs_f64() * 1e3);
                n += 1;
            }
            println!(
                "    {name}: the part prepared in {:.2} s ({n} frames, the slowest {worst:.0} ms)",
                waiting.elapsed().as_secs_f64()
            );
            run(
                h,
                device,
                &format!("Working on, {name}, applied"),
                6,
                |_, _| {},
            );
        }
        let (n, _, worst) = settle(h, 300.0);
        println!(
            "    {name}: all drawn after {:.2} s ({n} frames more, the slowest {worst:.0} ms)",
            t.elapsed().as_secs_f64()
        );
    }
    let _ = every;
}

/// Working on one route of a country's network (its other routes drawn
/// faded): opening, another weather case, a structure moved (a step of
/// the drag, the edit), a section changed, undone, committed, the wire
/// clearances of the route; for each the time to the first frame that
/// shows it, until everything is drawn, and the slowest frame meanwhile;
/// and the view turned while the cases are solved. The file is edited: a
/// copy. The routes: `OHL_BENCH_ROUTES`.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl OHL_BENCH_ROUTES=one cargo test --profile bench-fast -p ohl-app country_work_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE (a copy: it is edited)"]
fn country_work_benchmark() {
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    as_the_window();
    let one = var("OHL_BENCH_ROUTES").is_none_or(|v| v == "one");
    let source = |view: ViewPrefs| Sources {
        file: file.clone().into(),
        point_budget: 0,
        corridor: 60.0,
        view: Some(view),
        // As the window: a large line solved for the view (2026-12-22);
        // OHL_BENCH_WHOLE: every section worked on, as before.
        first_routes: var("OHL_BENCH_WHOLE").is_none(),
        ..Sources::default()
    };
    println!("load {}", load());
    let route = var("OHL_BENCH_ROUTE").unwrap_or_else(|| {
        let project = model::load(
            source(ViewPrefs {
                work_routes: ["none of them".to_owned()].into(),
                ..ViewPrefs::default()
            }),
            &|_| {},
        )
        .unwrap();
        longest_route(&project)
    });
    println!("route {route}");
    let t = Instant::now();
    let steps = std::cell::RefCell::new((Instant::now(), String::new()));
    let m = model::load(
        source(ViewPrefs {
            work_routes: if one {
                [route].into()
            } else {
                Default::default()
            },
            every_route: !one,
            ..ViewPrefs::default()
        }),
        &|s| {
            let (at, what) = steps.replace((Instant::now(), s.to_owned()));
            if at.elapsed().as_millis() > 50 {
                println!("    opening, {what}: {:.2} s", at.elapsed().as_secs_f64());
            }
        },
    )
    .unwrap();
    println!(
        "opened in {:.2} s; {} cases, {} sections of {} calculated",
        t.elapsed().as_secs_f64(),
        m.cases.len(),
        m.worked_part()
            .map_or(m.line.sections.len(), |p| p.sections.len()),
        m.line.sections.len()
    );
    let state = std::cell::RefCell::new(None);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .with_pixels_per_point(2.0)
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| {
            state.replace(cc.wgpu_render_state.clone());
            App::with_model(m, cc.wgpu_render_state.clone())
        });
    let device = state.take().expect("a GPU").device.clone();
    crate::perf::enable(true);
    // What `f` takes, the frame after it, and the frames until all is
    // drawn and solved.
    let timed = |h: &mut Harness<'static, App>,
                 name: &str,
                 f: &mut dyn FnMut(&mut Harness<'static, App>)| {
        let _ = crate::perf::take();
        let t = Instant::now();
        f(h);
        let done = t.elapsed().as_secs_f64() * 1e3;
        h.step();
        let shown = t.elapsed().as_secs_f64() * 1e3;
        let phases = crate::perf::take();
        let (n, _, worst) = settle(h, 300.0);
        println!(
            "{name}: itself {done:.0} ms, its first frame after {shown:.0} ms, settled after \
             {:.0} ms ({n} frames more, the slowest {worst:.0} ms)",
            t.elapsed().as_secs_f64() * 1e3
        );
        let slow: Vec<String> = phases
            .into_iter()
            .chain(crate::perf::take())
            .filter(|p| p.1.as_millis() >= 4)
            .map(|(n, d, k)| format!("{n} {:.0} ms in {k}", d.as_secs_f64() * 1e3))
            .collect();
        if !slow.is_empty() {
            println!("    {}", slow.join("; "));
        }
    };
    timed(&mut h, "the first frames", &mut |_| {});
    h.state_mut().show_tab(Tab::View3d);
    let (tower, section, position) = {
        let m = &h.state_mut().ready().unwrap().model;
        let w = way(m);
        let at = along(
            &w,
            0.4 * w
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum::<f64>(),
        );
        let scope = m.scope();
        let s = m
            .line
            .structures
            .iter()
            .filter(|s| scope.as_ref().is_none_or(|x| x.structures.contains(&s.id)))
            .min_by(|a, b| {
                let d =
                    |s: &ohl_line::Structure| (s.position[0] - at[0]).hypot(s.position[1] - at[1]);
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        let sec = m
            .line
            .sections
            .iter()
            .filter(|x| scope.as_ref().is_none_or(|s| s.sections.contains(&x.id)))
            .find(|x| x.points.iter().any(|p| p.structure == s.id))
            .unwrap()
            .clone();
        (s.id.clone(), sec, s.position)
    };
    h.state_mut().ready().unwrap().view3d.camera = Some(camera(position, 1.5e3));
    timed(&mut h, "the camera at the structure", &mut |_| {});
    let cases = h.state_mut().ready().unwrap().model.cases.len();
    for k in (1..cases.min(4)).chain([0]) {
        timed(&mut h, &format!("weather case {k} shown"), &mut |h| {
            h.state_mut().ready().unwrap().set_case(k);
        });
    }
    let act = |h: &mut Harness<'static, App>, a: crate::edit::Action| {
        let r = h.state_mut().ready().unwrap();
        r.perform(a);
        if let Some((s, true)) = &r.status {
            println!("    refused: {s}");
        }
    };
    let split = |h: &mut Harness<'static, App>| {
        let e = h.state_mut().ready().unwrap().model.last_edit.clone();
        println!("    {e:?}");
    };
    for k in 0..4 {
        timed(&mut h, "a step of dragging the structure", &mut |h| {
            act(
                h,
                crate::edit::Action::PreviewMove {
                    id: tower.clone(),
                    position: [position[0] + 0.5 * f64::from(k), position[1], position[2]],
                },
            );
        });
    }
    timed(&mut h, "the drag given up", &mut |h| {
        act(h, crate::edit::Action::CancelPreview { id: tower.clone() });
    });
    for k in 1..4 {
        timed(&mut h, "the structure moved", &mut |h| {
            act(
                h,
                crate::edit::Action::Move {
                    id: tower.clone(),
                    position: [position[0] + f64::from(k), position[1], position[2]],
                },
            );
        });
        split(&mut h);
    }
    for k in 1..3 {
        let stringing = match &section.stringing {
            ohl_line::Stringing::Tension {
                horizontal_tension,
                temperature,
                condition,
            } => ohl_line::Stringing::Tension {
                condition: *condition,
                horizontal_tension: horizontal_tension + 10.0 * f64::from(k),
                temperature: *temperature,
            },
            other => other.clone(),
        };
        timed(&mut h, "the section's tension changed", &mut |h| {
            act(
                h,
                crate::edit::Action::Command {
                    what: "tension".into(),
                    command: ohl_session::Command::SetStringing {
                        section: section.id.clone(),
                        stringing: stringing.clone(),
                    },
                },
            );
        });
        split(&mut h);
    }
    timed(&mut h, "undone", &mut |h| act(h, crate::edit::Action::Undo));
    split(&mut h);
    // The first commit writes every object of the line, the next what
    // changed since.
    for name in ["the first commit", "the next commit"] {
        timed(&mut h, name, &mut |h| {
            h.state_mut().ready().unwrap().project_op(
                "committed",
                ohl_server::Op::Commit {
                    message: "a structure moved".into(),
                },
            );
        });
        split(&mut h);
        act(
            &mut h,
            crate::edit::Action::Move {
                id: tower.clone(),
                position: [position[0] + 1.0, position[1], position[2]],
            },
        );
        settle(&mut h, 300.0);
    }
    // The view turned while the cases shown are solved.
    let moving = |h: &mut Harness<'static, App>, name: &str| {
        run(h, &device, name, 60, |h, k| {
            let s = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
            let r = h.state_mut().ready().unwrap();
            r.view3d.camera.as_mut().unwrap().orbit(0.004 * s, 0.0);
        });
    };
    for c in &mut h.state_mut().ready().unwrap().model.cases {
        c.ready = false;
        c.covers = None;
    }
    h.state_mut()
        .ready()
        .unwrap()
        .show_cases((0..cases).collect());
    moving(&mut h, "3D turned while every case is solved");
    settle(&mut h, 600.0);
    // The wire clearances of the routes worked on, one rule.
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"phase to phase\"\ntarget = \"same_line\"\nradial = \"3 m\"\n",
    )
    .unwrap()
    .rules;
    let m = &h.state_mut().ready().unwrap().model;
    let t = Instant::now();
    let case = m.cases[0].case.clone();
    let sections = m.scope().map_or_else(Vec::new, |s| {
        m.line
            .sections
            .iter()
            .filter(|x| s.sections.contains(&x.id))
            .map(|x| x.id.clone())
            .collect()
    });
    let input = crate::clearance::Input {
        solved: None,
        sections,
        worked: crate::clearance::Worked::of(m, &|_| true),
        ..crate::clearance::Input::one_case(m, &case, Vec::new(), Vec::new(), rules)
    };
    let made = t.elapsed();
    if one {
        let rep = crate::clearance::run(&input).expect("clearances");
        println!(
            "clearances, one rule, one case: input {:.0} ms, run {:.2} s, {} findings",
            made.as_secs_f64() * 1e3,
            (t.elapsed() - made).as_secs_f64(),
            rep.findings.len()
        );
    }
    println!("memory {:.0} MB; load {}", memory(), load());
}

/// The frames of a generated country of 12 000 pylons with one route
/// worked on stay within a budget while the camera or the plan moves and
/// while nothing happens, whole and near: the median frame under 50 ms on
/// a shared machine (16 ms is the aim, measured by the benchmark above on a
/// quiet one), and no closed window, tile or wire drawn again for nothing.
/// Minutes in a debug build, so ignored; run it after a change of the
/// views:
///
/// ```bash
/// cargo test --profile bench-fast -p ohl-app a_countrys_frames_stay_within_budget -- --ignored --nocapture
/// ```
#[test]
#[ignore = "generates and opens a country of 12 000 pylons: run optimised, with --ignored"]
fn a_countrys_frames_stay_within_budget() {
    if !crate::bench::gpu() {
        return;
    }
    as_the_window();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-country-budget-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("country.ohl");
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 12_000,
        ..Default::default()
    })
    .unwrap();
    ohl_synth::project::write_project(&country, &file, "tester").unwrap();
    let m = model::load(
        Sources {
            file,
            library: Some(
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
            ),
            point_budget: 0,
            corridor: 60.0,
            view: Some(ViewPrefs {
                work_routes: [country.line.routes[0].id.clone()].into(),
                ..ViewPrefs::default()
            }),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    let state = std::cell::RefCell::new(None);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .with_pixels_per_point(2.0)
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| {
            state.replace(cc.wgpu_render_state.clone());
            App::with_model(m, cc.wgpu_render_state.clone())
        });
    let device = state.take().expect("a GPU").device.clone();
    let centre = {
        let m = &h.state_mut().ready().unwrap().model;
        m.line.structures[m.line.structures.len() / 2].position
    };
    let mut late = Vec::new();
    let mut check = |r: Run| {
        let ms = median(r.frames.iter().map(Frame::total));
        if ms > 50.0 {
            late.push(format!("{}: {ms:.0} ms", r.name));
        }
    };
    h.state_mut().show_tab(Tab::View3d);
    for distance in [300e3, 30e3, 3e3] {
        h.state_mut().ready().unwrap().view3d.camera = Some(camera(centre, distance));
        settle(&mut h, 120.0);
        for (what, by) in [("turning", 0.004), ("idle", 0.0)] {
            check(run(
                &mut h,
                &device,
                &format!("3D {:.0} km, {what}", distance * 1e-3),
                20,
                |h, _| {
                    let r = h.state_mut().ready().unwrap();
                    r.view3d.camera.as_mut().unwrap().orbit(by, 0.0);
                },
            ));
        }
    }
    h.state_mut().show_tab(Tab::Plan);
    for scale in [0.003, 0.05, 1.0] {
        let place = |h: &mut Harness<'static, App>, k: f64| {
            let r = h.state_mut().ready().unwrap();
            r.plan
                .set_view([centre[0] + 5.0 * k / scale, centre[1]], scale);
        };
        place(&mut h, 0.0);
        settle(&mut h, 120.0);
        check(run(
            &mut h,
            &device,
            &format!("plan {scale} px/m, panning"),
            20,
            |h, k| place(h, k as f64),
        ));
    }
    assert!(late.is_empty(), "late frames: {late:?}");
}

/// Opening a project: each step of it, the first picture, until everything
/// is drawn, the memory; and the next start's opening. The points shown as
/// the app asks for them (`OHL_BENCH_POINTS`), the routes ticked one or
/// all.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl OHL_BENCH_ROUTE=ID cargo test --profile bench-fast -p ohl-app country_opening_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_opening_benchmark() {
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    as_the_window();
    // Grounds kept as the window keeps them, where a folder is named.
    if var(ohl_io::ground_file::VARIABLE).is_some() {
        ohl_io::ground_file::begin(None);
    }
    // As the window: a large cloud's ground made after the opening.
    let ground_later =
        (var("OHL_BENCH_GROUND").as_deref() != Some("first")).then_some(model::SAMPLED_ABOVE);
    // As the window: a large cloud's points read by place
    // (`OHL_BENCH_STREAM=no`: a sample of the whole cloud read at the
    // opening, as before 2026-12-18).
    let streamed_above =
        (var("OHL_BENCH_STREAM").as_deref() != Some("no")).then_some(model::SAMPLED_ABOVE);
    let every = var("OHL_BENCH_ROUTES").is_some_and(|v| v == "all");
    let budget = var("OHL_BENCH_POINTS")
        .and_then(|p| p.parse().ok())
        .unwrap_or(2_000_000);
    for start in ["first opening", "opened again"] {
        println!("{start}; load {}", load());
        let t = Instant::now();
        let steps = std::cell::RefCell::new((Instant::now(), "the file".to_owned()));
        let m = model::load(
            Sources {
                file: file.clone().into(),
                point_budget: budget,
                corridor: 60.0,
                ground_later,
                streamed_above,
                view: Some(ViewPrefs {
                    work_routes: var("OHL_BENCH_ROUTE").into_iter().collect(),
                    every_route: every,
                    ..ViewPrefs::default()
                }),
                ..Sources::default()
            },
            &|s| {
                let at = steps.replace((Instant::now(), s.to_owned())).0;
                println!("    {:>7.2} s until: {s}", at.elapsed().as_secs_f64());
            },
        )
        .unwrap();
        let left = steps.borrow().0.elapsed().as_secs_f64();
        println!("    {left:>7.2} s after it");
        println!(
            "  the model after {:.2} s, memory {:.0} MB",
            t.elapsed().as_secs_f64(),
            memory()
        );
        let mut h = Harness::builder()
            .with_size(egui::vec2(1500.0, 950.0))
            .with_pixels_per_point(2.0)
            // (One frame: more are drawn while anything moves.)
            .with_max_steps(1)
            .wgpu()
            .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
        println!(
            "  the first picture after {:.2} s",
            t.elapsed().as_secs_f64()
        );
        let (n, _, worst) = settle(&mut h, 300.0);
        println!(
            "  everything drawn after {:.2} s ({n} frames, the slowest {worst:.0} ms), memory \
             {:.0} MB",
            t.elapsed().as_secs_f64(),
            memory()
        );
        // The LiDAR points near the route worked on: the 3D view 600 m
        // from the middle of its longest alignment, until every node it
        // asks for is drawn.
        if h.state_mut()
            .ready()
            .is_some_and(|r| r.model.cloud.is_some())
        {
            h.state_mut().show_tab(Tab::View3d);
            let at = {
                let w = way(&h.state_mut().ready().unwrap().model);
                w.get(w.len() / 2).copied()
            };
            if let Some(at) = at {
                h.state_mut().ready().unwrap().view3d.camera = Some(camera(at, 600.0));
                let (n, _, worst) = settle(&mut h, 300.0);
                let s = h.state_mut().ready().unwrap().view3d.stream_stats();
                println!(
                    "  the points 600 m from the route drawn after {:.2} s ({n} frames, the \
                     slowest {worst:.0} ms), memory {:.0} MB: {s:?}",
                    t.elapsed().as_secs_f64(),
                    memory()
                );
            }
        }
        // The ground of the points arriving: how long after the opening,
        // and the longest frame meanwhile (the one that takes it).
        let (mut frames, mut worst) = (0, 0.0f64);
        crate::perf::enable(true);
        let mut phases = Vec::new();
        while h
            .state_mut()
            .ready()
            .is_some_and(|r| r.model.ground_wait == Some(model::GroundWait::Making))
            && t.elapsed().as_secs() < 1_200
        {
            let _ = crate::perf::take();
            let at = Instant::now();
            h.step();
            let ms = at.elapsed().as_secs_f64() * 1e3;
            if ms > worst {
                worst = ms;
                phases = crate::perf::take();
            }
            frames += 1;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let said = |phases: &mut Vec<(&str, std::time::Duration, u32)>| {
            phases.sort_by_key(|p| std::cmp::Reverse(p.1));
            phases
                .iter()
                .filter(|p| p.1.as_millis() >= 10)
                .take(30)
                .map(|(n, d, _)| format!("{n} {:.0}", d.as_secs_f64() * 1e3))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if frames > 0 {
            println!(
                "  the ground there after {:.2} s ({frames} frames, the slowest {worst:.0} ms: {})",
                t.elapsed().as_secs_f64(),
                said(&mut phases)
            );
            let (n, _, worst) = settle(&mut h, 300.0);
            println!(
                "  drawn after {:.2} s ({n} frames, the slowest {worst:.0} ms), memory {:.0} MB",
                t.elapsed().as_secs_f64(),
                memory()
            );
        } else {
            println!(
                "  the ground there by {:.2} s (there before the points near the route were drawn)",
                t.elapsed().as_secs_f64()
            );
        }
        let pieces = |h: &mut Harness<'_, App>| {
            let r = h.state_mut().ready().unwrap();
            r.model
                .ground
                .as_ref()
                .map(|g| (g.pieces().len(), g.num_parts()))
        };
        println!("  pieces of the ground there: {:?}", pieces(&mut h));
        // Other routes worked on: how long what needs the ground waits.
        if let Some(then) = var("OHL_BENCH_THEN") {
            let routes = then_routes(&h.state_mut().ready().unwrap().model, &then);
            let at = Instant::now();
            // (The profile shows the first of them, as Apply in Versions ›
            // Working on… does.)
            let r = h.state_mut().ready().unwrap();
            r.profile.show = routes
                .first()
                .map(|id| crate::profile::Show::Route(id.clone()));
            r.model.set_work_routes(routes);
            let mut worst = 0.0f64;
            // Every frame slower than OHL_BENCH_FRAMES ms said with its
            // parts; the frames counted until the ground is there and
            // everything is drawn and solved.
            let over: Option<f64> = var("OHL_BENCH_FRAMES").and_then(|v| v.parse().ok());
            let mut n = 0;
            // Each part at its slowest over these frames, and the frames
            // over 100 ms.
            let mut slowest: std::collections::HashMap<&str, f64> = Default::default();
            let mut over_100 = 0;
            crate::off_thread::SLOWEST_START_US.store(0, std::sync::atomic::Ordering::Relaxed);
            loop {
                let _ = crate::perf::take();
                let step = Instant::now();
                h.step();
                n += 1;
                let ms = step.elapsed().as_secs_f64() * 1e3;
                let parts = crate::perf::take();
                over_100 += usize::from(ms > 100.0);
                for (name, d, _) in &parts {
                    let p = slowest.entry(name).or_default();
                    *p = p.max(d.as_secs_f64() * 1e3);
                }
                if over.is_some_and(|o| ms > o) {
                    println!(
                        "    frame {n} at {:.2} s: {ms:.0} ms: {}",
                        at.elapsed().as_secs_f64(),
                        said(&mut parts.clone())
                    );
                }
                if ms > worst {
                    worst = ms;
                    phases = parts;
                }
                let r = h.state_mut().ready().unwrap();
                let settled =
                    r.view3d.pending() + r.model.solving.len() == 0 && !r.profile.pending();
                if (r.model.ground_waits().is_none() && (over.is_none() || settled))
                    || at.elapsed().as_secs() > 1_200
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            println!(
                "  routes {then}: the ground there after {:.2} s (the slowest frame {worst:.0} \
                 ms: {}), pieces {:?}, memory {:.0} MB",
                at.elapsed().as_secs_f64(),
                said(&mut phases),
                pieces(&mut h),
                memory()
            );
            let mut slowest: Vec<(&str, f64)> = slowest.into_iter().collect();
            slowest.sort_by(|a, b| b.1.total_cmp(&a.1));
            println!(
                "    {n} frames, {over_100} over 100 ms; a thread made by the launcher in at most \
                 {:.1} ms; the parts at their slowest: {}",
                crate::off_thread::SLOWEST_START_US.load(std::sync::atomic::Ordering::Relaxed)
                    as f64
                    / 1e3,
                slowest
                    .iter()
                    .filter(|p| p.1 >= 10.0)
                    .take(40)
                    .map(|(n, ms)| format!("{n} {ms:.0}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
}

/// The bytes the program's allocator holds (all its zones), as macOS's
/// `heap` counts them, and its largest block sizes; none where it cannot
/// be asked.
fn malloc_held() -> Option<(f64, String)> {
    let out = std::process::Command::new("heap")
        .args(["-q", &std::process::id().to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let sizes = text
        .lines()
        .find(|l| l.contains("nodes malloced - Sizes:"))
        .map(|l| {
            let s = l.split("Sizes:").nth(1).unwrap_or("").trim();
            s.split_whitespace().take(12).collect::<Vec<_>>().join(" ")
        })
        .unwrap_or_default();
    let bytes = text
        .lines()
        .find(|l| l.starts_with("All zones:") && l.contains("bytes)"))
        .and_then(|l| l.split('(').nth(1))
        .and_then(|l| l.split_whitespace().next())
        .and_then(|b| b.parse::<f64>().ok())?;
    Some((bytes / 1e6, sizes))
}

/// The regions of the program's memory as macOS's `vmmap -summary` sums
/// them (resident and dirty, MB), the largest.
fn regions() -> String {
    let Ok(out) = std::process::Command::new("vmmap")
        .args(["-summary", &std::process::id().to_string()])
        .output()
    else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let keep = [
        "MALLOC",
        "IOAccelerator",
        "IOSurface",
        "mapped file",
        "VM_ALLOCATE",
        "Stack",
        "__DATA",
        "TOTAL",
        "Physical footprint",
    ];
    text.lines()
        .filter(|l| keep.iter().any(|k| l.trim_start().starts_with(k)))
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The routes `then` names (OHL_BENCH_THEN, by commas), or with `far` the
/// route farthest from those worked on (by the middle of their
/// structures) among those with half to twice as many structures: the
/// ground of another part of the country.
fn then_routes(m: &crate::model::Model, then: &str) -> BTreeSet<String> {
    if then != "far" {
        return then.split(',').map(str::to_owned).collect();
    }
    let of = m.routes_of();
    let mut middle: BTreeMap<&str, ([f64; 2], usize)> = BTreeMap::new();
    for st in m.line.structures.iter() {
        for r in of.structures.get(&st.id).into_iter().flatten() {
            let e = middle.entry(r.as_str()).or_insert(([0.0; 2], 0));
            e.0 = [e.0[0] + st.position[0], e.0[1] + st.position[1]];
            e.1 += 1;
        }
    }
    let at = |r: &str| {
        middle
            .get(r)
            .map(|(p, n)| ([p[0] / *n as f64, p[1] / *n as f64], *n))
    };
    let now: Vec<String> = m.work_routes.iter().cloned().collect();
    let Some((here, n)) = now.first().and_then(|r| at(r)) else {
        return BTreeSet::new();
    };
    let far = middle
        .keys()
        .filter_map(|r| Some((*r, at(r)?)))
        .filter(|(r, (_, k))| !now.iter().any(|x| x == r) && *k * 2 >= n && *k <= 2 * n)
        .max_by(|a, b| {
            let d = |p: [f64; 2]| (p[0] - here[0]).hypot(p[1] - here[1]);
            d(a.1.0).total_cmp(&d(b.1.0))
        });
    match far {
        Some((r, (p, k))) => {
            println!(
                "  the route far away: {r}, {k} structures (those worked on: {n}), {:.0} km away",
                (p[0] - here[0]).hypot(p[1] - here[1]) / 1000.0
            );
            BTreeSet::from([r.to_owned()])
        }
        None => BTreeSet::new(),
    }
}

/// Memory at rest after a country is opened as the opening benchmark opens
/// it (`OHL_BENCH_FILE`, `OHL_BENCH_ROUTE`, the ground kept where
/// `OHL_GROUND_FOLDER` names a folder), then with other routes worked on
/// (`OHL_BENCH_THEN`: `far`, the routes far away) and back to the first
/// ones (`OHL_BENCH_BACK`, the time until their ground is there again):
/// its regions, the allocator's
/// bytes, then what each part of the program holds, let go one after
/// another (the allocator's bytes and the resident memory before and
/// after).
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl OHL_BENCH_ROUTE=ID cargo test --profile bench-fast -p ohl-app country_memory_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_memory_benchmark() {
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    as_the_window();
    if var(ohl_io::ground_file::VARIABLE).is_some() {
        ohl_io::ground_file::begin(None);
    }
    println!("load {}", load());
    let m = model::load(
        Sources {
            file: file.into(),
            point_budget: 2_000_000,
            corridor: 60.0,
            ground_later: Some(model::SAMPLED_ABOVE),
            streamed_above: Some(model::SAMPLED_ABOVE),
            view: Some(ViewPrefs {
                work_routes: var("OHL_BENCH_ROUTE").into_iter().collect(),
                ..ViewPrefs::default()
            }),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    println!("the model: memory {:.0} MB", memory());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .with_pixels_per_point(2.0)
        .with_max_steps(1)
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    settle(&mut h, 300.0);
    let waited = Instant::now();
    while h
        .state_mut()
        .ready()
        .is_some_and(|r| r.model.ground_waits().is_some())
        && waited.elapsed().as_secs() < 600
    {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    settle(&mut h, 120.0);
    // At rest: a few seconds without frames, the threads' work freed.
    std::thread::sleep(std::time::Duration::from_secs(5));
    println!("at rest: resident {:.0} MB; load {}", memory(), load());
    println!(
        "  the structures' bodies made: {:?}",
        h.state_mut().ready().unwrap().model.bodies.made_count()
    );
    // Other routes worked on (OHL_BENCH_THEN), their ground made, at rest
    // again.
    if let Some(then) = var("OHL_BENCH_THEN") {
        if let Some((held, _)) = malloc_held() {
            println!("  the allocator holds {held:.0} MB");
        }
        let pieces = |h: &mut Harness<'static, App>| {
            let r = h.state_mut().ready().unwrap();
            r.model
                .ground
                .as_ref()
                .map(|g| (g.pieces().len(), g.num_parts()))
        };
        println!("  pieces of the ground there: {:?}", pieces(&mut h));
        let first: BTreeSet<String> = h
            .state_mut()
            .ready()
            .unwrap()
            .model
            .working_on()
            .cloned()
            .unwrap_or_default();
        let routes = then_routes(&h.state_mut().ready().unwrap().model, &then);
        // The routes worked on switched, until their ground is there and
        // the view at rest.
        let switch = |h: &mut Harness<'static, App>, routes: BTreeSet<String>, what: &str| {
            // (The profile shows the first of them, as Apply in Versions ›
            // Working on… does.)
            let r = h.state_mut().ready().unwrap();
            r.profile.show = routes
                .first()
                .map(|id| crate::profile::Show::Route(id.clone()));
            r.model.set_work_routes(routes);
            let waited = Instant::now();
            let mut seen = pieces(h);
            let mut most = seen.map_or(0, |p| p.0);
            let mut ground_at = None;
            loop {
                h.step();
                // (Each change of the pieces there said: made for the
                // routes, let go, asked about.)
                let now = pieces(h);
                if now != seen {
                    println!(
                        "  {:.2} s: pieces there {:?}",
                        waited.elapsed().as_secs_f64(),
                        now
                    );
                    seen = now;
                    most = most.max(now.map_or(0, |p| p.0));
                }
                let r = h.state_mut().ready().unwrap();
                if ground_at.is_none() && r.model.ground_waits().is_none() {
                    ground_at = Some(waited.elapsed().as_secs_f64());
                }
                let settled =
                    r.view3d.pending() + r.model.solving.len() == 0 && !r.profile.pending();
                if (ground_at.is_some() && settled) || waited.elapsed().as_secs() > 600 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            settle(h, 120.0);
            std::thread::sleep(std::time::Duration::from_secs(5));
            println!(
                "routes {what} worked on: their ground there after {:.2} s, at rest after {:.1} \
                 s: resident {:.0} MB; pieces of the ground there: {:?}, at most {most}; load {}",
                ground_at.unwrap_or(f64::NAN),
                waited.elapsed().as_secs_f64(),
                memory(),
                pieces(h),
                load()
            );
            if let Some((held, _)) = malloc_held() {
                println!("  the allocator holds {held:.0} MB");
            }
        };
        switch(&mut h, routes, &then);
        // And back (OHL_BENCH_BACK): the ground near the first ones again.
        if var("OHL_BENCH_BACK").is_some() && !first.is_empty() {
            switch(&mut h, first, "of the opening");
        }
    }
    println!("{}", regions());
    let Some((mut held, sizes)) = malloc_held() else {
        println!("the allocator's bytes: heap not available");
        return;
    };
    println!("the allocator holds {held:.0} MB; the most common sizes: {sizes}");
    {
        let m = &h.state_mut().ready().unwrap().model;
        let (made, lean) = m.bodies.made_count();
        println!(
            "the structures' bodies with their solids made since the opening: {made} of {lean}"
        );
        let (mut bodies, mut members, mut triangles) = (0, 0, 0);
        if let Some((types, _)) = &m.types {
            let (there, light) = types.there();
            println!(
                "the structure types there: {there} of {} ({light} can be let go)",
                types.len()
            );
            // (Read apart: those of the model stay as they are.)
            for t in types.light().iter() {
                let exts =
                    std::iter::once(None).chain(t.extensions.iter().map(|e| Some(e.name.as_str())));
                for e in exts {
                    if let Some(b) = m.bodies.get_ref(&t.id, e) {
                        bodies += 1;
                        members += b.members();
                        triangles += b.triangles();
                    }
                }
            }
        }
        let keys = crate::model::leg_keys(&m.line);
        let (mut legged, mut legged_members, mut legged_triangles) = (0, 0, 0);
        for k in &keys {
            if let Some(b) = m.bodies.get_placed_ref(&k.0, k.1.as_deref(), &k.2) {
                legged += 1;
                legged_members += b.members();
                legged_triangles += b.triangles();
            }
        }
        println!(
            "  the types' bodies: {bodies}, {members} members, {triangles} triangles; with legs \
             chosen: {} combinations, {legged} bodies, {legged_members} members, \
             {legged_triangles} triangles; drawn deflected: {}",
            keys.len(),
            m.bodies.placed_count()
        );
    }
    let mut gone =
        |h: &mut Harness<'static, App>, what: &str, f: &dyn Fn(&mut crate::app::Ready)| {
            let before = memory();
            f(h.state_mut().ready().unwrap());
            std::thread::sleep(std::time::Duration::from_secs(2));
            let now = malloc_held().map_or(held, |m| m.0);
            println!(
                "  {what:<52} {:>7.0} MB held by it (resident {:.0} MB, then {:.0} MB)",
                held - now,
                before,
                memory()
            );
            held = now;
        };
    gone(
        &mut h,
        "the 3D view (its chunks, indexes, tiles, points)",
        &|r| {
            r.view3d = Default::default();
        },
    );
    gone(&mut h, "the profile", &|r| r.profile = Default::default());
    gone(&mut h, "the plan", &|r| r.plan = Default::default());
    gone(&mut h, "the LiDAR points held", &|r| {
        r.model.points = Default::default();
    });
    gone(
        &mut h,
        "the ground's tiles (their triangles' lists)",
        &|r| {
            r.model.ground_tiles = None;
        },
    );
    gone(&mut h, "the checks' ground", &|r| {
        r.model.check_ground = None;
    });
    gone(&mut h, "the ground (its pieces made)", &|r| {
        r.model.ground = None;
    });
    gone(&mut h, "the solutions (every case, the own case)", &|r| {
        r.model.cases.clear();
        r.model.own = Default::default();
        r.model.result_case = None;
    });
    gone(&mut h, "the model's reference indexes", &|r| {
        let (kept, made) = r.model.let_go_indexes_for_measuring();
        println!("  (the one kept between edits: {kept}, one made for the version: {made})");
    });
    gone(
        &mut h,
        "what the model keeps (lookups, parts, scopes)",
        &|r| {
            r.model.kept = Default::default();
        },
    );
    gone(&mut h, "the library's resolve cache", &|r| {
        r.model.resolve_cache = Default::default();
    });
    gone(&mut h, "the structures' drawn bodies", &|r| {
        r.model.bodies = Default::default();
    });
    gone(&mut h, "the structure and insulator libraries", &|r| {
        r.model.types = None;
    });
    if let Ok(e) = &h.state_mut().ready().unwrap().model.editing {
        let (n, text) = e.session.objects_measured();
        println!(
            "  the session's objects: {n}, their values {:.0} MB as compact JSON",
            text as f64 / 1e6
        );
    }
    for (part, what) in [
        ("objects", "the session's objects (their stored values)"),
        ("line", "the session's line (made of them)"),
        ("spatial", "the session's spatial entries"),
        ("index", "the session's reference index"),
        ("places", "the session's index by place"),
        ("sides", "the session's wind sides"),
        ("others", "the session's other project lines"),
        ("kept", "the session's trees, histories, pages kept"),
    ] {
        gone(&mut h, what, &|r| {
            if let Ok(e) = &mut r.model.editing {
                e.session.let_go_for_measuring(part);
            }
        });
    }
    gone(
        &mut h,
        "the project's session (stored line, history)",
        &|r| {
            r.model.editing = Err("let go".into());
            r.model.viewer_session = None;
        },
    );
    gone(&mut h, "the backgrounds and survey", &|r| {
        r.model.backgrounds = Default::default();
        r.model.survey = None;
    });
    println!(
        "  {:<52} {:>7.0} MB (resident {:.0} MB)",
        "left: the line and the rest",
        held,
        memory()
    );
}
