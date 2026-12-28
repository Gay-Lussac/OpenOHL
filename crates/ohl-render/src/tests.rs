// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

/// LV95-sized coordinates: precision must hold far from 0.
const O: [f64; 3] = [2_600_000.0, 1_200_000.0, 500.0];

fn at(x: f64, y: f64, z: f64) -> [f64; 3] {
    [O[0] + x, O[1] + y, O[2] + z]
}

#[test]
fn camera_projects_the_target_to_the_centre() {
    let b = Bounds {
        min: at(-100.0, -50.0, 0.0),
        max: at(100.0, 50.0, 30.0),
    };
    let cam = Camera::fit(&b);
    let ([x, y], depth) = cam.project(cam.target, [800.0, 600.0]).unwrap();
    assert!(
        (x - 400.0).abs() < 1e-6 && (y - 300.0).abs() < 1e-6,
        "{x} {y}"
    );
    assert!((depth - cam.distance).abs() < 1e-6 * cam.distance);
    // A point above the target is above the centre on screen.
    let ([_, y_up], _) = cam.project(at(0.0, 0.0, 40.0), [800.0, 600.0]).unwrap();
    assert!(y_up < 300.0);
    // Behind the camera: nothing.
    let behind = {
        let e = cam.eye();
        [0, 1, 2].map(|k| e[k] + (e[k] - cam.target[k]))
    };
    assert!(cam.project(behind, [800.0, 600.0]).is_none());
    // Pan moves the target in the screen plane; zoom changes the distance.
    let mut c = cam;
    c.pan(100.0, 0.0, 600.0);
    assert!(c.target != cam.target && (c.target[2] - cam.target[2]).abs() < 1e-9);
    c.zoom(0.5);
    assert!((c.distance - 0.5 * cam.distance).abs() < 1e-9);
}

#[test]
fn renders_lines_and_surfaces_headless() {
    let mut ground = Scene::new(O);
    let g = [90, 120, 70, 255];
    ground.triangle(
        [
            at(-100.0, -100.0, 0.0),
            at(100.0, -100.0, 0.0),
            at(100.0, 100.0, 0.0),
        ],
        [g; 3],
    );
    ground.triangle(
        [
            at(-100.0, -100.0, 0.0),
            at(100.0, 100.0, 0.0),
            at(-100.0, 100.0, 0.0),
        ],
        [g; 3],
    );
    let mut wires = Scene::new(O);
    wires.polyline(
        &[at(-80.0, 0.0, 20.0), at(80.0, 0.0, 20.0)],
        [230, 60, 40, 255],
        3.0,
    );
    assert_eq!(wires.counts(), (1, 0, 0));
    let mut cam = Camera::fit(&ground.bounds().unwrap());
    cam.yaw = (-90f64).to_radians(); // from the south
    cam.pitch = 30f64.to_radians();
    let (w, h) = (320, 240);
    let image = match render_rgba(&[&ground, &wires], &cam, w, h) {
        Ok(i) => i,
        Err(e) => {
            assert!(
                ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
                "no GPU: {e}"
            );
            eprintln!("skipping: {e}");
            return;
        }
    };
    assert_eq!(image.len(), (4 * w * h) as usize);
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
        let path = std::path::Path::new(&dir).join("ohl-render-test.png");
        let file = std::fs::File::create(&path).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&image)
            .unwrap();
    }

    let px = |x: u32, y: u32| {
        let k = (4 * (y * w + x)) as usize;
        [image[k], image[k + 1], image[k + 2]]
    };
    // Corner: background; centre: ground.
    assert_eq!(px(0, 0), BACKGROUND);
    let c = px(w / 2, h * 3 / 4);
    assert!(c[1] > c[0] && c[1] > c[2], "ground expected, got {c:?}");
    // The wire crosses the view horizontally above the target: some red
    // pixels in the middle column.
    let red = (0..h).any(|y| {
        let p = px(w / 2, y);
        p[0] > 150 && p[1] < 120
    });
    assert!(red, "wire not drawn");
}

