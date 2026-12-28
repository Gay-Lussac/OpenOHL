// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The OpenOHL renderer (ADR-0006): lines, points and surfaces drawn with
//! wgpu into an offscreen texture, which the application shows in its
//! views (or saves, [`render_rgba`]).
//!
//! - A [`Scene`] is geometry in project coordinates (`f64`), stored on the
//!   GPU relative to the scene's origin as `f32`: millimetre precision over
//!   tens of kilometres, even with LV95 or UTM coordinates of millions of
//!   metres.
//! - Scenes are uploaded once ([`GpuScene`]) and drawn as layers in any
//!   combination ([`Renderer::render`]).
//! - A [`Camera`] orbits a target point: drag to turn, pan, zoom — and
//!   projects points to the screen for picking ([`Camera::project`]).
//!
//! - Large layers are split into chunks with levels of detail, culled and
//!   chosen by distance every frame ([`lod`]).
//! - Ground with pictures over it is drawn in a way of its own ([`drape`]).

mod backends;
pub mod drape;
pub mod lod;
pub mod pyramid;

pub use backends::backends;

use nalgebra::{Matrix4, Point3, Vector3};
use wgpu::util::DeviceExt;

/// Colour format of the offscreen texture. It can also be viewed as
/// [`wgpu::TextureFormat::Rgba8Unorm`] to read the sRGB-encoded bytes as
/// they are (as egui expects of its textures).
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Samples per pixel (anti-aliasing of thin lines).
const SAMPLES: u32 = 4;

/// One vertex: position relative to the scene origin, colour (sRGB, alpha).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    /// Position relative to the scene origin, m.
    pub position: [f32; 3],
    /// Colour, 0–255 sRGB and alpha.
    pub color: [u8; 4],
}

/// One line segment (drawn as a quad `width` pixels wide).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Segment {
    /// Start, relative to the scene origin.
    pub a: [f32; 3],
    /// End, relative to the scene origin.
    pub b: [f32; 3],
    /// Colour, 0–255 sRGB and alpha.
    pub color: [u8; 4],
    /// Width, pixels.
    pub width: f32,
}

/// One point (drawn as a square `size` pixels wide).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Dot {
    /// Position, relative to the scene origin.
    pub position: [f32; 3],
    /// Colour, 0–255 sRGB and alpha.
    pub color: [u8; 4],
    /// Size, pixels.
    pub size: f32,
}

/// Plan and height bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// Lowest x, y, z.
    pub min: [f64; 3],
    /// Highest x, y, z.
    pub max: [f64; 3],
}

impl Bounds {
    /// Centre.
    pub fn centre(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| 0.5 * (self.min[k] + self.max[k]))
    }

    /// Half the diagonal.
    pub fn radius(&self) -> f64 {
        let d = [0, 1, 2].map(|k| self.max[k] - self.min[k]);
        0.5 * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }

    fn add(&mut self, p: [f64; 3]) {
        for (k, v) in p.into_iter().enumerate() {
            self.min[k] = self.min[k].min(v);
            self.max[k] = self.max[k].max(v);
        }
    }
}

/// Geometry of one layer, in project coordinates.
#[derive(Debug, Clone)]
pub struct Scene {
    origin: [f64; 3],
    lines: Vec<Segment>,
    points: Vec<Dot>,
    triangles: Vec<Vertex>,
    /// Translucent triangles (a corner's alpha under 255): drawn after
    /// everything else without hiding what lies behind them (decided
    /// 2026-11-01: the structures and the lidar vanished under a field's
    /// surfaces).
    glass: Vec<Vertex>,
    bounds: Option<Bounds>,
}

impl Scene {
    /// An empty scene whose positions are stored relative to `origin`.
    pub fn new(origin: [f64; 3]) -> Self {
        Self {
            origin,
            lines: Vec::new(),
            points: Vec::new(),
            triangles: Vec::new(),
            glass: Vec::new(),
            bounds: None,
        }
    }

    fn vertex(&mut self, p: [f64; 3], color: [u8; 4]) -> Vertex {
        match &mut self.bounds {
            Some(b) => b.add(p),
            None => self.bounds = Some(Bounds { min: p, max: p }),
        }
        Vertex {
            position: [0, 1, 2].map(|k| (p[k] - self.origin[k]) as f32),
            color,
        }
    }

