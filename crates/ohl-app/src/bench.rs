// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The frame benchmark (docs/development/performance.md): the whole
//! window drawn headless (egui_kittest with wgpu) with the 3D view, then
//! the plan view, at several distances; per view the time of a frame
//! split by phase ([`crate::perf`]), what the 3D view drew, and whether an
//! idle frame asks for another.
//!
//! ```bash
//! OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app frame_benchmark -- --ignored --nocapture
//! # a project of your own (a copy: it is opened for editing):
//! OHL_BENCH_FILE=/path/to/copy.ohl OHL_BENCH_PREFS=prefs.json cargo test --release …
//! ```

use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;

use crate::app::{App, Tab};
use crate::model::{self, Model, Sources};

/// Where a view looks.
#[derive(Debug, Clone, Copy)]
pub enum Look {
    /// The 3D view fitted to the line.
    Whole3d,
    /// The 3D view at this distance from the middle structure's top, m.
    Near3d(f64),
    /// The 3D view this many metres behind the middle structure, looking
    /// along the x axis past it, low (a line along x seen down its length).
    Along3d(f64),
    /// The plan view fitted to the line.
    WholePlan,
    /// The plan view this many metres wide around the middle structure.
    Plan(f64),
}

impl Look {
    fn name(self) -> String {
        match self {
            Look::Whole3d => "3D whole line".into(),
            Look::Near3d(d) => format!("3D {d:.0} m from a structure"),
            Look::Along3d(d) => format!("3D {d:.0} m behind, along the line"),
            Look::WholePlan => "plan whole line".into(),
            Look::Plan(w) => format!("plan {w:.0} m wide"),
        }
    }
}

/// The views measured.
pub const LOOKS: [Look; 8] = [
    Look::Whole3d,
    Look::Near3d(3000.0),
    Look::Near3d(600.0),
    Look::Near3d(80.0),
    Look::WholePlan,
    Look::Plan(3000.0),
    Look::Plan(400.0),
    Look::Plan(60.0),
];