#[test]
fn flying_and_looking() {
    let mut c = Camera::fit(&Bounds {
        min: at(-100.0, -100.0, 0.0),
        max: at(100.0, 100.0, 50.0),
    });
    c.yaw = (-90f64).to_radians(); // eye south of the target, looking north
    c.pitch = 0.3;
    let (t0, e0) = (c.target, c.eye());
    // W: north; D: east; Space: up — eye and target move together.
    c.fly(10.0, 0.0, 0.0);
    assert!((c.target[1] - t0[1] - 10.0).abs() < 1e-9 && (c.target[0] - t0[0]).abs() < 1e-9);
    c.fly(0.0, 5.0, 2.0);
    assert!((c.target[0] - t0[0] - 5.0).abs() < 1e-9);
    assert!((c.target[2] - t0[2] - 2.0).abs() < 1e-9);
    let e1 = c.eye();
    assert!((e1[1] - e0[1] - 10.0).abs() < 1e-9 && (e1[2] - e0[2] - 2.0).abs() < 1e-9);
    // Looking around keeps the eye in place and turns the view.
    let before = c.eye();
    c.look(0.5, 0.2);
    let after = c.eye();
    assert!(
        (0..3).all(|k| (before[k] - after[k]).abs() < 1e-6),
        "{before:?} {after:?}"
    );
    assert!((c.yaw - ((-90f64).to_radians() - 0.5)).abs() < 1e-12);
}

#[test]
fn a_ray_goes_through_what_is_projected_there() {
    let mut cam = Camera::fit(&Bounds {
        min: at(0.0, 0.0, 0.0),
        max: at(300.0, 100.0, 50.0),
    });
    cam.exaggeration = 3.0;
    let size = [800.0, 600.0];
    let p = at(100.0, 50.0, 10.0);
    let (q, _) = cam.project(p, size).unwrap();
    let (a, d) = cam.ray(q, size).unwrap();
    // Where the ray passes p's plan position, it is at p's true height.
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
    let on = [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]];
    for k in 0..3 {
        assert!((on[k] - p[k]).abs() < 1e-3, "{on:?} vs {p:?}");
    }
}

/// A slab looking east about x = 0: ±5 m along x, ±20 m across (y).
fn slab_east() -> Clip {
    Clip {
        origin: at(0.0, 0.0, 0.0),
        ahead: [1.0, 0.0],
        depth: 5.0,
        width: 20.0,
    }
}

/// Looking east the right is south: a point 3 m ahead and 10 m south is
/// inside; 6 m ahead or 21 m north is not. A box reaching into the slab
/// from far away meets it; one beside it does not, even when its plan
/// extent overlaps the slab's on one axis only.
#[test]
fn the_clip_box_holds_the_slab() {
    let c = slab_east();
    assert_eq!(c.right(), [0.0, -1.0]);
    assert!(c.contains(at(3.0, -10.0, 99.0)));
    assert!(!c.contains(at(6.0, 0.0, 0.0)));
    assert!(!c.contains(at(0.0, 21.0, 0.0)));
    let b = |x0: f64, y0: f64, x1: f64, y1: f64| Bounds {
        min: at(x0, y0, -10.0),
        max: at(x1, y1, 10.0),
    };
    assert!(c.meets(&b(4.0, 19.0, 400.0, 400.0)));
    assert!(!c.meets(&b(5.5, -100.0, 400.0, 100.0)));
    assert!(!c.meets(&b(-4.0, 20.5, 4.0, 30.0)));
    // A slab at 45°: the bounds' corner near its side, outside it (an
    // overlap of the plan ranges is not enough).
    let d = Clip {
        ahead: [std::f64::consts::FRAC_1_SQRT_2; 2],
        ..c
    };
    assert!(!d.meets(&b(10.0, 10.0, 14.0, 14.0)));
    assert!(d.meets(&b(-1.0, -1.0, 1.0, 1.0)));
    // Culling: a frustum clipped to it sees only what meets it.
    let mut cam = Camera::fit(&b(-50.0, -50.0, 50.0, 50.0));
    cam.yaw = std::f64::consts::PI; // eye west, looking east
    cam.pitch = 0.0;
    let f = crate::lod::Frustum::new(&cam, 1.5);
    assert!(f.sees(&b(30.0, -1.0, 32.0, 1.0)));
    let f = f.clipped(Some(c));
    assert!(!f.sees(&b(30.0, -1.0, 32.0, 1.0)));
    assert!(f.sees(&b(-1.0, -1.0, 1.0, 1.0)));
}