    /// A polyline, `width` pixels wide.
    pub fn polyline(&mut self, points: &[[f64; 3]], color: [u8; 4], width: f32) {
        for w in points.windows(2) {
            let (a, b) = (self.vertex(w[0], color), self.vertex(w[1], color));
            self.lines.push(Segment {
                a: a.position,
                b: b.position,
                color,
                width,
            });
        }
    }

    /// A point, `size` pixels wide.
    pub fn point(&mut self, p: [f64; 3], color: [u8; 4], size: f32) {
        let v = self.vertex(p, color);
        self.points.push(Dot {
            position: v.position,
            color,
            size,
        });
    }

    /// A triangle (one colour per corner); translucent when a corner's
    /// alpha is under 255.
    pub fn triangle(&mut self, corners: [[f64; 3]; 3], colors: [[u8; 4]; 3]) {
        let glass = colors.iter().any(|c| c[3] < 255);
        for (p, c) in corners.into_iter().zip(colors) {
            let v = self.vertex(p, c);
            if glass {
                self.glass.push(v);
            } else {
                self.triangles.push(v);
            }
        }
    }

    /// Bounds of everything added.
    pub fn bounds(&self) -> Option<Bounds> {
        self.bounds
    }

    /// The origin positions are relative to.
    pub fn origin(&self) -> [f64; 3] {
        self.origin
    }

    /// Number of lines, points and triangles.
    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.lines.len(),
            self.points.len(),
            (self.triangles.len() + self.glass.len()) / 3,
        )
    }
}

/// An orbit camera: looks at `target` from `distance` m away, turned by
/// `yaw` (from east, counter-clockwise) and tilted by `pitch` (above the
/// horizon), radians. z is up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Point looked at, project coordinates.
    pub target: [f64; 3],
    /// Distance from the target, m.
    pub distance: f64,
    /// Direction from the target to the eye in plan, radians from east.
    pub yaw: f64,
    /// Elevation of the eye above the target's horizon, radians.
    pub pitch: f64,
    /// Vertical field of view, radians.
    pub fov_y: f64,
    /// Vertical exaggeration of heights (1 = true scale).
    pub exaggeration: f64,
    /// Orthographic (parallel) projection: what lies in the plane through
    /// the target across the view is shown at one scale, whatever its
    /// distance; the view's height is what a perspective view shows at
    /// the target (`2 · distance · tan(fov_y / 2)`), so zooming changes
    /// it the same way.
    pub ortho: bool,
}

/// How far behind its target an orthographic camera stands, beyond its
/// distance (what is between the eye and the target is then not cut off
/// by the near plane), m.
const ORTHO_BACK: f64 = 10_000.0;

/// A box that clips what is drawn ([`Renderer::set_clip`]) and culled
/// ([`lod::Frustum::clipped`]): a vertical slab about a plane, `depth` m
/// before and behind it and `width` m either side of `origin` across, of
/// any height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clip {
    /// A point of the plane (its middle across), project coordinates.
    pub origin: [f64; 3],
    /// The plane's normal in plan (unit): the direction looked in.
    pub ahead: [f64; 2],
    /// Half the thickness, along `ahead`, m.
    pub depth: f64,
    /// Half the width, across, m.
    pub width: f64,
}

impl Clip {
    /// The direction across, to the right looking ahead.
    pub fn right(&self) -> [f64; 2] {
        [self.ahead[1], -self.ahead[0]]
    }

    /// How far ahead of the plane and right of `origin` plan point `p` is.
    pub fn local(&self, p: [f64; 2]) -> [f64; 2] {
        let d = [p[0] - self.origin[0], p[1] - self.origin[1]];
        let r = self.right();
        [
            d[0] * self.ahead[0] + d[1] * self.ahead[1],
            d[0] * r[0] + d[1] * r[1],
        ]
    }

    /// Whether `p` lies in the box.
    pub fn contains(&self, p: [f64; 3]) -> bool {
        let [a, o] = self.local([p[0], p[1]]);
        a.abs() <= self.depth && o.abs() <= self.width
    }