/// What a view measured.
#[derive(Debug, Clone)]
pub struct Measured {
    /// The view.
    pub look: Look,
    /// Median time of a frame (egui's frame, the app's drawing), ms.
    pub frame_ms: f64,
    /// Slowest frame, ms.
    pub max_ms: f64,
    /// Tessellating the frame's shapes, ms (median).
    pub tessellate_ms: f64,
    /// Mean time per frame of each phase, ms.
    pub phases: Vec<(&'static str, f64)>,
    /// Segments, points, triangles the 3D view drew.
    pub drawn: [u64; 3],
    /// The height model's tiles and triangles the 3D view drew.
    pub height: (usize, u64),
    /// Shapes egui was given.
    pub shapes: usize,
    /// The repaint delay asked for by an idle frame (MAX: none).
    pub idle_repaint: Duration,
    /// Frames until nothing was left to build.
    pub settle_frames: usize,
    /// A click at the view's centre: the time to pick, ms.
    pub pick_ms: f64,
}

/// The synthetic example, every case solved.
pub fn synthetic() -> Model {
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let ex = root.join("examples/synthetic-line");
    let mut m = model::load(
        Sources {
            file: ex.join("synthetic-line.ohl.json"),
            library: Some(root.join("libraries/cables")),
            terrain: Some(ex.join("synthetic-survey.csv")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 1000,
            corridor: 60.0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    for k in 0..m.cases.len() {
        m.ensure_solved(k);
    }
    m
}

/// The project of `OHL_BENCH_FILE` (with this user's view preferences
/// from the JSON file `OHL_BENCH_PREFS`), the cases shown solved.
fn from_env() -> Option<Model> {
    let file = ohl_core::env::var_os("OHL_BENCH_FILE")?;
    let view = ohl_core::env::var_os("OHL_BENCH_PREFS")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<model::ViewPrefs>(&t).ok());
    let started = Instant::now();
    let mut m = model::load(
        Sources {
            file: file.into(),
            point_budget: 2_000_000,
            corridor: 60.0,
            view,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    let mut need = m.shown(0);
    need.push(0);
    need.extend(m.display_cases().values().flatten().copied());
    // (For the routes worked on, as the window draws them.)
    for k in need {
        m.ensure_drawn(k);
    }
    eprintln!("bench: loaded and solved in {:.1?}", started.elapsed());
    Some(m)
}

/// Sets the view of `look`; the tab it is on.
fn set_look(app: &mut App, look: Look) -> Tab {
    let r = app.ready().unwrap();
    let st = &r.model.line.structures;
    let mid = st.get(st.len() / 2).map_or(r.model.origin, |s| s.position);
    let (lo, hi) = st.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), s| {
            (
                [0, 1, 2].map(|k| lo[k].min(s.position[k])),
                [0, 1, 2].map(|k| hi[k].max(s.position[k] + 40.0)),
            )
        },
    );
    match look {
        Look::Whole3d => {
            r.view3d.camera = Some(ohl_render::Camera::fit(&ohl_render::Bounds {
                min: lo,
                max: hi,
            }));
            Tab::View3d
        }
        Look::Along3d(d) => {
            r.view3d.camera = Some(ohl_render::Camera {
                target: [mid[0], mid[1], mid[2] + 20.0],
                distance: d,
                yaw: std::f64::consts::PI,
                pitch: 5f64.to_radians(),
                fov_y: 45f64.to_radians(),
                exaggeration: 1.0,
                ortho: false,
            });
            Tab::View3d
        }
        Look::Near3d(d) => {
            r.view3d.camera = Some(ohl_render::Camera {
                target: [mid[0], mid[1], mid[2] + 30.0],
                distance: d,
                yaw: (-120f64).to_radians(),
                pitch: 20f64.to_radians(),
                fov_y: 45f64.to_radians(),
                exaggeration: 1.0,
                ortho: false,
            });
            Tab::View3d
        }
        Look::WholePlan => {
            r.plan.refit();
            Tab::Plan
        }
        Look::Plan(w) => {
            // The plan view is about 1000 px wide in the bench window.
            r.plan.set_view([mid[0], mid[1]], 1000.0 / w);
            Tab::Plan
        }
    }
}

/// The time to pick at the centre of the view of `tab` (a click), ms.
fn pick_time(app: &mut App, tab: Tab) -> f64 {
    let r = app.ready().unwrap();
    let snaps = r.effective_snaps();
    let started = Instant::now();
    match tab {
        Tab::View3d => {
            let (Some(cam), Some(rect)) = (r.view3d.camera, r.view3d.rect) else {
                return 0.0;
            };
            let size = [f64::from(rect.width()), f64::from(rect.height())];
            let at = [0.5 * size[0], 0.5 * size[1]];
            // What the view drew can be clicked (the LiDAR points drawn).
            let _ = r
                .view3d
                .pick(&cam, size, &r.model, r.case, &snaps, &r.visible, at, 14.0);
        }
        _ => {
            let (Some(rect), Some(c)) = (r.plan.drawn, r.plan.centre()) else {
                return 0.0;
            };
            let (mid, scale) = (rect.center(), r.plan.scale());
            let to_screen = |p: [f64; 3]| {
                Some([
                    f64::from(mid.x) + (p[0] - c[0]) * scale,
                    f64::from(mid.y) - (p[1] - c[1]) * scale,
                ])
            };
            let at = [f64::from(mid.x), f64::from(mid.y)];
            let _ = crate::selection::pick_shown(
                &r.model,
                r.case,
                &snaps,
                at,
                12.0,
                &|p| to_screen(p).map(|q| (q, 0.0)),
                &crate::selection::LidarShown::Nothing,
            );
        }
    }
    started.elapsed().as_secs_f64() * 1e3
}

/// A little motion, as a drag does (every frame is drawn again).
fn nudge(app: &mut App, tab: Tab, k: usize) {
    let r = app.ready().unwrap();
    let s = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
    match tab {
        Tab::View3d => {
            if let Some(c) = r.view3d.camera.as_mut() {
                c.orbit(0.002 * s, 0.0);
            }
        }
        _ => {
            if let Some(c) = r.plan.centre() {
                let d = 2.0 / r.plan.scale();
                r.plan.set_view([c[0] + d * s, c[1]], r.plan.scale());
            }
        }
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Measures `looks` on `model`, `frames` frames each.
pub fn measure(model: Model, looks: &[Look], frames: usize) -> Vec<Measured> {
    measure_with(model, looks, frames, |_| {})
}

/// [`measure`] with the app set up by `setup` first (its level-of-detail
/// settings, …).
pub fn measure_with(
    model: Model,
    looks: &[Look],
    frames: usize,
    setup: impl FnOnce(&mut App),
) -> Vec<Measured> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    setup(harness.state_mut());
    harness.step();
    let mut out = Vec::new();
    for &look in looks {
        let tab = set_look(harness.state_mut(), look);
        harness.state_mut().show_tab(tab);
        // Settle: everything built and read (the point cloud's readers
        // in the background), within a minute.
        let started = Instant::now();
        let mut settle_frames = 0;
        loop {
            harness.step();
            settle_frames += 1;
            let pending = harness.state_mut().ready().unwrap().view3d.pending();
            if (pending == 0 && settle_frames > 3) || started.elapsed() > Duration::from_secs(60) {
                break;
            }
            if pending > 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        // Idle: a frame with nothing changed.
        harness.step();
        harness.step();
        let idle_repaint = harness
            .output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |v| v.repaint_delay);
        crate::perf::enable(true);
        let _ = crate::perf::take();
        let (mut times, mut tess) = (Vec::new(), Vec::new());
        let mut shapes = 0;
        for k in 0..frames {
            nudge(harness.state_mut(), tab, k);
            let t = Instant::now();
            harness.step();
            times.push(t.elapsed().as_secs_f64() * 1e3);
            let shapes_now = harness.output().shapes.clone();
            shapes = shapes_now.len();
            let ppp = harness.output().pixels_per_point;
            let t = Instant::now();
            let _ = harness.ctx.tessellate(shapes_now, ppp);
            tess.push(t.elapsed().as_secs_f64() * 1e3);
        }
        crate::perf::enable(false);
        let pick_ms = pick_time(harness.state_mut(), tab);
        let phases = crate::perf::take()
            .into_iter()
            .map(|(n, d, _)| (n, d.as_secs_f64() * 1e3 / frames as f64))
            .collect();
        let r = harness.state_mut().ready().unwrap();
        let drawn = if matches!(tab, Tab::View3d) {
            r.view3d.drawn_counts(&r.visible)
        } else {
            [0; 3]
        };
        let hs = r.view3d.height.stats;
        let height = if matches!(tab, Tab::View3d) {
            (hs.drawn, hs.triangles)
        } else {
            (0, 0)
        };
        let max_ms = times.iter().copied().fold(0.0, f64::max);
        out.push(Measured {
            look,
            frame_ms: median(&mut times),
            max_ms,
            tessellate_ms: median(&mut tess),
            phases,
            drawn,
            height,
            shapes,
            idle_repaint,
            settle_frames,
            pick_ms,
        });
    }
    out
}

/// The measurements as a table.
pub fn report(rows: &[Measured]) -> String {
    let mut s = String::new();
    for m in rows {
        s += &format!(
            "{:<32} frame {:>7.2} ms (max {:>7.2}), tessellate {:>6.2} ms, {} shapes, \
             3D drew {} seg / {} pts / {} tri, idle repaint {}, settled in {} frames, \
             pick {:.2} ms\n",
            m.look.name(),
            m.frame_ms,
            m.max_ms,
            m.tessellate_ms,
            m.shapes,
            m.drawn[0],
            m.drawn[1],
            m.drawn[2],
            if m.idle_repaint == Duration::MAX {
                "none".to_string()
            } else {
                format!("after {:?}", m.idle_repaint)
            },
            m.settle_frames,
            m.pick_ms,
        );
        if m.height.0 > 0 {
            s += &format!(
                "    height model: {} tiles, {} tri\n",
                m.height.0, m.height.1
            );
        }
        for (n, ms) in &m.phases {
            if *ms >= 0.01 {
                s += &format!("    {n:<28} {ms:>8.2} ms\n");
            }
        }
    }
    s
}

/// The frame benchmark: the synthetic example, or `OHL_BENCH_FILE`.
/// Ignored by default (run it in release, see the module's docs).
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn frame_benchmark() {
    if ohl_render::headless_device().is_err() {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
            "no GPU"
        );
        return;
    }
    let frames = ohl_core::env::var("OHL_BENCH_FRAMES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20);
    let model = from_env().unwrap_or_else(synthetic);
    // OHL_BENCH_HIDE_HEIGHT: the height model's layer hidden.
    let hide = ohl_core::env::var_os("OHL_BENCH_HIDE_HEIGHT").is_some();
    let rows = measure_with(model, &LOOKS, frames, |app| {
        if hide && let Some(r) = app.ready() {
            r.visible.remove(&crate::scene::Layer::HeightModel);
        }
    });
    println!("{}", report(&rows));
}

/// A GPU, else (unless one is required) nothing to test.
pub(crate) fn gpu() -> bool {
    if ohl_render::headless_device().is_ok() {
        return true;
    }
    assert!(
        ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
        "no GPU"
    );
    false
}

/// The synthetic example's window, `tab` in front, everything built.
fn settled(model: Model, tab: Tab) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    h.state_mut().show_tab(tab);
    for _ in 0..200 {
        h.step();
        if h.state_mut().ready().unwrap().view3d.pending() == 0 {
            break;
        }
    }
    h.step();
    h
}

/// Frames with nothing changed ask for no other frame, build no chunk
/// and draw no new 3D image (a frame for another panel shows the same
/// image); a camera move draws one.
#[test]
fn idle_frames_neither_repaint_nor_rebuild() {
    if !gpu() {
        return;
    }
    let mut h = settled(synthetic(), Tab::View3d);
    let counts = |h: &mut Harness<'_, App>| {
        let v = &h.state_mut().ready().unwrap().view3d;
        (v.chunks_built, v.images_drawn)
    };
    let before = counts(&mut h);
    assert!(before.0 > 0 && before.1 > 0, "{before:?}");
    for _ in 0..5 {
        h.step();
        let delay = h
            .output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.repaint_delay);
        assert_eq!(delay, Some(Duration::MAX), "an idle frame asks for another");
    }
    assert_eq!(counts(&mut h), before);
    nudge(h.state_mut(), Tab::View3d, 0);
    h.step();
    let after = counts(&mut h);
    assert_eq!(after.0, before.0, "a small turn builds nothing");
    assert_eq!(after.1, before.1 + 1, "a camera move draws the image again");
}

/// A closed window costs nothing: no frame of any tab, the tool and check
/// windows closed, looks up a check's scope in the line (2026-12-17: the
/// Galloping and the As-built wires windows counted every section in
/// every frame, 29 ms on a country network); open, the galloping window
/// does.
#[test]
fn closed_windows_read_nothing_of_the_line() {
    if !gpu() {
        return;
    }
    let read = crate::check_ui::scopes_read;
    for tab in [Tab::View3d, Tab::Plan, Tab::Profile] {
        let start = read();
        let mut h = settled(synthetic(), tab);
        assert_eq!(read(), start, "{tab:?}: the line read while opening");
        let before = read();
        for k in 0..4 {
            if k % 2 == 1 {
                nudge(h.state_mut(), tab, k);
            }
            h.step();
        }
        assert_eq!(read(), before, "{tab:?}: a closed window reads the line");
        let r = h.state_mut().ready().unwrap();
        r.galloping.show(&r.model, 0);
        h.step();
        h.step();
        assert!(read() > before, "{tab:?}: the open window is not counted");
    }
}

/// Every view of the frame benchmark draws the synthetic example well
/// within a frame (lenient: debug builds, shared machines).
#[test]
fn frames_stay_within_a_lenient_budget() {
    if !gpu() {
        return;
    }
    let rows = measure(synthetic(), &LOOKS, 3);
    for m in &rows {
        assert!(m.frame_ms < 250.0, "{}", report(&rows));
        assert_eq!(m.idle_repaint, Duration::MAX, "{}", report(&rows));
    }
}

/// The texts painted in the last frame.
fn texts(h: &Harness<'_, App>) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

/// The structures' names stay written at the farthest zoom (decluttered,
/// not hidden): in plan always, in 3D when ticked, beyond the label
/// distance too.
#[test]
fn structure_names_show_from_afar() {
    if !gpu() {
        return;
    }
    let mut h = settled(synthetic(), Tab::Plan);
    let ids: Vec<String> = h
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .structures
        .iter()
        .map(|s| s.id.clone())
        .collect();
    // The whole line in a few pixels: the first name written, the others
    // on top of it left out.
    let r = h.state_mut().ready().unwrap();
    let c = r.model.line.structures[3].position;
    r.plan.set_view([c[0], c[1]], 1e-3);
    h.step();
    let shown = texts(&h);
    assert!(shown.contains(&ids[0]), "{shown:?}");
    assert!(shown.iter().filter(|t| ids.contains(t)).count() < ids.len());
    // 3D, 30 km away (labels within 1.5 km): the names.
    h.state_mut().show_tab(Tab::View3d);
    let r = h.state_mut().ready().unwrap();
    r.model.section_display.structure_label[crate::annotations::View::ThreeD as usize] = true;
    if let Some(cam) = r.view3d.camera.as_mut() {
        cam.distance = 30_000.0;
    }
    h.step();
    h.step();
    let shown = texts(&h);
    assert!(ids.iter().any(|id| shown.contains(id)), "{shown:?}");
}

/// The plan's culling and thinning, the profile's dots: what is in view
/// kept, the ends of a line kept, one dot per pixel.
#[test]
fn plan_culls_and_thins_what_is_drawn() {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
    let cull = crate::plan::Cull::new(rect, [1000.0, 2000.0], 1.0, 0.0);
    assert!(cull.sees(&[[1000.0, 2000.0, 0.0]]));
    assert!(
        cull.sees(&[[900.0, 2000.0, 0.0], [1100.0, 2000.0, 0.0]]),
        "across"
    );
    assert!(!cull.sees(&[[1200.0, 2000.0, 0.0], [1300.0, 2100.0, 0.0]]));
    // 1000 points along 10 px: those half a pixel apart, and the last.
    let pts: Vec<egui::Pos2> = (0..1000)
        .map(|i| egui::pos2(i as f32 * 0.01, 0.0))
        .collect();
    let t = crate::plan::thin_px(pts.iter().copied());
    assert_eq!(t.first(), pts.first());
    assert_eq!(t.last(), pts.last());
    assert!(t.len() <= 22, "{}", t.len());
    // Spread out: every point kept.
    let wide: Vec<egui::Pos2> = (0..50).map(|i| egui::pos2(i as f32 * 2.0, 0.0)).collect();
    assert_eq!(crate::plan::thin_px(wide.iter().copied()), wide);
    let mut dots = crate::profile::PixelSet::new(rect);
    assert!(dots.insert(egui::pos2(10.2, 10.2)));
    assert!(!dots.insert(egui::pos2(9.9, 10.4)), "the same pixel");
    assert!(dots.insert(egui::pos2(11.0, 10.0)));
    assert!(!dots.insert(egui::pos2(-50.0, 10.0)), "off the view");
}

/// A drawing as large as the background of a long line (invented, the
/// same every time): over an area 28 km long along x through the
/// synthetic example and `width` m wide, parcels of 40 m (eight corners
/// and a number each), 300 buildings (with a name), 600 boundary marks
/// (small circles of 73 points) and 300 points a km², contour lines 30 m
/// apart with a vertex every 2 m. The corridor of a line (1.2 km): 51 000
/// lines with 2.2 million vertices, 31 000 texts.
pub fn large_drawing(width: f64) -> crate::backgrounds::LoadedDrawing {
    use ohl_background::dxf::{DrawingLayer, Label, Mark, Polyline};
    // A small linear congruential generator: the same drawing every time.
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut rand = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let (x0, x1) = (-13_400.0, 14_600.0);
    let (y0, y1) = (280.0 - width / 2.0, 280.0 + width / 2.0);
    let km2 = (x1 - x0) * (y1 - y0) / 1e6;
    let per_km2 = |n: f64| (n * km2) as usize;
    let z = 500.0;
    let layer = |name: &str, color: [u8; 3]| DrawingLayer {
        name: name.into(),
        color,
        off: false,
    };
    let mut d = ohl_background::Drawing {
        layers: vec![
            layer("Parcels", [200, 200, 200]),
            layer("Buildings", [230, 120, 90]),
            layer("Marks", [120, 220, 120]),
            layer("Contours", [160, 120, 60]),
            layer("Texts", [240, 240, 240]),
        ],
        ..Default::default()
    };
    // Parcels: 40 m cells, eight corners each, a little jittered; a number
    // in each.
    const CORNERS: [(f64, f64); 8] = [
        (0.0, 0.0),
        (0.5, 0.0),
        (1.0, 0.0),
        (1.0, 0.5),
        (1.0, 1.0),
        (0.5, 1.0),
        (0.0, 1.0),
        (0.0, 0.5),
    ];
    let cell = 40.0;
    let (nx, ny) = (((x1 - x0) / cell) as usize, ((y1 - y0) / cell) as usize);
    for i in 0..nx {
        for j in 0..ny {
            let (cx, cy) = (x0 + i as f64 * cell, y0 + j as f64 * cell);
            let points = CORNERS
                .iter()
                .map(|(u, v)| {
                    [
                        cx + u * cell + rand() - 0.5,
                        cy + v * cell + rand() - 0.5,
                        z,
                    ]
                })
                .collect();
            d.lines.push(Polyline {
                layer: 0,
                color: [200, 200, 200],
                points,
                closed: true,
            });
            d.texts.push(Label {
                layer: 4,
                color: [240, 240, 240],
                at: [cx + 0.4 * cell, cy + 0.5 * cell, z],
                height: 1.5,
                angle_deg: 0.0,
                text: format!("{}", 1000 + i * ny + j),
            });
        }
    }
    let mut at = || [x0 + rand() * (x1 - x0), y0 + rand() * (y1 - y0), z];
    for _ in 0..per_km2(300.0) {
        let c = at();
        let s = at();
        // Sides of 8 to 18 m by 6 to 14 m.
        let (w, h) = (
            8.0 + 10.0 * (s[0] - x0) / (x1 - x0),
            6.0 + 8.0 * (s[1] - y0) / (y1 - y0),
        );
        d.lines.push(Polyline {
            layer: 1,
            color: [230, 120, 90],
            points: vec![
                c,
                [c[0] + w, c[1], z],
                [c[0] + w, c[1] + h, z],
                [c[0], c[1] + h, z],
            ],
            closed: true,
        });
        d.texts.push(Label {
            layer: 4,
            color: [240, 240, 240],
            at: [c[0] + 1.0, c[1] + 1.0, z],
            height: 1.0,
            angle_deg: 30.0,
            text: "Building".into(),
        });
    }
    for _ in 0..per_km2(600.0) {
        let c = at();
        d.lines.push(Polyline {
            layer: 2,
            color: [120, 220, 120],
            points: (0..=72)
                .map(|k| {
                    let a = f64::from(k) * 5f64.to_radians();
                    [c[0] + 0.3 * a.cos(), c[1] + 0.3 * a.sin(), z]
                })
                .collect(),
            closed: false,
        });
    }
    for _ in 0..per_km2(300.0) {
        let c = at();
        d.points.push(Mark {
            layer: 2,
            color: [120, 220, 120],
            at: c,
        });
    }
    let contours = ((y1 - y0) / 30.0) as u32;
    for k in 0..contours {
        let y = y0 + (f64::from(k) + 0.5) * 30.0;
        let n = ((x1 - x0) / 2.0) as usize;
        d.lines.push(Polyline {
            layer: 3,
            color: [160, 120, 60],
            points: (0..=n)
                .map(|i| {
                    let x = x0 + i as f64 * 2.0;
                    [x, y + 8.0 * (x / 150.0).sin(), z + f64::from(k % 40)]
                })
                .collect(),
            closed: false,
        });
    }
    let info = ohl_background::DrawingInfo {
        name: "large".into(),
        source: "invented".into(),
        crs: String::new(),
        items: (d.lines.len() + d.points.len() + d.texts.len()) as u64,
        bounds: d.bounds(),
    };
    crate::backgrounds::LoadedDrawing::new(info, d)
}

/// What a flight measured ([`fly`]).
pub(crate) struct Flight {
    /// Median frame, ms.
    pub median: f64,
    /// Slowest frame, ms.
    pub max: f64,
    /// Mean time per frame of each phase, ms.
    phases: Vec<(&'static str, f64)>,
    /// Segments, points, triangles drawn in the last frame.
    pub drawn: [u64; 3],
    /// Segments, points, triangles the chunks hold on the GPU.
    held: [u64; 3],
}

/// Frame times while flying along the line, the eye `distance` m behind
/// its target: the camera moved `step` m along x every frame (chunks change level and are built as they come
/// near), `frames` frames: the median and slowest frame, ms, the mean
/// time per frame of each phase, what the 3D view drew last and what its
/// chunks hold on the GPU then. A frame is timed until the GPU has drawn
/// it.
pub(crate) fn fly(model: Model, distance: f64, step: f64, frames: usize) -> Flight {
    let state: std::rc::Rc<std::cell::RefCell<Option<eframe::egui_wgpu::RenderState>>> =
        Default::default();
    let keep = state.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(move |cc| {
            *keep.borrow_mut() = cc.wgpu_render_state.clone();
            App::with_model(model, cc.wgpu_render_state.clone())
        });
    let device = state.borrow().as_ref().expect("a GPU").device.clone();
    h.step();
    h.state_mut().show_tab(Tab::View3d);
    let start = {
        let r = h.state_mut().ready().unwrap();
        let st = &r.model.line.structures;
        st[st.len() / 2].position
    };
    let camera = |x: f64| ohl_render::Camera {
        target: [x, start[1], start[2] + 30.0],
        distance,
        yaw: std::f64::consts::PI,
        pitch: 15f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    };
    // From 6 km east, flying west.
    let x0 = start[0] + 6_000.0;
    h.state_mut().ready().unwrap().view3d.camera = Some(camera(x0));
    for _ in 0..200 {
        h.step();
        if h.state_mut().ready().unwrap().view3d.pending() == 0 {
            break;
        }
    }
    crate::perf::enable(true);
    let _ = crate::perf::take();
    let mut times = Vec::new();
    for k in 0..frames {
        h.state_mut().ready().unwrap().view3d.camera = Some(camera(x0 - step * k as f64));
        let t = Instant::now();
        h.step();
        // The frame's image drawn by the GPU too.
        let _ = device.poll(eframe::wgpu::PollType::wait_indefinitely());
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    crate::perf::enable(false);
    let phases = crate::perf::take()
        .into_iter()
        .map(|(n, d, _)| (n, d.as_secs_f64() * 1e3 / frames as f64))
        .collect();
    let r = h.state_mut().ready().unwrap();
    let drawn = r.view3d.drawn_counts(&r.visible);
    let held = r.view3d.held_counts();
    let max = times.iter().copied().fold(0.0, f64::max);
    Flight {
        median: median(&mut times),
        max,
        phases,
        drawn,
        held,
    }
}

/// The frame benchmark with a large drawing ([`large_drawing`]) over the
/// synthetic example, 1.2 km and 9 km wide: indexing and building its
/// chunks, the views of [`LOOKS`], then flying along the line.
///
/// ```bash
/// OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app drawing_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn drawing_benchmark() {
    use crate::scene::Layer;
    if !gpu() {
        return;
    }
    let frames = ohl_core::env::var("OHL_BENCH_FRAMES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20);
    // The corridor of a line, then a map sheet as wide as a third of its
    // length.
    for width in [1_200.0, 9_000.0] {
        println!("--- a drawing {width} m wide");
        let with_drawing = || {
            let mut model = synthetic();
            model.backgrounds.drawings.push(large_drawing(width));
            model
        };
        let started = Instant::now();
        let model = with_drawing();
        let d = &model.backgrounds.drawings[0].drawing;
        println!(
            "drawing: {} lines ({} vertices), {} points, {} texts, made in {:.1?}",
            d.lines.len(),
            d.lines.iter().map(|l| l.points.len()).sum::<usize>(),
            d.points.len(),
            d.texts.len(),
            started.elapsed()
        );
        let started = Instant::now();
        let index = crate::chunks::ChunkIndex::new(&model, Layer::Drawings, 0);
        println!(
            "index: {} chunks in {:.1?}",
            index.keys().count(),
            started.elapsed()
        );
        let row = crate::lod::LodSettings::default().row(Layer::Drawings);
        for level in 0..3 {
            let started = Instant::now();
            let segments: usize = index
                .keys()
                .map(|(t, _)| {
                    index
                        .build(&model, Layer::Drawings, &t, level, &row)
                        .counts()
                        .0
                })
                .sum();
            let n = index.keys().count().max(1);
            println!(
                "level {level}: every chunk built in {:.1?} ({:.2} ms a chunk), {segments} segments",
                started.elapsed(),
                started.elapsed().as_secs_f64() * 1e3 / n as f64
            );
        }
        let rows = measure(model, &LOOKS, frames);
        println!("{}", report(&rows));
        // 10 km each.
        for (distance, step) in [(400.0, 50.0), (2_500.0, 100.0)] {
            let frames = (10_000.0 / step) as usize;
            let Flight {
                median,
                max,
                phases,
                drawn,
                held,
            } = fly(with_drawing(), distance, step, frames);
            println!(
                "flying {step} m a frame, {distance} m behind: frame {median:.2} ms (max \
                 {max:.2}), 3D drew {} seg / {} pts / {} tri; chunks hold {:.0} MB",
                drawn[0],
                drawn[1],
                drawn[2],
                // Segments 32 bytes, points 20, triangles 3 × 16.
                (held[0] * 32 + held[1] * 20 + held[2] * 48) as f64 / 1e6
            );
            for (n, ms) in &phases {
                if *ms >= 0.01 {
                    println!("    {n:<28} {ms:>8.2} ms");
                }
            }
        }
    }
}

/// The edit benchmark: one section's stringing changed (as the span
/// tool or the section editor does) on `OHL_BENCH_FILE` (a copy: it is
/// edited), with the shown cases solved, then with every case solved;
/// the time of the whole edit and of its parts (one case's re-solve, all
/// cases'). Ignored by default; prints a table.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl cargo test --release -p ohl-app edit_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn edit_benchmark() {
    let Some(mut m) = from_env() else {
        eprintln!("edit benchmark: give OHL_BENCH_FILE");
        return;
    };
    // A section in the middle with several spans.
    let line = m.line.clone();
    let section = line
        .sections
        .iter()
        .filter(|s| s.points.len() > 3)
        .nth(line.sections.len() / 4)
        .or_else(|| line.sections.first())
        .unwrap()
        .clone();
    let changed = |s: &ohl_line::Stringing, k: f64| match s {
        ohl_line::Stringing::Tension {
            horizontal_tension,
            temperature,
            condition,
        } => ohl_line::Stringing::Tension {
            condition: *condition,
            horizontal_tension: horizontal_tension + k,
            temperature: *temperature,
        },
        other => other.clone(),
    };
    let mut k = 0.0;
    let mut edit = |m: &mut Model, label: &str| {
        k += 1.0;
        let solved = m.cases.iter().filter(|c| c.ready).count();
        let command = ohl_session::Command::SetStringing {
            section: section.id.clone(),
            stringing: changed(&section.stringing, k),
        };
        let t = Instant::now();
        let report = m.apply("bench", command).unwrap();
        let whole = t.elapsed();
        // One case's re-solve alone, and the jumpers' part of it.
        let dirty = vec![section.id.clone()];
        let first = m.cases.iter().position(|c| c.answered()).unwrap();
        let t = Instant::now();
        m.cases[first].update(&m.line, &m.library, &dirty);
        let one = t.elapsed();
        let t = Instant::now();
        m.cases[first].update(&m.line, &m.library, &[]);
        let nothing = t.elapsed();
        println!(
            "{label}: {solved} cases solved; edit {whole:.1?} ({report}); one case's update \
             {one:.1?}, of it with no section dirty (jumpers, shapes, bundles) {nothing:.1?}"
        );
    };
    edit(&mut m, "shown cases");
    edit(&mut m, "shown cases, again");
    // More edits to profile them (OHL_BENCH_EDITS).
    let more: usize = ohl_core::env::var("OHL_BENCH_EDITS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    for _ in 0..more {
        edit(&mut m, "again");
    }
    // The results' revision (what the check pages compare): once per edit.
    let t = Instant::now();
    m.line_version += 1;
    let _ = m.revision();
    println!("the results' revision, first: {:.1?}", t.elapsed());
    let t = Instant::now();
    m.line_version += 1;
    let _ = m.revision();
    println!("the results' revision after an edit: {:.1?}", t.elapsed());
    {
        let stored = m.stored_line().unwrap().clone();
        let t = Instant::now();
        let _ = crate::revision::hash_debug(&stored);
        let a = t.elapsed();
        let t = Instant::now();
        let _ = crate::revision::hash_debug(&m.library);
        let b = t.elapsed();
        let t = Instant::now();
        let _ = stored.clone();
        let c = t.elapsed();
        struct W(std::collections::hash_map::DefaultHasher);
        impl std::io::Write for W {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                std::hash::Hasher::write(&mut self.0, b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let t = Instant::now();
        let mut w = W(Default::default());
        serde_json::to_writer(&mut w, &stored).unwrap();
        let d = t.elapsed();
        println!(
            "  of it: line written out {a:.1?}, wire library {b:.1?}, line copied {c:.1?}; line as JSON {d:.1?}"
        );
    }
    // The case brought up to date edit by edit against a full solve of
    // the line as it is now: the largest difference of a clamp and of a
    // jumper point, m.
    {
        let first = m.cases.iter().position(|c| c.answered()).unwrap();
        let c = &m.cases[first];
        let full = crate::model::Solved::new(&m.line, &m.library, c.case.clone());
        let mut clamp: f64 = 0.0;
        let mut worst = Vec::new();
        for (a, b) in c.shapes.iter().zip(&full.shapes) {
            assert_eq!(a.section, b.section);
            for (p, q) in a.clamps.iter().zip(&b.clamps) {
                let d = (0..3).map(|i| (p[i] - q[i]).abs()).fold(0.0, f64::max);
                clamp = clamp.max(d);
                if d > 1e-3 {
                    worst.push((d, a.section.clone()));
                }
            }
        }
        let mut jumper: f64 = 0.0;
        for (a, b) in c.jumpers.iter().zip(&full.jumpers) {
            for (p, q) in a.points.iter().zip(&b.points) {
                jumper = jumper.max((0..3).map(|i| (p[i] - q[i]).abs()).fold(0.0, f64::max));
            }
        }
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        worst.dedup_by(|a, b| a.1 == b.1);
        println!(
            "case {}: sections differing by more than 1 mm: {:?}",
            c.case.name,
            &worst[..worst.len().min(12)]
        );
        println!(
            "incremental vs full solve: {} / {} sections, {} / {} jumpers; largest clamp \
             difference {clamp:.2e} m, jumper point {jumper:.2e} m",
            c.shapes.len(),
            full.shapes.len(),
            c.jumpers.len(),
            full.jumpers.len()
        );
    }
    // The jumpers' loads as an estimate and as their pull: one case
    // solved, then updated with nothing changed and with the section.
    for loads in [ohl_line::JumperLoads::Estimate, ohl_line::JumperLoads::Pull] {
        let mut line = m.line.clone();
        line.solver.jumper_loads = loads;
        let first = m.cases.iter().position(|c| c.answered()).unwrap();
        let case = m.cases[first].case.clone();
        let t = Instant::now();
        let mut s = ohl_line::incremental::SolvedLine::solve(&line, &m.library, &case);
        let solve = t.elapsed();
        // (Repeated with OHL_BENCH_REPEAT, to profile it.)
        let repeat: usize = ohl_core::env::var("OHL_BENCH_REPEAT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        let t = Instant::now();
        for _ in 0..repeat {
            s.update(&line, &m.library, &[]);
        }
        let nothing = t.elapsed() / repeat as u32;
        let t = Instant::now();
        s.update(&line, &m.library, std::slice::from_ref(&section.id));
        let one = t.elapsed();
        println!(
            "jumper loads {loads:?}: whole case {solve:.1?}; update, nothing changed \
             {nothing:.1?}; update, the section {one:.1?}"
        );
    }
    // Every case solved (minutes on a real line): with OHL_BENCH_ALL.
    if ohl_core::env::var_os("OHL_BENCH_ALL").is_none() {
        return;
    }
    let t = Instant::now();
    for k in 0..m.cases.len() {
        m.ensure_solved(k);
    }
    println!("every case solved in {:.1?}", t.elapsed());
    edit(&mut m, "every case");
}

/// The distance under unequal wind on a project of your own: the line
/// solved at the levels of the windiest case (step `OHL_BENCH_STEP`,
/// default 50 Pa), then measured with the check plugin in the folder
/// `OHL_BENCH_PLUGIN`; each part timed.
///
/// ```bash
/// OHL_BENCH_FILE=copy.ohl OHL_BENCH_PLUGIN=path/to/plugin \
///   cargo test --release -p ohl-app unequal_wind_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark on a project of your own"]
fn unequal_wind_benchmark() {
    let (Some(mut m), Some(dir)) = (from_env(), ohl_core::env::var_os("OHL_BENCH_PLUGIN")) else {
        eprintln!("skipping: set OHL_BENCH_FILE and OHL_BENCH_PLUGIN");
        return;
    };
    let step: f64 = ohl_core::env::var("OHL_BENCH_STEP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(crate::phase_distance::DEFAULT_WIND_STEP);
    let host = ohl_plugins::WasmHost::new().unwrap();
    let (checks, problems) = ohl_io::checks::list(&host, &[dir.into()]);
    assert!(problems.is_empty(), "{problems:?}");
    let check = checks
        .iter()
        .find(|c| c.info.id == ohl_io::checks::UNEQUAL_WIND)
        .expect("the plugin runs the unequal wind check");
    let k = (0..m.cases.len())
        .max_by(|a, b| {
            let p = |k: usize| m.cases[k].case.wind_pressure.si();
            p(*a).total_cmp(&p(*b))
        })
        .unwrap();
    m.ensure_solved(k);
    let case = m.cases[k].case.clone();
    let t = Instant::now();
    let (levels, notes) =
        ohl_clearance::unequal_wind::solve_levels(&m.line, &m.library, &case, step, 0.6, |c| {
            let s = model::Solved::new(&m.line, &m.library, c.clone());
            (s.shapes, s.failed)
        })
        .unwrap();
    let solved = t.elapsed();
    let t = Instant::now();
    let pairs = ohl_io::checks::unequal_wind(
        &host,
        check,
        &check.info.values,
        &[],
        &Default::default(),
        &levels,
        &ohl_core::budget::Budget::new(),
        None,
    )
    .unwrap();
    let measured = t.elapsed();
    let below = pairs.iter().filter(|p| p.margin() < 0.0).count();
    println!(
        "unequal wind, {:.0} Pa by {step} Pa: {} levels solved in {solved:.1?} ({} notes); {} \
         conductors, {} pairs ({below} below) measured in {measured:.1?}",
        case.wind_pressure.si(),
        levels.len(),
        notes.len(),
        levels[0].conductors.len(),
        pairs.len()
    );
}

/// The measuring tools' cost while the pointer moves over the 3D view
/// (decided 2026-10-25: responsive first): frame times with Select held,
/// then with Distance held after a first pick (each frame finds what is
/// under the cursor and measures to it). The project of `OHL_BENCH_FILE`,
/// else the synthetic line. Prints the median and slowest frame of each.
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn measuring_benchmark() {
    let model = from_env().unwrap_or_else(synthetic);
    let state: std::rc::Rc<std::cell::RefCell<Option<eframe::egui_wgpu::RenderState>>> =
        Default::default();
    let keep = state.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(move |cc| {
            *keep.borrow_mut() = cc.wgpu_render_state.clone();
            App::with_model(model, cc.wgpu_render_state.clone())
        });
    let device = state.borrow().as_ref().expect("a GPU").device.clone();
    h.step();
    h.state_mut().show_tab(Tab::View3d);
    let (mid, first) = {
        let r = h.state_mut().ready().unwrap();
        let st = &r.model.line.structures;
        (st[st.len() / 2].position, st[st.len() / 2].id.clone())
    };
    h.state_mut().ready().unwrap().view3d.camera = Some(ohl_render::Camera {
        target: [mid[0], mid[1], mid[2] + 20.0],
        distance: 250.0,
        yaw: std::f64::consts::PI,
        pitch: 20f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    });
    for _ in 0..300 {
        h.step();
        if h.state_mut().ready().unwrap().view3d.pending() == 0 {
            break;
        }
    }
    let frames = 120;
    let run = |h: &mut Harness<'_, App>| {
        let mut times = Vec::new();
        for k in 0..frames {
            let x = 500.0 + 600.0 * (k as f32 / frames as f32);
            h.input_mut()
                .events
                .push(egui::Event::PointerMoved(egui::pos2(x, 520.0)));
            let t = Instant::now();
            h.step();
            let _ = device.poll(eframe::wgpu::PollType::wait_indefinitely());
            times.push(t.elapsed().as_secs_f64() * 1e3);
        }
        let max = times.iter().copied().fold(0.0, f64::max);
        (median(&mut times), max)
    };
    // The snap marker off (View > Show the snap point), then on: the
    // pick it runs at every pointer move (decided 2026-11-14: slower since).
    let mut marker = ohl_ui::snap_marker::Settings::get(&h.ctx);
    marker.show = false;
    marker.set(&h.ctx);
    let (plain, plain_max) = run(&mut h);
    marker.show = true;
    marker.set(&h.ctx);
    let (select, select_max) = run(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        r.hotbar.hold(crate::tools::Tool::MeasureDistance);
        r.use_tool(crate::selection::Use {
            target: crate::selection::Selection::Structure(first),
            at: None,
            on: None,
        });
    }
    let (measuring, measuring_max) = run(&mut h);
    let r = h.state_mut().ready().unwrap();
    println!(
        "measuring: frames with Select, no snap marker {plain:.1} ms (slowest {plain_max:.1}), \
         with the marker {select:.1} ms (slowest {select_max:.1}), with Distance held \
         {measuring:.1} ms (slowest {measuring_max:.1}); live value {}",
        r.measuring
            .live
            .as_ref()
            .map_or("none".into(), |m| m.label())
    );
}

/// Follow and snap on a project of your own (`OHL_BENCH_FILE`): a span in
/// the middle of the line, the classes shown, the default radius — how
/// long its surroundings take to read, a cursor move (the nearest point
/// found and measured), and N (the closest spot of the whole span).
#[test]
#[ignore = "a benchmark on a project of your own"]
fn follow_benchmark() {
    let Some(m) = from_env() else {
        eprintln!("skipping: set OHL_BENCH_FILE");
        return;
    };
    let ctx = egui::Context::default();
    let case = 0;
    let sec = m.line.sections[m.line.sections.len() / 2].id.clone();
    let points = m.shape(&sec, case).unwrap().spans[0].points.clone();
    let lines = crate::measure::Centrelines::of(&m);
    let mut f = crate::follow::Follow::default();
    f.subject = Some(crate::follow::Subject::Span {
        section: sec.clone(),
        span: 0,
    });
    let at = |k: usize, n: usize| crate::selection::Use {
        target: crate::selection::Selection::Span {
            section: sec.clone(),
            span: 0,
        },
        at: None,
        on: crate::measure::point_along(&points, k as f64 / n as f64),
    };
    let t = Instant::now();
    loop {
        f.hover(&m, case, &lines, "c", Some(&at(1, 2)), &ctx);
        if !f.status.starts_with("reading") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(t.elapsed().as_secs() < 120, "read within two minutes");
    }
    let read = t.elapsed();
    let n = 400;
    let t = Instant::now();
    let mut found = 0;
    for k in 0..n {
        f.hover(&m, case, &lines, "c", Some(&at(k, n)), &ctx);
        found += usize::from(f.live.is_some());
    }
    let hover = t.elapsed() / n as u32;
    let t = Instant::now();
    f.closest(&m, case, &lines, "c");
    let closest = t.elapsed();
    println!(
        "follow and snap on {sec} span 1: surroundings read in {read:.1?} ({}); a cursor move \
         {hover:.1?} ({found} of {n} with a point within reach); N {closest:.1?}: {}",
        f.status,
        f.live.as_ref().map_or("none".into(), |m| m.label())
    );
}

/// The wire tools on a project of your own (`OHL_BENCH_FILE`): Clearance
/// at a point (with its sweep along the span) and Wire to wire on two
/// spans in the middle of the line — each computed live under the cursor,
/// so each should take well under a frame.
#[test]
#[ignore = "a benchmark on a project of your own"]
fn wire_tools_benchmark() {
    let Some(m) = from_env() else {
        eprintln!("skipping: set OHL_BENCH_FILE");
        return;
    };
    let lines = crate::measure::Centrelines::of(&m);
    let case = m.cases[0].case.name.clone();
    let k = m.line.sections.len() / 2;
    let pick = |s: usize| {
        crate::measure::pick_of(
            &m,
            0,
            &ohl_session::annotations::Anchor::Wire {
                section: m.line.sections[s].id.clone(),
                span: 0,
                fraction: 0.5,
            },
        )
        .unwrap()
    };
    let (a, b) = (pick(k), pick(k + 1));
    let n = 20;
    let t = Instant::now();
    let mut c = None;
    for _ in 0..n {
        c = Some(crate::measure::measure(
            &m,
            &lines,
            crate::measure::Kind::Clearance,
            std::slice::from_ref(&a),
            &case,
        ));
    }
    let clearance = t.elapsed() / n;
    let t = Instant::now();
    let mut w = None;
    for _ in 0..n {
        w = Some(crate::measure::measure(
            &m,
            &lines,
            crate::measure::Kind::WireToWire,
            &[a.clone(), b.clone()],
            &case,
        ));
    }
    let wires = t.elapsed() / n;
    println!(
        "wire tools: clearance {clearance:.1?} ({}), wire to wire {wires:.1?} ({})",
        c.unwrap().label(),
        w.unwrap().label()
    );
}

/// The window of a distance between conductors check.
fn pd_window(
    app: &mut App,
    kind: crate::phase_distance::Kind,
) -> &mut crate::phase_distance::PhaseDistanceWindow {
    let r = app.ready().unwrap();
    match kind {
        crate::phase_distance::Kind::Span => &mut r.phase_distance,
        crate::phase_distance::Kind::UnequalWind => &mut r.unequal_wind,
    }
}

/// The frame time of the distance between conductors windows (in the
/// span and under unequal wind; decided 2026-11-04: "the unequal wind test
/// results are a bit laggy"): each check run on the project of
/// `OHL_BENCH_FILE` (else the synthetic line) with the check plugin of
/// the private plugin list, then frames timed with the window closed, on
/// its Results tab and with the worst pair picked (the 3D view turned a
/// little every frame, as a drag does). Prints the median and slowest
/// frame of each, and the repaint asked by an idle frame.
///
/// ```bash
/// OHL_BENCH_FILE=copy.ohl OHL_BENCH_STEP=50 \
///   cargo test --release -p ohl-app check_results_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn check_results_benchmark() {
    use crate::phase_distance::Kind;
    use egui_kittest::kittest::Queryable;
    if !gpu() {
        return;
    }
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let Some(dir) = ohl_core::env::private_plugin(&root) else {
        eprintln!("skipping: no private plugin");
        return;
    };
    let step: f64 = ohl_core::env::var("OHL_BENCH_STEP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(crate::phase_distance::DEFAULT_WIND_STEP);
    let frames: usize = ohl_core::env::var("OHL_BENCH_FRAMES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);
    let model = from_env().unwrap_or_else(synthetic);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    h.step();
    {
        let app = h.state_mut();
        app.plugins = crate::plugins::Plugins::load(None, None);
        app.plugins.folders = vec![dir];
        app.plugins.refresh();
    }
    h.step();
    h.state_mut().show_tab(Tab::View3d);
    set_look(h.state_mut(), Look::Near3d(600.0));
    let time = |h: &mut Harness<'_, App>, what: &str| {
        for _ in 0..5 {
            h.step();
        }
        h.step();
        let idle = h
            .output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |v| v.repaint_delay);
        let mut times = Vec::new();
        for k in 0..frames {
            nudge(h.state_mut(), Tab::View3d, k);
            let t = Instant::now();
            h.step();
            times.push(t.elapsed().as_secs_f64() * 1e3);
        }
        let max = times.iter().copied().fold(0.0, f64::max);
        println!(
            "  {what:<34} frame {:>7.2} ms (max {max:>7.2}), {} shapes, idle repaint {}",
            median(&mut times),
            h.output().shapes.len(),
            if idle == Duration::MAX {
                "none".to_owned()
            } else {
                format!("after {idle:?}")
            }
        );
    };
    for kind in [Kind::Span, Kind::UnequalWind] {
        println!("{}:", kind.title());
        time(&mut h, "window closed");
        {
            let ctx = h.ctx.clone();
            let r = h.state_mut().ready().unwrap();
            let model = &r.model;
            let w = match kind {
                Kind::Span => &mut r.phase_distance,
                Kind::UnequalWind => &mut r.unequal_wind,
            };
            w.show(model);
            w.wind_step = step;
            assert!(w.check().is_ok(), "{:?}", w.check().err());
            w.start(model, &ctx);
        }
        let started = Instant::now();
        loop {
            h.step();
            if let (Some(rep), false) = pd_window(h.state_mut(), kind).report() {
                let rep = rep.as_ref().expect("a report");
                let points: usize = rep
                    .rows
                    .iter()
                    .map(|r| r.wires.iter().map(Vec::len).sum::<usize>())
                    .sum();
                println!(
                    "  ran in {:.1?}: {} pairs, {} rows, {points} wire points kept",
                    started.elapsed(),
                    rep.pairs,
                    rep.rows.len()
                );
                break;
            }
            assert!(started.elapsed().as_secs() < 1500, "no report in 25 min");
            std::thread::sleep(Duration::from_millis(50));
        }
        let page = match kind {
            Kind::Span => "phase-distance-page",
            Kind::UnequalWind => "unequal-wind-page",
        };
        crate::check_ui::set_only_violations(&h.ctx, &format!("{page}-rows"), false);
        time(&mut h, "Results tab");
        let clicked = h
            .query_all_by_label_contains("worst d − z")
            .next()
            .map(|node| node.click())
            .is_some();
        if clicked {
            let t = Instant::now();
            h.step();
            h.step();
            println!("  the click's two frames {:.1?}", t.elapsed());
            time(&mut h, "the worst pair picked");
        }
        // Saved in Performed checks, the library open, the report opened
        // again from it.
        let saved = h
            .query_all_by_label("Save")
            .next()
            .map(|n| n.click())
            .is_some();
        h.step();
        h.step();
        let report = h
            .state_mut()
            .ready()
            .unwrap()
            .model
            .session()
            .and_then(|s| s.reports().into_iter().find(|r| r.check == kind.check_id()));
        if let (true, Some(r)) = (saved, report) {
            println!(
                "  saved: {} kB of JSON",
                serde_json::to_string(&r).map_or(0, |t| t.len() / 1000)
            );
            pd_window(h.state_mut(), kind).open = false;
            h.state_mut().ready().unwrap().check_library.show();
            time(&mut h, "Performed checks open");
            let t = Instant::now();
            let loaded = {
                let r2 = h.state_mut().ready().unwrap();
                let model = &r2.model;
                match kind {
                    Kind::Span => r2.phase_distance.load(&r, model),
                    Kind::UnequalWind => r2.unequal_wind.load(&r, model),
                }
            };
            println!("  opened again in {:.1?}: {loaded:?}", t.elapsed());
            h.state_mut().ready().unwrap().check_library.open = false;
            time(&mut h, "the saved report shown");
        }
        pd_window(h.state_mut(), kind).open = false;
        h.step();
    }
}

/// The vertical and radial clearance checks (Checks › Ground clearances)
/// on `OHL_BENCH_FILE` (a copy: the project is opened for editing) with
/// the project's own rule files and settings, as the windows run them;
/// per run the breakdown of its time, and (with `OHL_BENCH_OUT`, a
/// folder) the findings written out in full to compare runs bit for bit.
/// `OHL_BENCH_MEASURE` = vertical or radial runs one only;
/// `OHL_BENCH_RULE` keeps the rules whose name holds it.
///
/// ```bash
/// OHL_BENCH_FILE=copy.ohl OHL_BENCH_OUT=out/ \
///   cargo test --profile bench-fast -p ohl-app clearance_zones_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark on a project of your own"]
fn clearance_zones_benchmark() {
    use ohl_clearance::zone::Measure;
    let Some(mut m) = from_env() else {
        eprintln!("skipping: set OHL_BENCH_FILE");
        return;
    };
    let only = ohl_core::env::var("OHL_BENCH_MEASURE").ok();
    let out = ohl_core::env::var_os("OHL_BENCH_OUT").map(std::path::PathBuf::from);
    let ctx = egui::Context::default();
    for measure in [Measure::Vertical, Measure::Radial] {
        if only.as_deref().is_some_and(|o| o != measure.as_str()) {
            continue;
        }
        let mut w = crate::clearance_zones::ZoneWindow::new(measure);
        w.show(&m);
        // Only the rules whose name holds OHL_BENCH_RULE.
        if let Ok(only) = ohl_core::env::var("OHL_BENCH_RULE") {
            w.rules.retain(|r| r.name.contains(&only));
        }
        eprintln!(
            "{}: {} rule(s), wind {:?}, zone {:?}, check {:?}",
            measure.as_str(),
            w.rules.len(),
            w.wind,
            w.zone,
            w.check
        );
        let t = Instant::now();
        w.start(&mut m, &ctx);
        w.wait(Duration::from_secs(10), |p| eprintln!("  {p}"));
        let took = t.elapsed();
        match w.report() {
            Some(Ok(r)) => {
                println!(
                    "{}: {took:.1?} in all, {} rule(s), {} wind position(s), {} below",
                    measure.as_str(),
                    r.rules.len(),
                    r.states.len(),
                    r.violations()
                );
                for l in ohl_clearance::zone::breakdown(r) {
                    println!("  {l}");
                }
                if let Some(dir) = &out {
                    std::fs::create_dir_all(dir).unwrap();
                    let text = format!(
                        "points {}\nfailed {:?}\nnotes {:#?}\nlowest {:#?}\nfindings {:#?}\n",
                        r.zone.points, r.failed, r.zone.notes, r.zone.lowest, r.zone.findings
                    );
                    std::fs::write(dir.join(format!("{}.txt", measure.as_str())), text).unwrap();
                }
            }
            other => println!("{}: {took:.1?}, {other:?}", measure.as_str()),
        }
    }
}

/// The snap marker's search (decided 2026-11-12): the time of one hover
/// pick — [`crate::selection::pick_shown_at`], the click's own search —
/// over the synthetic example with its LiDAR file loaded and every snap
/// kind on, in a 3D projection of the whole line, at 200 pointer places
/// across the view (the marker runs it once each time the pointer moves).
///
/// ```bash
/// cargo test --release -p ohl-app hover_pick_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn hover_pick_benchmark() {
    use crate::selection::{LidarShown, Snap, Snaps, pick_shown_at};
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let ex = root.join("examples/synthetic-line");
    let mut m = model::load(
        Sources {
            file: ex.join("synthetic-line.ohl.json"),
            library: Some(root.join("libraries/cables")),
            terrain: Some(ex.join("synthetic-survey.csv")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 1000,
            corridor: 60.0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    for k in 0..m.cases.len() {
        m.ensure_solved(k);
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for s in &m.line.structures {
        for i in 0..3 {
            lo[i] = lo[i].min(s.position[i]);
            hi[i] = hi[i].max(s.position[i] + 40.0);
        }
    }
    // LiDAR points loaded (the worst case: every one projected, no
    // culling by group): 10⁶ on a grid over the line's box, 1 m up.
    let n = 1000;
    m.points = (0..n * n)
        .map(|k| {
            let (i, j) = (f64::from(k % n), f64::from(k / n));
            let x = lo[0] + (hi[0] - lo[0]) * i / f64::from(n);
            let y = lo[1] - 30.0 + (hi[1] - lo[1] + 60.0) * j / f64::from(n);
            let q = [x - m.origin[0], y - m.origin[1], lo[2] + 1.0 - m.origin[2]];
            (q.map(|v| (v * 1000.0) as i32), 2)
        })
        .collect();
    let cam = ohl_render::Camera::fit(&ohl_render::Bounds { min: lo, max: hi });
    let size = [1200.0, 800.0];
    let project = cam.projector(size);
    // The points in tiles of 32 × 32 with their bounds, as the view's
    // chunks hand them to the pick (groups away from the pointer skipped).
    let mut tiles: std::collections::BTreeMap<(usize, usize), Vec<u32>> = Default::default();
    for k in 0..n * n {
        tiles
            .entry(((k % n) as usize / 32, (k / n) as usize / 32))
            .or_default()
            .push(k);
    }
    let groups: Vec<crate::selection::LidarGroup<'_>> = tiles
        .values()
        .map(|ix| {
            let (mut a, mut b) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for &i in ix {
                let p = crate::selection::lidar_xyz(&m, &m.points[i as usize].0);
                for k in 0..3 {
                    a[k] = a[k].min(p[k]);
                    b[k] = b[k].max(p[k]);
                }
            }
            crate::selection::LidarGroup {
                bounds: Some([a, b]),
                points: crate::selection::LidarPoints::Indices(ix, 1),
                cells: &[],
            }
        })
        .collect();
    let in_groups = LidarShown::Groups(groups);
    let all = Snaps(Snap::ALL.into_iter().collect());
    let no_lidar = Snaps(
        Snap::ALL
            .into_iter()
            .filter(|s| *s != Snap::LidarPoint)
            .collect(),
    );
    for (name, snaps, shown) in [
        ("every kind but LiDAR", &no_lidar, &LidarShown::Nothing),
        ("every kind, LiDAR in tiles (as the view)", &all, &in_groups),
        (
            "every kind, LiDAR all scanned (worst)",
            &all,
            &LidarShown::Loaded,
        ),
    ] {
        let mut times = Vec::new();
        let mut found = 0;
        for k in 0..200 {
            let at = [
                size[0] * (0.1 + 0.8 * f64::from(k % 20) / 19.0),
                size[1] * (0.2 + 0.6 * f64::from(k / 20) / 9.0),
            ];
            let t = Instant::now();
            let (s, _, on) = pick_shown_at(&m, 0, snaps, at, 14.0, &project, shown, &[]);
            times.push(t.elapsed().as_secs_f64() * 1e3);
            found += usize::from(on.is_some() && s != crate::selection::Selection::None);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "hover pick, {name}: {} LiDAR points, {} structures; median {:.2} ms, max {:.2} ms; \
             {found}/200 found something",
            m.points.len(),
            m.line.structures.len(),
            times[times.len() / 2],
            times[times.len() - 1],
        );
    }
}

/// One project for [`edit_split_benchmark`]: `file` (a project, edited:
/// give a copy) opened as `user`, the weather cases of `weather`, case 0
/// shown and solved.
fn bench_project(
    file: &std::path::Path,
    user: &str,
    weather: &std::path::Path,
    typed: bool,
    library: Option<&std::path::Path>,
) -> Model {
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let ex = root.join("examples/synthetic-line");
    let mut m = model::load(
        Sources {
            file: file.to_owned(),
            library: Some(library.map_or_else(|| root.join("libraries/cables"), |l| l.to_owned())),
            weather: Some(weather.to_owned()),
            structures: typed.then(|| ex.join("Structures")),
            insulators: typed.then(|| ex.join("Insulators")),
            point_budget: 1000,
            corridor: 60.0,
            user: Some(user.to_owned()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    m.shown_cases = vec![0];
    m.ensure_solved(0);
    m
}

/// An example line imported into a project of its own in `dir`.
fn example_project(dir: &std::path::Path, file: &str) -> std::path::PathBuf {
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let line = ohl_line::Line::load(&root.join("examples/synthetic-line").join(file)).unwrap();
    let path = dir.join(file.replace(".ohl.json", ".ohl"));
    std::fs::remove_file(&path).ok();
    ohl_session::Session::open(&path)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    path
}

/// Moves structure `id` of `m` by 1 m (one command).
fn move_by_a_metre(m: &mut Model, id: &str) {
    let p = m.stored_line().unwrap().structure(id).unwrap().position;
    m.apply(
        "bench",
        ohl_session::Command::MoveStructure {
            id: id.to_owned(),
            position: [p[0] + 1.0, p[1], p[2]],
        },
    )
    .unwrap();
}

/// Where an edit's time goes in OHL-Design (O42): structures moved by
/// 1 m (each followed by its undo and redo), the line made again whole
/// and taken in place, on the example lines (as projects) and on
/// `OHL_BENCH_FILE` (a project copy, e.g. the synthetic country,
/// `ohl synth country`; opened as `OHL_BENCH_USER`, default `tester`):
/// the session, the line copied, resolved and validated, the weather
/// cases and reference check, the case shown solved again, and the
/// views' first frame after an edit (the plan, then the 3D view; with a
/// GPU). Medians, ms. Ignored by default.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app edit_split_benchmark -- --ignored --nocapture
/// # OHL_BENCH_EDITS=N moves (default 10); OHL_BENCH_VIEWS=0: no views;
/// # OHL_BENCH_LIBRARY=DIR: OHL_BENCH_FILE's wire library (an empty folder:
/// # every section refused at once, the line's upkeep measured alone)
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn edit_split_benchmark() {
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let weather = root.join("examples/synthetic-line/weather-cases.ohlwc");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-edit-split-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let edits: usize = ohl_core::env::var("OHL_BENCH_EDITS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    let views = ohl_core::env::var("OHL_BENCH_VIEWS").ok().as_deref() != Some("0") && gpu();
    let user = ohl_core::env::var("OHL_BENCH_USER").unwrap_or_else(|_| "tester".into());
    let mut projects: Vec<(String, std::path::PathBuf, bool)> = vec![
        (
            "example".into(),
            example_project(&dir, "synthetic-line.ohl.json"),
            false,
        ),
        (
            "example, typed".into(),
            example_project(&dir, "synthetic-line-typed.ohl.json"),
            true,
        ),
    ];
    if let Some(f) = ohl_core::env::var_os("OHL_BENCH_FILE") {
        projects.push(("OHL_BENCH_FILE".into(), f.into(), false));
    }
    let big_library = ohl_core::env::var_os("OHL_BENCH_LIBRARY").map(std::path::PathBuf::from);
    let mut table = vec![
        "| Project | way | session | copy | resolve, validate | weather, reference | solve | \
         edit | first frame, plan | first frame, 3D |"
            .to_owned(),
        "|---|---|---|---|---|---|---|---|---|---|".to_owned(),
    ];
    for (name, file, typed) in projects {
        let library = big_library.as_deref().filter(|_| name == "OHL_BENCH_FILE");
        let t = Instant::now();
        let mut m = bench_project(&file, &user, &weather, typed, library);
        eprintln!(
            "{name}: opened, case 0 solved in {:.1?} ({} structures, {} sections)",
            t.elapsed(),
            m.line.structures.len(),
            m.line.sections.len()
        );
        let ids: Vec<String> = {
            let st = &m.line.structures;
            (0..edits)
                .map(|k| st[(k * 7919 + st.len() / 3) % st.len()].id.clone())
                .collect()
        };
        for whole in [true, false] {
            m.set_whole_line_edits(whole);
            let mut rows: Vec<crate::edit::EditTimes> = Vec::new();
            for id in &ids {
                move_by_a_metre(&mut m, id);
                rows.push(m.last_edit.clone());
                m.undo().unwrap();
                rows.push(m.last_edit.clone());
                m.redo().unwrap();
                rows.push(m.last_edit.clone());
            }
            let med = |f: &dyn Fn(&crate::edit::EditTimes) -> Duration| {
                let mut v: Vec<f64> = rows.iter().map(|r| f(r).as_secs_f64() * 1e3).collect();
                median(&mut v)
            };
            let way = if whole { "whole" } else { "in place" };
            let taken_whole: Vec<String> = rows.iter().filter_map(|r| r.whole.clone()).collect();
            assert_eq!(
                taken_whole.len(),
                if whole { rows.len() } else { 0 },
                "{name} {way}: {taken_whole:?}"
            );
            // The views' first frame after an edit (the line's version
            // changed: what they build again), each view settled first.
            let mut frames = [f64::NAN; 2];
            if views {
                for (k, tab) in [Tab::Plan, Tab::View3d].into_iter().enumerate() {
                    let mut h = settled(bench_project(&file, &user, &weather, typed, library), tab);
                    h.state_mut()
                        .ready()
                        .unwrap()
                        .model
                        .set_whole_line_edits(whole);
                    let mut v = Vec::new();
                    for id in ids.iter().take(5) {
                        move_by_a_metre(&mut h.state_mut().ready().unwrap().model, id);
                        let t = Instant::now();
                        h.step();
                        v.push(t.elapsed().as_secs_f64() * 1e3);
                        for _ in 0..50 {
                            if h.state_mut().ready().unwrap().view3d.pending() == 0 {
                                break;
                            }
                            h.step();
                        }
                    }
                    frames[k] = median(&mut v);
                }
            }
            table.push(format!(
                "| {name} | {way} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0} | {:.0} |",
                med(&|r| r.session),
                med(&|r| r.copy),
                med(&|r| r.resolve),
                med(&|r| r.reference),
                med(&|r| r.solve),
                med(&|r| r.total),
                frames[0],
                frames[1],
            ));
            eprintln!("{}", table.last().unwrap());
        }
        // The line kept in place is the line made again, and so are the
        // case's solutions (a full solve of it).
        m.set_whole_line_edits(true);
        let in_place = m.line.clone();
        move_by_a_metre(&mut m, &ids[0]);
        m.undo().unwrap();
        assert!(in_place == m.line, "{name}: the line kept differs");
    }
    println!("{}", table.join("\n"));
    std::fs::remove_dir_all(&dir).ok();
}

/// The line's upkeep alone after an edit (O42), on `OHL_BENCH_FILE` (a
/// project copy without structure types, e.g. the synthetic country;
/// opened as `OHL_BENCH_USER`, default `tester`): structures moved by
/// 1 m (each with its undo and redo) through the session, the desktop's
/// line then made again whole (the session's line copied, resolved with
/// the project's structure and insulator libraries — empty for the
/// synthetic country: the strings placed, the line validated whole — and
/// the weather cases set, as [`Model`] does) or taken in place
/// ([`crate::in_place::update`]) — without the model's solve, which
/// on a whole country takes far longer than the edits (see
/// performance.md). Medians and 95th percentiles, ms; the lines compared
/// at the end. Ignored by default.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app line_upkeep_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn line_upkeep_benchmark() {
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("line upkeep benchmark: give OHL_BENCH_FILE");
        return;
    };
    let user = ohl_core::env::var("OHL_BENCH_USER").unwrap_or_else(|_| "tester".into());
    let edits: usize = ohl_core::env::var("OHL_BENCH_EDITS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50);
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let cases =
        ohl_weather::WeatherCases::load(&root.join("examples/synthetic-line/weather-cases.ohlwc"))
            .unwrap()
            .cases;
    let t = Instant::now();
    let mut s = ohl_session::Session::open(std::path::Path::new(&file)).unwrap();
    eprintln!("opened in {:.1?}", t.elapsed());
    // The project's libraries: none of the country's structures has a
    // type; the app resolves all the same (its Structures folder).
    let (types, insulators) = (
        ohl_structures::StructureLibrary::default(),
        ohl_structures::InsulatorLibrary::default(),
    );
    let cache = ohl_line::library::ResolveCache::default();
    let mut line = s
        .export()
        .resolve_with(&types, &insulators, Some(&cache))
        .unwrap();
    line.set_weather_cases(&cases);
    let mut step = crate::in_place::InStep::at(0, s.current_line());
    let t = Instant::now();
    step.index = Some(ohl_line::index::LineIndex::of(&line));
    eprintln!("the desktop's reference index made in {:.1?}", t.elapsed());
    let ids: Vec<String> = {
        let st = &line.structures;
        (0..edits)
            .map(|k| st[(k * 7919 + st.len() / 3) % st.len()].id.clone())
            .collect()
    };
    let (mut session, mut whole, mut in_place) = (Vec::new(), Vec::new(), Vec::new());
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    for id in &ids {
        for k in 0..3 {
            let t = Instant::now();
            let applied = match k {
                0 => {
                    let p = s.line().structure(id).unwrap().position;
                    s.apply(
                        &user,
                        ohl_session::Command::MoveStructure {
                            id: id.clone(),
                            position: [p[0] + 1.0, p[1], p[2]],
                        },
                    )
                }
                1 => s.undo(&user),
                _ => s.redo(&user),
            }
            .unwrap();
            session.push(ms(t.elapsed()));
            assert!(!applied.whole);
            // The whole way: the session's line copied, the weather cases.
            let t = Instant::now();
            let mut again = s
                .export()
                .resolve_with(&types, &insulators, Some(&cache))
                .unwrap();
            again.set_weather_cases(&cases);
            whole.push(ms(t.elapsed()));
            // In place: the objects changed taken, validated locally.
            let t = Instant::now();
            crate::in_place::update(
                &mut line,
                &mut step,
                s.line(),
                &applied,
                &|x| ohl_line::library::resolve_structure(x, &types, &insulators, Some(&cache)),
                true,
            )
            .unwrap();
            line.set_weather_cases(&cases);
            in_place.push(ms(t.elapsed()));
            drop(again);
        }
    }
    let p = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (
            v[v.len() / 2],
            v[(v.len() * 95 / 100).min(v.len() - 1)],
            v[v.len() - 1],
        )
    };
    let again = {
        let mut l = s
            .export()
            .resolve_with(&types, &insulators, Some(&cache))
            .unwrap();
        l.set_weather_cases(&cases);
        l
    };
    assert!(again == line, "the line kept in place differs");
    for (what, v) in [
        ("session (apply, undo, redo)", &mut session),
        ("the line made again whole", &mut whole),
        ("the line taken in place", &mut in_place),
    ] {
        let (a, b, c) = p(v);
        println!(
            "{what}: median {a:.2} ms, 95 % {b:.2} ms, at most {c:.2} ms ({} edits)",
            v.len()
        );
    }
}

/// **Show all not met** of the distance windows (2026-12-11): the time to
/// give the views `OHL_BENCH_PAIRS` pairs below z (each pair's two wires
/// cloned, as the tick does) and a 3D frame drawing them, the line fitted
/// in the view (every pair in view: the worst case) and close by. The
/// pairs are the synthetic line's neighbouring conductors in the case
/// shown, repeated: the cost depends on the pairs, not on the line.
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn show_all_not_met_benchmark() {
    use std::sync::Arc;
    if !gpu() {
        return;
    }
    let n: usize = ohl_core::env::var("OHL_BENCH_PAIRS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| App::with_model(synthetic(), cc.wgpu_render_state.clone()));
    h.step();
    let pairs: Vec<crate::phase_distance::Drawn> = {
        let r = h.state_mut().ready().unwrap();
        let solved = &r.model.cases[r.case];
        let cs = ohl_clearance::phase_distance::conductors(
            &r.model.line,
            &solved.shapes,
            &r.model.library,
        );
        cs.windows(2)
            .map(|w| {
                let (a, b) = (&w[0].wire.points, &w[1].wire.points);
                crate::phase_distance::Drawn {
                    measure: (
                        a[a.len() / 2],
                        b[b.len() / 2],
                        "d 1.00 m · z 2.00 m · case".into(),
                    ),
                    wires: vec![
                        (a.clone(), "a in case".into()),
                        (b.clone(), "b in case".into()),
                    ],
                }
            })
            .collect()
    };
    let points: usize = pairs.iter().flat_map(|d| &d.wires).map(|w| w.0.len()).sum();
    println!(
        "pairs: {n} ({} of the line repeated, {:.0} points a pair, {:.1} kB a pair)",
        pairs.len(),
        points as f64 / pairs.len() as f64,
        points as f64 * 24.0 / pairs.len() as f64 / 1e3
    );
    let all: Vec<crate::phase_distance::Drawn> = pairs.iter().cycle().take(n).cloned().collect();
    let frames = |h: &mut Harness<'_, App>| {
        let mut v: Vec<f64> = (0..15)
            .map(|k| {
                nudge(h.state_mut(), Tab::View3d, k);
                let t = Instant::now();
                h.step();
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        median(&mut v)
    };
    for look in [Look::Whole3d, Look::Near3d(60.0)] {
        let tab = set_look(h.state_mut(), look);
        h.state_mut().show_tab(tab);
        for _ in 0..20 {
            h.step();
        }
        h.state_mut().ready().unwrap().view3d.measure_all[0] = Default::default();
        let without = frames(&mut h);
        let t = Instant::now();
        let given = Arc::new(all.clone());
        let toggle = t.elapsed().as_secs_f64() * 1e3;
        // (Its window open: the pairs go with it.)
        let r = h.state_mut().ready().unwrap();
        r.phase_distance.open = true;
        r.view3d.measure_all[0] = given;
        let with = frames(&mut h);
        let drawn = h.state_mut().ready().unwrap().view3d.images_drawn;
        assert!(drawn > 0, "the 3D view drew nothing");
        println!(
            "{look:?}: the tick (the list made) {toggle:.1} ms; a frame {without:.1} ms without, \
             {with:.1} ms with them"
        );
    }
}

/// Copies by station (O27.1) on `OHL_BENCH_FILE` (a project copy, e.g.
/// the synthetic country, `ohl synth country`; else the example line):
/// `OHL_BENCH_COPIES` copies (default 200) of a structure of the longest
/// alignment, spread over it, with Place by station's Copies — where they
/// go (the window and its drawing, each frame), the command made, placed
/// (one command, its edit times) and taken back. Ignored by default.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app station_copies_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn station_copies_benchmark() {
    use crate::station_place::{Copies, Mode, StationWindow};
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let weather = root.join("examples/synthetic-line/weather-cases.ohlwc");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-station-copies-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let user = ohl_core::env::var("OHL_BENCH_USER").unwrap_or_else(|_| "tester".into());
    let n: usize = ohl_core::env::var("OHL_BENCH_COPIES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    let file = ohl_core::env::var_os("OHL_BENCH_FILE").map_or_else(
        || example_project(&dir, "synthetic-line.ohl.json"),
        std::path::PathBuf::from,
    );
    let t = Instant::now();
    let mut m = bench_project(&file, &user, &weather, false, None);
    eprintln!(
        "opened, case 0 solved in {:.1?} ({} structures, {} sections)",
        t.elapsed(),
        m.line.structures.len(),
        m.line.sections.len()
    );
    let (alignment, length, id) = {
        let views = m.alignment_views();
        let l = |v: &ohl_line::AlignmentView| {
            ohl_line::route::plan_length(&ohl_line::route::positions(&v.alignment))
        };
        let v = views
            .iter()
            .filter(|v| !v.structures.is_empty())
            .max_by(|a, b| l(a).total_cmp(&l(b)))
            .expect("an alignment with structures");
        (
            v.id.clone(),
            l(v),
            v.structures[v.structures.len() / 2].clone(),
        )
    };
    let mut w = StationWindow::new(&m, None);
    w.structure = Some(id.clone());
    w.mode = Mode::Copy;
    w.pick(&m, &id);
    w.alignment.clone_from(&alignment);
    w.copies = Copies::Every;
    // Half a spacing in from each end (a structure stands at the ends).
    w.every = length / n as f64;
    w.from = 0.5 * w.every;
    w.to = w.every * (n as f64 - 0.25);
    w.many = true;
    // The copies alone, as measured on 2026-12-12 (joining:
    // `station_join_benchmark`).
    w.join = false;
    let t = Instant::now();
    let plan = w.plan(&m).unwrap();
    let t_plan = t.elapsed();
    let t = Instant::now();
    let ghost = w.ghost(&m);
    let t_ghost = t.elapsed();
    let t = Instant::now();
    let (what, command) = w.command(&m).unwrap();
    let t_command = t.elapsed();
    let before = m.stored_line().unwrap().structures.len();
    let t = Instant::now();
    m.apply(&what, command).unwrap();
    let t_apply = t.elapsed();
    let e = m.last_edit.clone();
    let placed = m.stored_line().unwrap().structures.len() - before;
    let t = Instant::now();
    m.undo().unwrap();
    let t_undo = t.elapsed();
    let u = m.last_edit.clone();
    eprintln!(
        "{placed} copies of {id} every {:.1} m along {alignment} ({:.1} km; {} left out); \
         where they go {t_plan:.1?}, drawn {t_ghost:.1?} ({} lines), command {t_command:.1?}; \
         placed {t_apply:.1?} (session {:.1?}, copy {:.1?}, resolve {:.1?}, reference {:.1?}, \
         solve {:.1?}, {} objects in place, whole: {:?}); undone {t_undo:.1?} (whole: {:?})",
        w.every,
        length / 1000.0,
        plan.left_out.len(),
        ghost.lines.len(),
        e.session,
        e.copy,
        e.resolve,
        e.reference,
        e.solve,
        e.objects,
        e.whole,
        u.whole,
    );
    assert_eq!(placed, plan.places.len());
    std::fs::remove_dir_all(&dir).ok();
}

/// A structure put into a strung span joining its wires (O27.2) on
/// `OHL_BENCH_FILE` (e.g. the synthetic country; else the example line):
/// on the longest alignment, a copy of a suspension structure put into
/// the middle of a strung span (its wires clamped in), a copy of a
/// dead-end structure into another (its sections split), and 50 copies
/// of the suspension structure every so many metres over the spans
/// after the first, all joined — each: what it would join (made again
/// in the window when the window or the line changes), the command
/// made, placed (one command, its edit times) and taken back. Ignored by
/// default.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app station_join_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn station_join_benchmark() {
    use crate::station_place::{Copies, Mode, StationWindow, Turn};
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let weather = root.join("examples/synthetic-line/weather-cases.ohlwc");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-station-join-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let user = ohl_core::env::var("OHL_BENCH_USER").unwrap_or_else(|_| "tester".into());
    let file = ohl_core::env::var_os("OHL_BENCH_FILE").map_or_else(
        || example_project(&dir, "synthetic-line.ohl.json"),
        std::path::PathBuf::from,
    );
    let t = Instant::now();
    let mut m = bench_project(&file, &user, &weather, false, None);
    eprintln!(
        "opened, case 0 solved in {:.1?} ({} structures, {} sections)",
        t.elapsed(),
        m.line.structures.len(),
        m.line.sections.len()
    );
    // The longest alignment's run: stations and ids.
    let (alignment, run) = {
        let views = m.alignment_views();
        let l = |v: &ohl_line::AlignmentView| {
            ohl_line::route::plan_length(&ohl_line::route::positions(&v.alignment))
        };
        let v = views
            .iter()
            .filter(|v| !v.structures.is_empty())
            .max_by(|a, b| l(a).total_cmp(&l(b)))
            .expect("an alignment with structures");
        let centre = ohl_line::route::positions(&v.alignment);
        let run: Vec<(f64, String)> = v
            .run()
            .map(|id| {
                let p = m.line.structure(id).unwrap().position;
                (ohl_line::route::project(&centre, p).0, id.clone())
            })
            .collect();
        (v.id.clone(), run)
    };
    let line = &m.line;
    let dead_end = |id: &str| line.structure(id).unwrap().strings.iter().any(|x| x.strain);
    // Spans strung from one run structure to the next (no span points on
    // them), from the middle of the alignment on.
    let strung = |a: &str, b: &str| {
        line.sections.iter().any(|s| {
            s.span_points.is_empty()
                && s.points
                    .windows(2)
                    .any(|w| w[0].structure == a && w[1].structure == b)
        })
    };
    let spans: Vec<usize> = (run.len() / 2..run.len() - 1)
        .filter(|&k| strung(&run[k].1, &run[k + 1].1))
        .collect();
    assert!(spans.len() > 2, "strung spans on {alignment}");
    let inner = |id: &str| {
        line.sections.iter().any(|s| {
            s.points.len() > 2
                && s.points[1..s.points.len() - 1]
                    .iter()
                    .any(|p| p.structure == id)
        })
    };
    let suspension = run
        .iter()
        .find(|r| !dead_end(&r.1) && inner(&r.1))
        .expect("a suspension structure")
        .1
        .clone();
    let tension = run
        .iter()
        .find(|r| dead_end(&r.1))
        .expect("a dead-end structure")
        .1
        .clone();
    let measure = |m: &mut Model, what: &str, original: &str, set: &dyn Fn(&mut StationWindow)| {
        let mut w = StationWindow::new(m, None);
        w.structure = Some(original.to_owned());
        w.mode = Mode::Copy;
        w.pick(m, original);
        w.alignment.clone_from(&alignment);
        w.turn = Turn::Along;
        w.copies = Copies::One;
        w.offset = 0.0;
        set(&mut w);
        let plan = w.plan(m).unwrap();
        let t = Instant::now();
        let j = w.joining(m, &plan);
        let t_join = t.elapsed();
        assert!(j.error.is_none(), "{what}: {:?}", j.error);
        let joined = j.falls.iter().filter(|(_, f)| !f.joints.is_empty()).count();
        let t = Instant::now();
        let (text, command) = w.command(m).unwrap();
        let t_command = t.elapsed();
        let sections = m.line.sections.len();
        let t = Instant::now();
        m.apply(&text, command).unwrap();
        let t_apply = t.elapsed();
        let e = m.last_edit.clone();
        let made = m.line.sections.len() - sections;
        let t = Instant::now();
        m.undo().unwrap();
        let t_undo = t.elapsed();
        let u = m.last_edit.clone();
        eprintln!(
            "{what}: {} place(s), {joined} joined, {} section(s) changed, {made} new; what it \
             joins {t_join:.1?}, command {t_command:.1?}; placed {t_apply:.1?} (session {:.1?}, \
             copy {:.1?}, resolve {:.1?}, reference {:.1?}, solve {:.1?}, {} objects in place, \
             whole: {:?}); undone {t_undo:.1?} (whole: {:?})",
            plan.places.len(),
            j.joins.sections.len(),
            e.session,
            e.copy,
            e.resolve,
            e.reference,
            e.solve,
            e.objects,
            e.whole,
            u.whole,
        );
        assert_eq!(joined, plan.places.len(), "{what}: every place joined");
    };
    let mid = |k: usize| 0.5 * (run[k].0 + run[k + 1].0);
    let (a, b) = (spans[0], spans[spans.len() / 2]);
    let (sa, sb) = (mid(a), mid(b));
    measure(&mut m, "one suspension join", &suspension, &|w| {
        w.station = sa
    });
    measure(&mut m, "one dead-end split", &tension, &|w| w.station = sb);
    // 50 copies over the spans from the first one on, each in a span.
    let from = run[a].0;
    let to = run[(a + 12).min(run.len() - 1)].0;
    let every = (to - from) / 51.0;
    measure(&mut m, "50 copies joined", &suspension, &|w| {
        w.copies = Copies::Every;
        w.every = every;
        w.from = from + 0.5 * every;
        w.to = from + 50.0 * every;
        w.many = true;
    });
    std::fs::remove_dir_all(&dir).ok();
}