/// Orthographic, looking east level: one scale everywhere — two points
/// 10 m apart across are as far apart on the screen at the target and
/// 40 m nearer the eye; heights at the same scale; the depth grows away
/// from the eye; a ray goes straight ahead through where it was cast.
#[test]
fn an_orthographic_camera_draws_one_scale() {
    let mut cam = Camera::fit(&Bounds {
        min: at(-10.0, -10.0, 0.0),
        max: at(10.0, 10.0, 20.0),
    });
    cam.target = at(0.0, 0.0, 10.0);
    cam.yaw = std::f64::consts::PI;
    cam.pitch = 0.0;
    cam.ortho = true;
    let size = [800.0, 600.0];
    let m = cam.metres_per_pixel(size[1]);
    let px = |p| cam.project(p, size).unwrap();
    for x in [0.0, -40.0] {
        let (a, _) = px(at(x, 0.0, 10.0));
        let (b, _) = px(at(x, -10.0, 10.0));
        // South is to the right looking east.
        assert!(((b[0] - a[0]) * m - 10.0).abs() < 1e-6, "{a:?} {b:?}");
        let (c, _) = px(at(x, 0.0, 20.0));
        assert!(((a[1] - c[1]) * m - 10.0).abs() < 1e-6);
    }
    let (_, near) = px(at(-40.0, 0.0, 10.0));
    let (_, far) = px(at(0.0, 0.0, 10.0));
    assert!(near < far && (far - near - 40.0).abs() < 1e-6);
    // Nothing behind the eye is dropped (the eye stands far back).
    assert!(cam.project(cam.eye(), size).is_some());
    let (a, d) = cam.ray([500.0, 200.0], size).unwrap();
    assert!((d[0] - 1.0).abs() < 1e-9 && d[1].abs() < 1e-9 && d[2].abs() < 1e-9);
    let (q, _) = px([a[0] + 1000.0, a[1], a[2]]);
    assert!((q[0] - 500.0).abs() < 1e-6 && (q[1] - 200.0).abs() < 1e-6);
}

/// Clipped, a wire across the slab is drawn only within it, a point
/// beyond it not at all.
#[test]
fn the_renderer_draws_only_what_is_in_the_clip_box() {
    let mut s = Scene::new(O);
    // A red wire along y (across the slab, beyond its width too), at
    // x = 0; a green dot 30 m ahead (outside).
    s.polyline(
        &[at(0.0, -60.0, 10.0), at(0.0, 60.0, 10.0)],
        [230, 40, 40, 255],
        4.0,
    );
    s.point(at(30.0, 0.0, 15.0), [40, 230, 40, 255], 12.0);
    let mut cam = Camera::fit(&s.bounds().unwrap());
    cam.target = at(0.0, 0.0, 10.0);
    cam.yaw = std::f64::consts::PI;
    cam.pitch = 0.0;
    cam.ortho = true;
    cam.distance = 60.0 / (0.5 * cam.fov_y).tan() * 0.5;
    let (w, h) = (320, 240);
    let image = match render_rgba_clipped(&[&s], &cam, w, h, Some(slab_east())) {
        Ok(i) => i,
        Err(e) => {
            assert!(
                ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
                "no GPU: {e}"
            );
            eprintln!("skipping: {e}");
            return;
        }
    };
    let px = |x: u32, y: u32| {
        let k = (4 * (y * w + x)) as usize;
        [image[k], image[k + 1], image[k + 2]]
    };
    let size = [f64::from(w), f64::from(h)];
    let screen = |p| {
        let (q, _) = cam.project(p, size).unwrap();
        (q[0].round() as u32, q[1].round() as u32)
    };
    let red = |c: [u8; 3]| c[0] > 150 && c[1] < 100;
    // Inside: the wire 10 m right; outside: 40 m left, 40 m right.
    let (x, y) = screen(at(0.0, -10.0, 10.0));
    assert!(red(px(x, y)), "{:?}", px(x, y));
    for side in [40.0, -40.0] {
        let (x, y) = screen(at(0.0, side, 10.0));
        assert_eq!(px(x, y), BACKGROUND, "at {side}");
    }
    let (x, y) = screen(at(30.0, 0.0, 15.0));
    assert_eq!(px(x, y), BACKGROUND, "the dot beyond the depth");
}