    /// The box's corners in plan: behind left, behind right, ahead
    /// right, ahead left.
    pub fn corners(&self) -> [[f64; 2]; 4] {
        let r = self.right();
        let at = |a: f64, o: f64| {
            [
                self.origin[0] + a * self.ahead[0] + o * r[0],
                self.origin[1] + a * self.ahead[1] + o * r[1],
            ]
        };
        let (d, w) = (self.depth, self.width);
        [at(-d, -w), at(-d, w), at(d, w), at(d, -w)]
    }

    /// Whether `bounds` meets the box (exact in plan: the separating axes
    /// of two rectangles).
    pub fn meets(&self, bounds: &Bounds) -> bool {
        // The box's axes: the bounds' corners all on one side.
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for x in [bounds.min[0], bounds.max[0]] {
            for y in [bounds.min[1], bounds.max[1]] {
                let l = self.local([x, y]);
                for k in 0..2 {
                    lo[k] = lo[k].min(l[k]);
                    hi[k] = hi[k].max(l[k]);
                }
            }
        }
        let half = [self.depth, self.width];
        if (0..2).any(|k| lo[k] > half[k] || hi[k] < -half[k]) {
            return false;
        }
        // The plan axes: the box's corners all on one side.
        let c = self.corners();
        (0..2).all(|k| {
            let (a, b) = c
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                    (a.min(p[k]), b.max(p[k]))
                });
            a <= bounds.max[k] && b >= bounds.min[k]
        })
    }
}

impl Camera {
    /// Looking at `bounds` from the south-west, from above.
    pub fn fit(bounds: &Bounds) -> Self {
        Self {
            target: bounds.centre(),
            distance: (bounds.radius() * 2.2).max(10.0),
            yaw: (-135f64).to_radians(),
            pitch: 35f64.to_radians(),
            fov_y: 45f64.to_radians(),
            exaggeration: 1.0,
            ortho: false,
        }
    }

    /// Unit vector from the target to the eye.
    fn backward(&self) -> [f64; 3] {
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        [cp * self.yaw.cos(), cp * self.yaw.sin(), sp]
    }

    /// Metres per pixel at the target in a view `height` pixels high
    /// (orthographic: everywhere in the planes across the view).
    pub fn metres_per_pixel(&self, height: f64) -> f64 {
        2.0 * self.distance * (0.5 * self.fov_y).tan() / height.max(1.0)
    }

    /// Eye position, project coordinates.
    pub fn eye(&self) -> [f64; 3] {
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        [
            self.target[0] + self.distance * cp * self.yaw.cos(),
            self.target[1] + self.distance * cp * self.yaw.sin(),
            self.target[2] + self.distance * sp,
        ]
    }

    /// Turns the camera: `dx`, `dy` in radians.
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        self.yaw -= dx;
        self.pitch = (self.pitch + dy).clamp(-1.5, 1.55);
    }

    /// Turns the camera as [`Camera::orbit`] does, but about `pivot` (a
    /// point under the cursor) instead of the target: the eye and the
    /// target turn about it together, so it stays where it is on the
    /// screen.
    pub fn orbit_about(&mut self, pivot: [f64; 3], dx: f64, dy: f64) {
        let pitch = self.pitch;
        self.orbit(dx, dy);
        let (dyaw, dpitch) = (-dx, self.pitch - pitch);
        // The target about the pivot: turned about the vertical by the
        // yaw, then about the (new) horizontal right axis by the pitch.
        let mut v = [0, 1, 2].map(|k| self.target[k] - pivot[k]);
        let (c, s) = (dyaw.cos(), dyaw.sin());
        v = [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]];
        let a = [-self.yaw.sin(), self.yaw.cos(), 0.0];
        // Rodrigues about `a` by −dpitch (raising the eye raises the pitch).
        let (c, s) = ((-dpitch).cos(), (-dpitch).sin());
        let axv = [
            a[1] * v[2] - a[2] * v[1],
            a[2] * v[0] - a[0] * v[2],
            a[0] * v[1] - a[1] * v[0],
        ];
        let adv: f64 = (0..3).map(|k| a[k] * v[k]).sum();
        v = [0, 1, 2].map(|k| v[k] * c + axv[k] * s + a[k] * adv * (1.0 - c));
        self.target = [0, 1, 2].map(|k| pivot[k] + v[k]);
    }

    /// Zooms by `factor` (< 1 closer) towards `towards` (a point under the
    /// cursor): the target moves towards it as the distance shrinks, so it
    /// stays where it is on the screen.
    pub fn zoom_towards(&mut self, towards: [f64; 3], factor: f64) {
        let before = self.distance;
        self.zoom(factor);
        let f = self.distance / before;
        // The eye scaled about `towards` (the direction kept): the target
        // with it.
        self.target = [0, 1, 2].map(|k| towards[k] + (self.target[k] - towards[k]) * f);
    }

    /// Moves the target by a drag of (`dx`, `dy`) pixels in a view `height`
    /// pixels high, in the screen plane.
    pub fn pan(&mut self, dx: f64, dy: f64, height: f64) {
        let m = 2.0 * self.distance * (0.5 * self.fov_y).tan() / height.max(1.0);
        let right = [-self.yaw.sin(), self.yaw.cos(), 0.0];
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        // Screen up: perpendicular to the view direction and to right.
        let up = [-sp * self.yaw.cos(), -sp * self.yaw.sin(), cp];
        for k in 0..3 {
            self.target[k] += m * (-dx * right[k] + dy * up[k]);
        }
    }

    /// Turns the view around the eye (first person): `dx`, `dy` in
    /// radians; the eye stays where it is, the target moves.
    pub fn look(&mut self, dx: f64, dy: f64) {
        let eye = self.eye();
        self.orbit(dx, -dy);
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        self.target = [
            eye[0] - self.distance * cp * self.yaw.cos(),
            eye[1] - self.distance * cp * self.yaw.sin(),
            eye[2] - self.distance * sp,
        ];
    }

    /// Moves the eye and the target together: `forward` and `right` along
    /// the ground in the direction of view, `up` vertically, metres.
    pub fn fly(&mut self, forward: f64, right: f64, up: f64) {
        let (c, s) = (self.yaw.cos(), self.yaw.sin());
        // Looking from the eye to the target: (−cos, −sin); right of it:
        // (−sin, cos).
        self.target[0] += -c * forward - s * right;
        self.target[1] += -s * forward + c * right;
        self.target[2] += up;
    }

    /// Zooms by `factor` (< 1 closer).
    pub fn zoom(&mut self, factor: f64) {
        self.distance = (self.distance * factor).clamp(0.5, 1e7);
    }

    fn view_proj_f64(&self, origin: [f64; 3], aspect: f64) -> Matrix4<f64> {
        let ex = self.exaggeration;
        // Heights scaled about the target, everything relative to origin.
        let rel = |p: [f64; 3]| {
            Point3::new(
                p[0] - origin[0],
                p[1] - origin[1],
                (p[2] - self.target[2]) * ex + self.target[2] - origin[2],
            )
        };
        // Orthographic: the eye far behind the target (nothing near is
        // cut off), the same view direction.
        let back = if self.ortho {
            self.distance + ORTHO_BACK
        } else {
            self.distance
        };
        let eye = {
            let b = self.backward();
            let e = [0, 1, 2].map(|k| self.target[k] + back * b[k]);
            Point3::new(e[0] - origin[0], e[1] - origin[1], e[2] - origin[2])
        };
        let view = Matrix4::look_at_rh(&eye, &rel(self.target), &Vector3::z());
        let near = (self.distance * 1e-3).max(0.05);
        let far = self.distance * 50.0 + 1e4;
        // wgpu clip space: depth 0–1.
        let f = 1.0 / (0.5 * self.fov_y).tan();
        let proj = if self.ortho {
            // Half the view's height at the target: distance · tan(fov / 2).
            let h = self.distance / f;
            let far = back + far;
            Matrix4::new(
                1.0 / (h * aspect),
                0.0,
                0.0,
                0.0,
                0.0,
                1.0 / h,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0 / (near - far),
                near / (near - far),
                0.0,
                0.0,
                0.0,
                1.0,
            )
        } else {
            Matrix4::new(
                f / aspect,
                0.0,
                0.0,
                0.0,
                0.0,
                f,
                0.0,
                0.0,
                0.0,
                0.0,
                far / (near - far),
                near * far / (near - far),
                0.0,
                0.0,
                -1.0,
                0.0,
            )
        };
        // Vertical exaggeration about the target height.
        let t = self.target[2] - origin[2];
        let scale = Matrix4::new(
            1.0,
            0.0,
            0.0,
            0.0, //
            0.0,
            1.0,
            0.0,
            0.0, //
            0.0,
            0.0,
            ex,
            t * (1.0 - ex), //
            0.0,
            0.0,
            0.0,
            1.0,
        );
        proj * view * scale
    }

    /// Screen position (pixels from the top left of a `size` view) and
    /// depth of a point, `None` behind the camera.
    pub fn project(&self, p: [f64; 3], size: [f64; 2]) -> Option<([f64; 2], f64)> {
        self.projector(size)(p)
    }

    /// The ray through screen position `at` (pixels from the top left of
    /// a `size` view): its start on the near plane and its unit direction,
    /// project coordinates (heights true, not exaggerated).
    pub fn ray(&self, at: [f64; 2], size: [f64; 2]) -> Option<([f64; 3], [f64; 3])> {
        let m = self.view_proj_f64(self.target, size[0] / size[1].max(1.0));
        let inv = m.try_inverse()?;
        let (x, y) = (at[0] / size[0] * 2.0 - 1.0, 1.0 - at[1] / size[1] * 2.0);
        let t = self.target;
        let point = |depth: f64| {
            let v = inv * nalgebra::Vector4::new(x, y, depth, 1.0);
            (v.w.abs() > 1e-12).then(|| [v.x / v.w + t[0], v.y / v.w + t[1], v.z / v.w + t[2]])
        };
        let (a, b) = (point(0.0)?, point(0.5)?);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        (n > 1e-12).then(|| (a, d.map(|v| v / n)))
    }

    /// Whether anything in the box between `lo` and `hi` lies before the
    /// camera, where [`Camera::projector`] gives it a place: false when
    /// all its corners are behind (so is what it holds: what lies behind
    /// a plane is).
    pub fn sees_of(&self, size: [f64; 2], lo: [f64; 3], hi: [f64; 3]) -> bool {
        let m = self.view_proj_f64(self.target, size[0] / size[1].max(1.0));
        let t = self.target;
        (0..8).any(|k| {
            let p = [0, 1, 2].map(|i| if k >> i & 1 == 0 { lo[i] } else { hi[i] } - t[i]);
            let w = m[(3, 0)] * p[0] + m[(3, 1)] * p[1] + m[(3, 2)] * p[2] + m[(3, 3)];
            // (Not a number: looked at.)
            w > 1e-9 || w.is_nan()
        })
    }

    /// [`Camera::project`] for many points: the matrix is made once. The
    /// depth is the distance from the eye along the view (orthographic:
    /// from the eye's plane through [`Camera::eye`]; points behind it
    /// are still shown, at a negative depth).
    pub fn projector(&self, size: [f64; 2]) -> impl Fn([f64; 3]) -> Option<([f64; 2], f64)> {
        let m = self.view_proj_f64(self.target, size[0] / size[1].max(1.0));
        let t = self.target;
        let (ortho, b, d) = (self.ortho, self.backward(), self.distance);
        move |p| {
            let v = m * nalgebra::Vector4::new(p[0] - t[0], p[1] - t[1], p[2] - t[2], 1.0);
            if v.w <= 1e-9 {
                return None;
            }
            let (x, y) = (v.x / v.w, v.y / v.w);
            let depth = if ortho {
                d - (0..3).map(|k| (p[k] - t[k]) * b[k]).sum::<f64>()
            } else {
                v.w
            };
            Some((
                [(x + 1.0) * 0.5 * size[0], (1.0 - y) * 0.5 * size[1]],
                depth,
            ))
        }
    }
}