/// Turning and zooming about a point under the cursor (the CAD scheme,
/// 2026-11-12) keep that point where it is on the screen.
#[test]
fn turning_and_zooming_about_a_point_keep_it_in_place() {
    let b = Bounds {
        min: at(-100.0, -50.0, 0.0),
        max: at(100.0, 50.0, 30.0),
    };
    let mut cam = Camera::fit(&b);
    let size = [800.0, 600.0];
    let pivot = at(40.0, 10.0, 5.0);
    let before = cam.project(pivot, size).unwrap().0;
    cam.orbit_about(pivot, 0.3, 0.2);
    let after = cam.project(pivot, size).unwrap().0;
    assert!(
        (before[0] - after[0]).hypot(before[1] - after[1]) < 1e-3,
        "{before:?} {after:?}"
    );
    let d = |c: &Camera| {
        (0..3)
            .map(|k| (c.eye()[k] - pivot[k]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let far = d(&cam);
    cam.zoom_towards(pivot, 0.5);
    let zoomed = cam.project(pivot, size).unwrap().0;
    assert!((after[0] - zoomed[0]).hypot(after[1] - zoomed[1]) < 1e-3);
    assert!((d(&cam) - 0.5 * far).abs() < 1e-6 * far);
}

/// A scene of dots of many sizes and segments of many widths at places
/// between pixels, some translucent, over a surface.
fn speckled() -> Scene {
    let mut s = Scene::new(O);
    let mut seed = 12_345u64;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    s.triangle(
        [
            at(-60.0, -60.0, 0.0),
            at(60.0, -60.0, 0.0),
            at(0.0, 60.0, 0.0),
        ],
        [[90, 110, 80, 255]; 3],
    );
    for k in 0..400 {
        let p = at(120.0 * next() - 60.0, 120.0 * next() - 60.0, 20.0 * next());
        let c = [(255.0 * next()) as u8, (255.0 * next()) as u8, 200, 255];
        s.point(p, c, 1.0 + (k % 12) as f32);
    }
    for k in 0..200 {
        let a = at(120.0 * next() - 60.0, 120.0 * next() - 60.0, 20.0 * next());
        let b = at(120.0 * next() - 60.0, 120.0 * next() - 60.0, 20.0 * next());
        let alpha = if k % 3 == 0 { 120 } else { 255 };
        s.polyline(
            &[a, b],
            [230, (k % 255) as u8, 40, alpha],
            1.0 + (k % 6) as f32,
        );
    }
    s
}

/// Without a clip box no fragment is discarded and points all opaque
/// are drawn without blending (2026-12-19, the GPU's time with dense
/// LiDAR points): the same picture as with a clip box holding all and as
/// with the points blended.
#[test]
fn the_picture_is_the_same_without_the_clip_box_and_blending() {
    let s = speckled();
    let mut cam = Camera::fit(&s.bounds().unwrap());
    cam.pitch = 0.6;
    let (w, h) = (320, 240);
    let render = |scenes: &[&Scene], clip| render_rgba_clipped(scenes, &cam, w, h, clip);
    let plain = match render(&[&s], None) {
        Ok(i) => i,
        Err(e) => {
            assert!(
                ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
                "no GPU: {e}"
            );
            eprintln!("skipping: {e}");
            return;
        }
    };
    assert!(plain.chunks(4).filter(|p| p[..3] != BACKGROUND).count() > 10_000);
    let all = Clip {
        origin: at(0.0, 0.0, 0.0),
        ahead: [1.0, 0.0],
        depth: 1e4,
        width: 1e4,
    };
    assert!(
        plain == render(&[&s], Some(all)).unwrap(),
        "with the clip box"
    );
    // One translucent point more, out of the view: the points blended.
    let mut blended = s.clone();
    blended.point(at(5_000.0, 0.0, 0.0), [255, 255, 255, 100], 2.0);
    assert!(!GpuScene::new(&headless_device().unwrap().0, &blended).opaque);
    assert!(plain == render(&[&blended], None).unwrap(), "blended");
    // (The points and segments drawn as strips of two triangles, not as
    // lists of six corners: the same picture to the bit, checked once
    // with this scene against the renderer before, 2026-12-19; with the
    // other diagonal 8 pixels of 76 800 differed, where two segments
    // cross at one depth.)
    eprintln!("picture {:016x}", picture_hash(&plain));
}

/// A hash of a picture's bytes.
fn picture_hash(image: &[u8]) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    image.hash(&mut h);
    h.finish()
}

/// Draped ground: a flat patch of 32 m around the origin, red where it
/// has no picture, seen from straight above in 64 × 64 pixels.
mod draped {
    use super::*;
    use crate::drape::{self, CELLS, Drape, Draped, Limits, PatchMesh, Pixels, SIDE};

    /// The patch, `up` m high, its point `gone` left out.
    fn patch(up: f32, gone: Option<usize>) -> PatchMesh {
        let at = |k: usize| match k.checked_sub(SIDE * SIDE) {
            Some(low) => drape::edge(low / SIDE, low % SIDE),
            None => k,
        };
        let points = (0..drape::POINTS)
            .map(|k| {
                let (i, j) = (at(k) % SIDE, at(k) / SIDE);
                let low = if k < SIDE * SIDE { 0.0 } else { 1.0 };
                let half = CELLS as f32 / 2.0;
                Vertex {
                    position: [i as f32 - half, half - j as f32, up - low],
                    color: [255, 0, 0, 255],
                }
            })
            .collect();
        PatchMesh {
            points,
            triangles: gone.map(|g| drape::triangles(|k| at(k) == g)),
        }
    }

    /// Left half green, right half blue; a gap in the lower right quarter.
    fn picture() -> Pixels {
        let of = |k: usize| match (k % 8 < 4, k / 8 < 4) {
            (true, _) => [0, 255, 0, 255],
            (false, true) => [0, 0, 255, 255],
            (false, false) => [9, 9, 9, 0],
        };
        Pixels::new(8, (0..64).flat_map(of).collect()).unwrap()
    }

    fn above() -> Camera {
        Camera {
            // (The eye a hair to the south: north up.)
            yaw: -std::f64::consts::FRAC_PI_2,
            pitch: std::f64::consts::FRAC_PI_2 - 1e-4,
            exaggeration: 1.0,
            distance: 60.0,
            ..Camera::fit(&Bounds {
                min: [-16.0, -16.0, 0.0],
                max: [16.0, 16.0, 0.0],
            })
        }
    }

    /// Device and queue of `limits`; none without a graphics card.
    fn device(limits: wgpu::Limits) -> Option<(wgpu::Device, wgpu::Queue)> {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = crate::backends(d.backends);
        let instance = wgpu::Instance::new(d);
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        let wanted = wgpu::DeviceDescriptor {
            required_limits: limits,
            ..Default::default()
        };
        pollster::block_on(adapter.request_device(&wanted)).ok()
    }

    /// The colours at the middles of the four quarters: west to east, then
    /// north to south; and at the image's corner.
    fn seen(image: &[u8]) -> [[u8; 3]; 5] {
        [(26, 26), (37, 26), (26, 37), (37, 37), (1, 1)].map(|(x, y): (usize, usize)| {
            let k = 4 * (64 * y + x);
            [image[k], image[k + 1], image[k + 2]]
        })
    }

    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    fn draws_with(limits: wgpu::Limits) {
        let Some((device, queue)) = device(limits) else {
            eprintln!("no graphics card: not tested");
            return;
        };
        let limits = Limits::within(&device.limits(), false).unwrap();
        let mut renderer = Renderer::new(&device);
        let origin = [0.0; 3];
        let d = Drape::new(&device, &queue, &renderer, limits, origin).unwrap();
        let (pixels, whole) = (picture(), patch(0.0, None));
        let holed = patch(0.0, Some(SIDE * SIDE / 2));
        let (p, g) = d
            .upload(&device, &queue, &[&pixels], &[&whole, &holed])
            .unwrap();
        let mut image = |ground: &[Draped<'_>], layers: &[&GpuScene]| {
            let t = renderer.render_draped(
                &device,
                &queue,
                layers,
                Some((&d, ground)),
                &above(),
                [64, 64],
            );
            crate::read_back(&device, &queue, t).unwrap()
        };
        let draped = |patch, at, wide| Draped {
            patch,
            picture: Some((&p[0], at, wide)),
        };
        // The whole picture, north up; its gap shows the ground.
        let all = image(&[draped(&g[0], [0.0; 2], 1.0)], &[]);
        let [a, b, c, e, outside] = seen(&all);
        assert_eq!([a, b, c, e], [GREEN, BLUE, GREEN, RED]);
        assert_eq!(outside, BACKGROUND);
        // Its right upper quarter only.
        let part = image(&[draped(&g[0], [0.5, 0.0], 0.5)], &[]);
        assert_eq!(seen(&part)[..4], [BLUE; 4]);
        // No picture: the ground's own colours.
        let none = Draped {
            patch: &g[0],
            picture: None,
        };
        assert_eq!(seen(&image(&[none], &[]))[..4], [RED; 4]);
        // Without one of its points: a hole in the middle, no more.
        let hole = image(&[draped(&g[1], [0.0; 2], 1.0)], &[]);
        assert_eq!(seen(&hole)[..4], seen(&all)[..4]);
        // (North-east of the point: a whole cell is gone there.)
        let middle = 4 * (64 * 31 + 32);
        assert_eq!(hole[middle..middle + 3], BACKGROUND);
        // A surface above it is drawn over it, one below is not seen.
        for (z, over) in [(1.0, true), (-1.0, false)] {
            let mut s = Scene::new(origin);
            let w = [255; 4];
            s.triangle(
                [[-14.0, -14.0, z], [14.0, -14.0, z], [0.0, 14.0, z]],
                [w; 3],
            );
            let s = GpuScene::new(&device, &s);
            let i = image(&[none], &[&s]);
            let white = i[middle..middle + 3] == [255; 3];
            assert_eq!(white, over);
        }
    }

    #[test]
    fn ground_is_drawn_with_its_picture() {
        draws_with(wgpu::Limits::default());
    }

    /// As on a graphics card with small limits.
    #[test]
    fn ground_is_drawn_within_small_limits() {
        draws_with(wgpu::Limits::downlevel_defaults());
        let small = Limits::within(&wgpu::Limits::downlevel_defaults(), false).unwrap();
        let large = Limits::within(&wgpu::Limits::default(), false).unwrap();
        assert!(small.bytes < large.bytes && small.drawn < large.drawn);
        let none = wgpu::Limits {
            max_sampled_textures_per_shader_stage: 0,
            ..wgpu::Limits::downlevel_defaults()
        };
        assert!(Limits::within(&none, false).is_err());
    }

    /// More than the graphics card takes is an error, not a crash.
    #[test]
    fn what_the_graphics_card_does_not_take_is_said() {
        let Some((device, queue)) = device(wgpu::Limits::downlevel_defaults()) else {
            return;
        };
        let mut limits = Limits::within(&device.limits(), false).unwrap();
        let renderer = Renderer::new(&device);
        let side = 2 * limits.side;
        limits.side = side;
        let d = Drape::new(&device, &queue, &renderer, limits, [0.0; 3]).unwrap();
        let large = Pixels {
            side,
            levels: vec![vec![0; 4 * (side * side) as usize]],
        };
        assert!(d.upload(&device, &queue, &[&large], &[]).is_err());
        assert!(d.upload(&device, &queue, &[&picture()], &[]).is_ok());
        assert!(Pixels::new(3, vec![0; 36]).is_err());
    }

    /// The scenes are drawn as before, to the last bit.
    #[test]
    fn without_draped_ground_nothing_changes() {
        let Some((device, queue)) = device(wgpu::Limits::default()) else {
            return;
        };
        let mut s = Scene::new([0.0; 3]);
        s.triangle(
            [[-9.0, -9.0, 0.0], [9.0, -9.0, 0.0], [0.0, 9.0, 2.0]],
            [[90, 120, 60, 255]; 3],
        );
        s.polyline(&[[-12.0, 0.0, 1.0], [12.0, 3.0, 1.0]], [255; 4], 2.0);
        let g = GpuScene::new(&device, &s);
        let mut renderer = Renderer::new(&device);
        let limits = Limits::within(&device.limits(), false).unwrap();
        let d = Drape::new(&device, &queue, &renderer, limits, [0.0; 3]).unwrap();
        let size = [64, 64];
        let t = renderer.render(&device, &queue, &[&g], &above(), size);
        let before = crate::read_back(&device, &queue, t).unwrap();
        let ground = Some((&d, &[][..]));
        let t = renderer.render_draped(&device, &queue, &[&g], ground, &above(), size);
        assert!(before == crate::read_back(&device, &queue, t).unwrap());
    }
}