/// A scene on the GPU.
#[derive(Debug)]
pub struct GpuScene {
    origin: [f64; 3],
    /// Each part in buffers no larger than the device allows.
    lines: Vec<(wgpu::Buffer, u32)>,
    points: Vec<(wgpu::Buffer, u32)>,
    triangles: Vec<(wgpu::Buffer, u32)>,
    glass: Vec<(wgpu::Buffer, u32)>,
    /// Whether every point is opaque (drawn without blending: the same
    /// colours).
    opaque: bool,
}

impl GpuScene {
    /// Segments, points and triangles on the GPU.
    pub fn counts(&self) -> (u32, u32, u32) {
        let n = |b: &Vec<(wgpu::Buffer, u32)>| b.iter().map(|b| b.1).sum::<u32>();
        (
            n(&self.lines),
            n(&self.points),
            (n(&self.triangles) + n(&self.glass)) / 3,
        )
    }

    /// Bytes on the GPU.
    pub fn bytes(&self) -> u64 {
        [&self.lines, &self.points, &self.triangles, &self.glass]
            .into_iter()
            .flatten()
            .map(|(b, _)| b.size())
            .sum()
    }

    /// Buffers on the GPU: the draw calls it takes.
    pub fn buffers(&self) -> usize {
        self.lines.len() + self.points.len() + self.triangles.len() + self.glass.len()
    }

    /// Uploads a scene, each part split into buffers the device accepts
    /// (whole triangles in each).
    pub fn new(device: &wgpu::Device, scene: &Scene) -> Self {
        let max = device.limits().max_buffer_size.min(1 << 30) as usize;
        Self {
            origin: scene.origin,
            lines: buffer_pieces(device, &scene.lines, "lines", 1, max),
            points: buffer_pieces(device, &scene.points, "points", 1, max),
            triangles: buffer_pieces(device, &scene.triangles, "triangles", 3, max),
            glass: buffer_pieces(device, &scene.glass, "glass", 3, max),
            opaque: scene.points.iter().all(|p| p.color[3] == 255),
        }
    }
}

struct Targets {
    size: [u32; 2],
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    color: wgpu::Texture,
    view: wgpu::TextureView,
}

/// `v` in buffers of at most `max` bytes, each a multiple of `unit`
/// elements.
fn buffer_pieces<T: bytemuck::Pod>(
    device: &wgpu::Device,
    v: &[T],
    label: &str,
    unit: usize,
    max: usize,
) -> Vec<(wgpu::Buffer, u32)> {
    let per = ((max / std::mem::size_of::<T>().max(1)) / unit * unit).max(unit);
    v.chunks(per)
        .map(|c| {
            (
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(c),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                c.len() as u32,
            )
        })
        .collect()
}

/// Draws scenes into an offscreen colour texture.
pub struct Renderer {
    /// Without the clip box and with it: surfaces, points, segments,
    /// translucent triangles, points all opaque.
    pipelines: [[wgpu::RenderPipeline; 5]; 2],
    uniform: wgpu::Buffer,
    /// Of the uniforms' bind group.
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    targets: Option<Targets>,
    clip: Option<Clip>,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer").finish_non_exhaustive()
    }
}

/// Bytes of the uniforms: the view-projection matrix, the viewport, the
/// clip box ([`Clip`]).
const UNIFORM_BYTES: u64 = 112;

/// Background colour (sRGB).
pub const BACKGROUND: [u8; 3] = [24, 28, 34];

impl Renderer {
    /// Creates the pipelines.
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ohl-render"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("uniforms"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ohl-render"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // Two sets: without the clip box (no fragment discarded, which
        // keeps the GPU's early depth test) and with it.
        let set = |clipped: bool| {
            let pipeline = |entry: &str,
                            layout: wgpu::VertexBufferLayout<'_>,
                            bias: i32,
                            write: bool,
                            blend: bool| {
                // Points and segments: a quad per instance, as a strip.
                let quad = entry == "vs_point" || entry == "vs_line";
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("ohl-render"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        buffers: &[Some(layout)],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(if clipped { "fs_main" } else { "fs_plain" }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: COLOR_FORMAT,
                            blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: if quad {
                            wgpu::PrimitiveTopology::TriangleStrip
                        } else {
                            wgpu::PrimitiveTopology::TriangleList
                        },
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(write),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        // Surfaces pushed back a little: lines on them stay visible.
                        bias: wgpu::DepthBiasState {
                            constant: bias,
                            slope_scale: if bias != 0 { 1.0 } else { 0.0 },
                            clamp: 0.0,
                        },
                    }),
                    multisample: wgpu::MultisampleState {
                        count: SAMPLES,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
            };
            const VERTEX: [wgpu::VertexAttribute; 2] =
                wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];
            const DOT: [wgpu::VertexAttribute; 3] =
                wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32];
            let vertices = || wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX,
            };
            let dots = || wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Dot>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &DOT,
            };
            let surface = pipeline("vs_surface", vertices(), 2, true, true);
            // Translucent triangles: tested against the depth, never writing it.
            let glass = pipeline("vs_surface", vertices(), 2, false, true);
            let points = pipeline("vs_point", dots(), 0, true, true);
            let lines = pipeline(
                "vs_line",
                wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Segment>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32
                    ],
                },
                0,
                true,
                true,
            );
            // Points all opaque: not blended (the same colours), so the GPU
            // draws only those in front.
            let opaque = pipeline("vs_point", dots(), 0, true, false);
            [surface, points, lines, glass, opaque]
        };
        Self {
            pipelines: [set(false), set(true)],
            uniform,
            layout,
            bind_group,
            targets: None,
            clip: None,
        }
    }

    /// Draws only what lies in `clip` from the next [`Renderer::render`]
    /// on (`None`: everything): every fragment of a surface, line or
    /// point outside the box is left out, so what crosses its sides is
    /// cut exactly there.
    pub fn set_clip(&mut self, clip: Option<Clip>) {
        self.clip = clip;
    }

    fn targets(&mut self, device: &wgpu::Device, size: [u32; 2]) -> &Targets {
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            let texture = |format: wgpu::TextureFormat, samples, usage| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("ohl-render"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    // The colour texture can also be read as plain bytes
                    // (sRGB-encoded values; egui takes those).
                    view_formats: if format == COLOR_FORMAT {
                        &[wgpu::TextureFormat::Rgba8Unorm]
                    } else {
                        &[]
                    },
                })
            };
            let color = texture(
                COLOR_FORMAT,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
            );
            let view = |t: &wgpu::Texture| t.create_view(&Default::default());
            self.targets = Some(Targets {
                size,
                msaa: view(&texture(
                    COLOR_FORMAT,
                    SAMPLES,
                    wgpu::TextureUsages::RENDER_ATTACHMENT,
                )),
                depth: view(&texture(
                    DEPTH_FORMAT,
                    SAMPLES,
                    wgpu::TextureUsages::RENDER_ATTACHMENT,
                )),
                view: view(&color),
                color,
            });
        }
        self.targets.as_ref().expect("made above")
    }

    /// Draws `layers` (surfaces first, then points, then lines, then the
    /// translucent triangles) seen by
    /// `camera` into a `size` texture and returns it.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: &[&GpuScene],
        camera: &Camera,
        size: [u32; 2],
    ) -> &wgpu::Texture {
        self.render_draped(device, queue, layers, None, camera, size)
    }

    /// [`Self::render`] with `ground` first ([`drape`]), whose points are
    /// relative to the same origin as those of the layers. Not with a clip
    /// box ([`Self::set_clip`]): then the ground is left out.
    pub fn render_draped(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: &[&GpuScene],
        ground: Option<(&drape::Drape, &[drape::Draped<'_>])>,
        camera: &Camera,
        size: [u32; 2],
    ) -> &wgpu::Texture {
        let ground = ground.filter(|_| self.clip.is_none());
        let size = [size[0].max(1), size[1].max(1)];
        let aspect = f64::from(size[0]) / f64::from(size[1]);
        let mut encoder = device.create_command_encoder(&Default::default());
        // One origin per frame: the first layer's (all layers of a model
        // share it).
        let of_ground = ground.map(|g| g.0.origin);
        let origin = layers.first().map(|l| l.origin).or(of_ground);
        let origin = origin.unwrap_or(camera.target);
        let m = camera.view_proj_f64(origin, aspect);
        let mut data = [0f32; UNIFORM_BYTES as usize / 4];
        for (k, v) in m.iter().enumerate() {
            data[k] = *v as f32;
        }
        data[16] = size[0] as f32;
        data[17] = size[1] as f32;
        // The clip box: its origin relative to the scene's, on (1), its
        // direction ahead, half depth and half width.
        if let Some(c) = &self.clip {
            data[20] = (c.origin[0] - origin[0]) as f32;
            data[21] = (c.origin[1] - origin[1]) as f32;
            data[22] = 1.0;
            data[24] = c.ahead[0] as f32;
            data[25] = c.ahead[1] as f32;
            data[26] = c.depth as f32;
            data[27] = c.width as f32;
        }
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        if let Some((drape, all)) = ground {
            drape.prepare(queue, all);
        }
        self.targets(device, size);
        let (pipelines, bind_group) = (&self.pipelines, &self.bind_group);
        let targets = self.targets.as_ref().expect("made above");
        {
            let bg = BACKGROUND.map(|c| {
                let c = f64::from(c) / 255.0;
                // sRGB → linear for the clear colour.
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ohl-render"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.msaa,
                    resolve_target: Some(&targets.view),
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: bg[0],
                            g: bg[1],
                            b: bg[2],
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, bind_group, &[]);
            if let Some((drape, all)) = ground {
                drape.draw(&mut pass, all);
            }
            let set = &pipelines[usize::from(self.clip.is_some())];
            for k in 0..4 {
                let mut current = None;
                for layer in layers {
                    let (part, p) = match k {
                        0 => (&layer.triangles, 0),
                        1 => (&layer.points, if layer.opaque { 4 } else { 1 }),
                        2 => (&layer.lines, 2),
                        _ => (&layer.glass, 3),
                    };
                    if part.is_empty() {
                        continue;
                    }
                    if current != Some(p) {
                        pass.set_pipeline(&set[p]);
                        current = Some(p);
                    }
                    for (buffer, n) in part {
                        pass.set_vertex_buffer(0, buffer.slice(..));
                        if k == 0 || k == 3 {
                            pass.draw(0..*n, 0..1);
                        } else {
                            // A quad per point or segment instance: a strip
                            // of two triangles.
                            pass.draw(0..4, 0..*n);
                        }
                    }
                }
            }
        }
        queue.submit([encoder.finish()]);
        &self.targets.as_ref().expect("made above").color
    }
}

/// A device without a window (tests, image export), `Err` when no GPU
/// adapter is available.
pub fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends(descriptor.backends);
    let instance = wgpu::Instance::new(descriptor);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::default(),
        ..Default::default()
    }))
    .map_err(|e| format!("no GPU adapter: {e}"))?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .map_err(|e| format!("no GPU device: {e}"))
}

/// Renders layers headless and returns the image as RGBA rows (sRGB),
/// `width × height`.
pub fn render_rgba(
    scenes: &[&Scene],
    camera: &Camera,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    render_rgba_clipped(scenes, camera, width, height, None)
}

/// [`render_rgba`] of only what lies in `clip` ([`Renderer::set_clip`]).
pub fn render_rgba_clipped(
    scenes: &[&Scene],
    camera: &Camera,
    width: u32,
    height: u32,
    clip: Option<Clip>,
) -> Result<Vec<u8>, String> {
    let (device, queue) = headless_device()?;
    let gpu: Vec<GpuScene> = scenes.iter().map(|s| GpuScene::new(&device, s)).collect();
    let refs: Vec<&GpuScene> = gpu.iter().collect();
    let mut renderer = Renderer::new(&device);
    renderer.set_clip(clip);
    let texture = renderer.render(&device, &queue, &refs, camera, [width, height]);
    read_back(&device, &queue, texture)
}

/// The image drawn, as RGBA rows (sRGB).
fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Vec<u8>, String> {
    let (width, height) = (texture.width(), texture.height());
    // Rows padded to 256 bytes for the copy.
    let row = (4 * width).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("GPU: {e}"))?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("readback: {e}"))?;
    let data = slice
        .get_mapped_range()
        .map_err(|e| format!("readback: {e}"))?;
    let mut out = Vec::with_capacity((4 * width * height) as usize);
    for y in 0..height {
        let start = (y * row) as usize;
        out.extend_from_slice(&data[start..start + 4 * width as usize]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
