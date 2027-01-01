// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The electric field of the line (roadmap O18 step 5; built, in active
//! development, not approved yet; decided 2026-10-29: "E field comes after
//! this").
//!
//! **Charges.** From the cross-section where they are (decided
//! 2026-10-31: from the span's mean cross-section they read the field 3–4 %
//! low where the wires hang lowest, against hvlbuzz): the potential
//! coefficients of the line parameters (a perfectly conducting earth, air
//! of permittivity \\( \varepsilon_0 \\)) and the voltages to earth — each
//! phase its system's voltage between phases over \\( \sqrt 3 \\) at its
//! phase angle, the earth wires at zero — give the charge per metre of
//! every wire, \\( q = P^{-1} V \\) (a bundle as its equivalent wire, the
//! charge shared equally by its subconductors). 2D: of the profile's or
//! point's own cross-section; 3D: each span in [`STRETCHES`] stretches,
//! each at the charges of the cross-section at its middle. The table of
//! charges per wire and the jumpers: the span's mean cross-section.
//!
//! **3D** ([`Model::ThreeD`]): every wire as solved, a bundle
//! subconductor by subconductor, and the jumpers (at their phase's
//! charge per metre), as straight pieces of uniform charge; the field of a
//! piece in closed form ([`segment_field`]). The ground, by default: a
//! tiled conducting floor following the terrain, its tiles' charges solved
//! with the wires' (a dense LU, [`floor_bytes`]), and with the structures'
//! steel when asked ([`SteelMember`], pieces held at zero potential); or,
//! the faster choice, at every point a plane fitted to the terrain under
//! it ([`Settings::ground_radius`]) and the images of all charges in it
//! (decided 2026-10-29: exact for level or evenly sloping ground — a
//! simplification on uneven ground). **2D** ([`Model::TwoD`]): the cross-section's wires as
//! infinite line charges over level ground at the cross-section.
//!
//! Reported: the rms of the vector
//! \\( E = \sqrt{|E_x|^2 + |E_y|^2 + |E_z|^2} \\), kV/m; systems of
//! different frequencies added as \\( \sqrt{\sum_f E_f^2} \\). DC systems
//! left out (a static field and space charge: another calculation).
//! **Not modelled**: the structures unless their steel is asked for
//! (earthed steel lowers the field near them), trees, buildings and people (objects at earth potential
//! shield the field: conservative away from them, not at their tops),
//! the ground's resistivity (the earth a perfect conductor at power
//! frequency). A limit is optional input (kV/m), never built in.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::atomic::Ordering;

use nalgebra::{Complex, DVector};
use ohl_core::geometry::vec3::dist;
use ohl_core::text::csv_field;
use ohl_line::electrical::SystemKind;
use serde::{Deserialize, Serialize};

use crate::cross_section::{self, Asked, Axis, CrossSection, PhaseData, Sources, StationAt};
use crate::earth::EPS0;
use crate::field_views::{self, CutValues, VolumeBox, VolumeValues, compute_all};
use crate::magnetic::{self, GivenPoint, Model, Progress, StationSpec};
use crate::matrices::{self, Wire};
use crate::parameters::{CircuitKey, DEFAULT_FREQUENCY_HZ};
use crate::written::Written;

/// A complex number.
pub type C = Complex<f64>;

/// \\( 1/(4\pi\varepsilon_0) \\), m/F.
const K: f64 = 1.0 / (4.0 * PI * EPS0);

// ---------------------------------------------------------------------------
// The closed forms.

/// The field at `p` of a charge of 1 C/m spread evenly along the straight
/// piece from `a` to `b`, V/m:
///
/// \\[ \vec E = \frac{1}{4\pi\varepsilon_0} \left(
///     \frac{\vec d}{\rho^2}\left(\frac{L - t}{|\vec r_b|} + \frac{t}{|\vec r_a|}\right)
///     + \hat u \left(\frac{1}{|\vec r_b|} - \frac{1}{|\vec r_a|}\right) \right) \\]
///
/// with \\( \hat u \\) the piece's direction, \\( L \\) its length,
/// \\( t = (p - a)\cdot\hat u \\), \\( \vec d \\) the perpendicular from the
/// piece's line to \\( p \\) of length \\( \rho \\), \\( \vec r_a = p - a \\),
/// \\( \vec r_b = p - b \\) (Coulomb's law integrated along the piece).
/// Zero on the piece's line and for a piece of no length.
pub fn segment_field(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> [f64; 3] {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2]).sqrt();
    if len < 1e-12 {
        return [0.0; 3];
    }
    let u = ab.map(|x| x / len);
    let ra = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let rb = [p[0] - b[0], p[1] - b[1], p[2] - b[2]];
    let t = ra[0] * u[0] + ra[1] * u[1] + ra[2] * u[2];
    let d = [ra[0] - t * u[0], ra[1] - t * u[1], ra[2] - t * u[2]];
    let rho2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if rho2 < 1e-18 {
        return [0.0; 3];
    }
    let ia = 1.0 / (ra[0] * ra[0] + ra[1] * ra[1] + ra[2] * ra[2]).sqrt();
    let ib = 1.0 / (rb[0] * rb[0] + rb[1] * rb[1] + rb[2] * rb[2]).sqrt();
    let perp = ((len - t) * ib + t * ia) / rho2;
    let axial = ib - ia;
    std::array::from_fn(|k| K * (d[k] * perp + u[k] * axial))
}

/// The field at `(y, z)` of a charge of 1 C/m on an infinite line along x
/// through `(yk, zk)` and its image at `(yk, −zk)` in level ground at
/// z = 0, V/m: \\( \frac{1}{2\pi\varepsilon_0}\left(\frac{\vec r}{r^2} -
/// \frac{\vec r'}{r'^2}\right) \\). Returns (E_y, E_z).
pub fn line_field(yk: f64, zk: f64, y: f64, z: f64) -> [f64; 2] {
    let k = 2.0 * K;
    let (dy, dz) = (y - yk, z - zk);
    let (iy, iz) = (y - yk, z + zk);
    let r2 = (dy * dy + dz * dz).max(1e-18);
    let i2 = (iy * iy + iz * iz).max(1e-18);
    [k * (dy / r2 - iy / i2), k * (dz / r2 - iz / i2)]
}

/// The rms of a phasor vector, V/m.
fn rms(e: &[C]) -> f64 {
    e.iter().map(|c| c.norm_sqr()).sum::<f64>().sqrt()
}

// ---------------------------------------------------------------------------
// The 3D model.

/// A polyline of uniform charge per metre.
#[derive(Debug, Clone, Default)]
struct Poly {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
    ux: Vec<f64>,
    uy: Vec<f64>,
    uz: Vec<f64>,
    len: Vec<f64>,
    charge: C,
}

impl Poly {
    /// The potential at `p` of the pieces (per C/m), V:
    /// \\( \frac{1}{4\pi\varepsilon_0}\left(\operatorname{asinh}\frac{L - t}{\rho}
    /// + \operatorname{asinh}\frac{t}{\rho}\right) \\) per piece.
    fn potential(&self, p: [f64; 3]) -> f64 {
        let mut sum = 0.0;
        for k in 0..self.len.len() {
            let (rx, ry, rz) = (p[0] - self.x[k], p[1] - self.y[k], p[2] - self.z[k]);
            let (ux, uy, uz) = (self.ux[k], self.uy[k], self.uz[k]);
            let t = rx * ux + ry * uy + rz * uz;
            let rho = (rx * rx + ry * ry + rz * rz - t * t).max(1e-12).sqrt();
            sum += ((self.len[k] - t) / rho).asinh() + (t / rho).asinh();
        }
        K * sum
    }

    fn new(points: &[[f64; 3]], charge: C) -> Self {
        let mut p = Poly {
            charge,
            ..Default::default()
        };
        for q in points {
            p.x.push(q[0]);
            p.y.push(q[1]);
            p.z.push(q[2]);
        }
        for w in points.windows(2) {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let u = if l < 1e-12 {
                [0.0; 3]
            } else {
                d.map(|x| x / l)
            };
            p.ux.push(u[0]);
            p.uy.push(u[1]);
            p.uz.push(u[2]);
            p.len.push(if l < 1e-12 { 0.0 } else { l });
        }
        p
    }

    /// \\( \sum \\) of [`segment_field`] over the pieces at `p` (per C/m),
    /// each vertex's distance computed once.
    fn field(&self, p: [f64; 3], inv: &mut Vec<f64>) -> [f64; 3] {
        inv.clear();
        for k in 0..self.x.len() {
            let (dx, dy, dz) = (p[0] - self.x[k], p[1] - self.y[k], p[2] - self.z[k]);
            inv.push(1.0 / (dx * dx + dy * dy + dz * dz).sqrt());
        }
        let (mut sx, mut sy, mut sz) = (0.0, 0.0, 0.0);
        for k in 0..self.len.len() {
            let (rx, ry, rz) = (p[0] - self.x[k], p[1] - self.y[k], p[2] - self.z[k]);
            let (ux, uy, uz) = (self.ux[k], self.uy[k], self.uz[k]);
            let t = rx * ux + ry * uy + rz * uz;
            let (dx, dy, dz) = (rx - t * ux, ry - t * uy, rz - t * uz);
            let rho2 = dx * dx + dy * dy + dz * dz;
            if rho2 < 1e-18 || self.len[k] == 0.0 {
                continue;
            }
            let perp = ((self.len[k] - t) * inv[k + 1] + t * inv[k]) / rho2;
            let axial = inv[k + 1] - inv[k];
            sx += dx * perp + ux * axial;
            sy += dy * perp + uy * axial;
            sz += dz * perp + uz * axial;
        }
        [sx * K, sy * K, sz * K]
    }
}

/// The ground under a point as a plane: a point of it and its unit
/// normal (upward).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundPlane {
    /// A point of the plane.
    pub point: [f64; 3],
    /// Its unit normal, upward.
    pub normal: [f64; 3],
}

impl GroundPlane {
    /// The mirror image of `p` in the plane.
    pub fn mirror(&self, p: [f64; 3]) -> [f64; 3] {
        let n = self.normal;
        let h = (p[0] - self.point[0]) * n[0]
            + (p[1] - self.point[1]) * n[1]
            + (p[2] - self.point[2]) * n[2];
        [
            p[0] - 2.0 * h * n[0],
            p[1] - 2.0 * h * n[1],
            p[2] - 2.0 * h * n[2],
        ]
    }

    /// The mirror image of a vector.
    pub(crate) fn reflect(&self, v: [f64; 3]) -> [f64; 3] {
        let n = self.normal;
        let h = v[0] * n[0] + v[1] * n[1] + v[2] * n[2];
        [
            v[0] - 2.0 * h * n[0],
            v[1] - 2.0 * h * n[1],
            v[2] - 2.0 * h * n[2],
        ]
    }

    /// The plane through the ground at (x, y) fitted over `radius`: the
    /// elevation there and the slopes from the elevations `radius` either
    /// side in x and in y.
    pub fn fitted(ground: &dyn Fn(f64, f64) -> f64, x: f64, y: f64, radius: f64) -> Self {
        let z = ground(x, y);
        let r = radius.max(1e-3);
        let gx = (ground(x + r, y) - ground(x - r, y)) / (2.0 * r);
        let gy = (ground(x, y + r) - ground(x, y - r)) / (2.0 * r);
        let n = [-gx, -gy, 1.0];
        let l = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
        Self {
            point: [x, y, z],
            normal: n.map(|c| c / l),
        }
    }
}

/// The line's charges in 3D as straight pieces, by frequency.
#[derive(Debug, Clone, Default)]
pub struct Charges3d {
    groups: Vec<(f64, Vec<Poly>)>,
    /// The structures' earthed steel ([`Settings::steel`]) in pieces of at
    /// most [`STEEL_PIECE`]: solved with each tiled floor it stands on.
    steel: Vec<SteelPiece>,
    /// The structures with equipment, which is not in the steel
    /// ([`Settings::equipment_left_out`]).
    equipped: Vec<EquippedStructure>,
    /// Those of them on a floor solved so far.
    met: std::sync::Arc<std::sync::Mutex<std::collections::BTreeSet<usize>>>,
}

/// A structure with equipment fixed to it (`[[equipment]]` of its type):
/// the boxes are not solved with its steel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquippedStructure {
    /// The structure.
    pub structure: String,
    /// Its place in plan, m.
    pub at: [f64; 2],
}

/// An earthed steel member of a structure (decided 2026-10-31: the steel
/// near the pylons, off by default): its axis (structure's members as
/// placed, m) and its radius (half its section's width, m).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteelMember {
    /// The structure.
    pub structure: String,
    /// Its axis, a polyline.
    pub points: Vec<[f64; 3]>,
    /// Its radius, m.
    pub radius: f64,
}

/// The longest piece of steel solved for one charge, m: a member is cut
/// into pieces no longer (its charge varies along it, most at its ends).
pub const STEEL_PIECE: f64 = 3.0;

/// A straight piece of earthed steel with its radius.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SteelPiece {
    a: [f64; 3],
    b: [f64; 3],
    radius: f64,
}

impl SteelPiece {
    fn mid(&self) -> [f64; 3] {
        std::array::from_fn(|k| 0.5 * (self.a[k] + self.b[k]))
    }

    /// Where its potential is held at zero: on its surface at its middle
    /// (a radius off its axis, across it and level when it can be).
    fn surface(&self) -> [f64; 3] {
        let d: [f64; 3] = std::array::from_fn(|k| self.b[k] - self.a[k]);
        // Across: d × z, else (a vertical piece) along x.
        let mut n = [d[1], -d[0], 0.0];
        let l = (n[0] * n[0] + n[1] * n[1]).sqrt();
        if l < 1e-9 {
            n = [1.0, 0.0, 0.0];
        } else {
            n = n.map(|x| x / l);
        }
        let m = self.mid();
        std::array::from_fn(|k| m[k] + self.radius * n[k])
    }

    /// The potential at `p` of 1 C/m along it, V (the distance at least its
    /// radius: a thin wire).
    fn potential(&self, p: [f64; 3]) -> f64 {
        let d: [f64; 3] = std::array::from_fn(|k| self.b[k] - self.a[k]);
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len < 1e-9 {
            return 0.0;
        }
        let u = d.map(|x| x / len);
        let r: [f64; 3] = std::array::from_fn(|k| p[k] - self.a[k]);
        let t = r[0] * u[0] + r[1] * u[1] + r[2] * u[2];
        let rho = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2] - t * t)
            .max(0.0)
            .sqrt()
            .max(self.radius);
        K * (((len - t) / rho).asinh() + (t / rho).asinh())
    }
}

/// `members` cut into pieces of at most [`STEEL_PIECE`].
fn steel_pieces(members: &[SteelMember]) -> Vec<SteelPiece> {
    let mut out = Vec::new();
    for m in members {
        for w in m.points.windows(2) {
            let d: [f64; 3] = std::array::from_fn(|k| w[1][k] - w[0][k]);
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len < 1e-6 {
                continue;
            }
            let n = (len / STEEL_PIECE).ceil().max(1.0) as usize;
            for i in 0..n {
                let at = |f: f64| std::array::from_fn(|k| w[0][k] + f * d[k]);
                out.push(SteelPiece {
                    a: at(i as f64 / n as f64),
                    b: at((i + 1) as f64 / n as f64),
                    radius: m.radius.max(0.005),
                });
            }
        }
    }
    out
}

impl Charges3d {
    fn push(&mut self, frequency_hz: f64, points: &[[f64; 3]], charge: C) {
        if points.len() < 2 {
            return;
        }
        let poly = Poly::new(points, charge);
        match self.groups.iter_mut().find(|g| g.0 == frequency_hz) {
            Some(g) => g.1.push(poly),
            None => self.groups.push((frequency_hz, vec![poly])),
        }
    }

    /// Per frequency, the field of the charges alone at `p` (no images).
    fn sums(&self, p: [f64; 3], inv: &mut Vec<f64>) -> Vec<[C; 3]> {
        self.groups
            .iter()
            .map(|(_, polys)| {
                let mut e = [C::new(0.0, 0.0); 3];
                for poly in polys {
                    let f = poly.field(p, inv);
                    for k in 0..3 {
                        e[k] += poly.charge * f[k];
                    }
                }
                e
            })
            .collect()
    }

    /// E (rms) at `p` with the charges' images in `plane`, V/m. The
    /// images' field at `p` is the charges' field at the mirror point,
    /// mirrored back (a reflection keeps distances): with the opposite
    /// sign.
    pub fn field(&self, p: [f64; 3], plane: &GroundPlane) -> f64 {
        let mut inv = Vec::new();
        let direct = self.sums(p, &mut inv);
        let mirror = self.sums(plane.mirror(p), &mut inv);
        let mut sum = 0.0;
        for (d, m) in direct.iter().zip(&mirror) {
            let re = plane.reflect([m[0].re, m[1].re, m[2].re]);
            let im = plane.reflect([m[0].im, m[1].im, m[2].im]);
            let e: [C; 3] = std::array::from_fn(|k| d[k] - C::new(re[k], im[k]));
            let r = rms(&e);
            sum += r * r;
        }
        sum.sqrt()
    }

    /// Every straight piece (start, end).
    pub fn segments(&self) -> Vec<[[f64; 3]; 2]> {
        self.groups
            .iter()
            .flat_map(|g| &g.1)
            .flat_map(|p| {
                (0..p.len.len()).map(move |k| {
                    [
                        [p.x[k], p.y[k], p.z[k]],
                        [p.x[k + 1], p.y[k + 1], p.z[k + 1]],
                    ]
                })
            })
            .collect()
    }

    /// The number of straight pieces.
    pub fn count(&self) -> usize {
        self.groups
            .iter()
            .flat_map(|g| &g.1)
            .map(|p| p.len.len())
            .sum()
    }
}

// ---------------------------------------------------------------------------
// Inputs.

/// The voltage of a circuit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CircuitVoltage {
    /// The circuit: its name, or its system's id (`*`: every circuit).
    pub circuit: String,
    /// Voltage between phases, kV (rms); the phases at a third of it
    /// times \\( \sqrt 3 \\) to earth.
    pub kv: f64,
}

/// What to compute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// 3D or 2D.
    pub model: Model,
    /// The circuits' voltages; a circuit not given: its system's nominal
    /// voltage (said: an ordinance may ask the highest operating voltage).
    pub voltages: Vec<CircuitVoltage>,
    /// The profiles' height above the ground, m.
    pub height: f64,
    /// The profiles reach this far to either side of the axis, m.
    pub width: f64,
    /// Between profile points, m.
    pub step: f64,
    /// The profiles; empty: every span at its lowest point.
    pub stations: Vec<StationSpec>,
    /// Profiles computed at all (decided 2026-11-01: asked for apart from
    /// the cuts and volumes; off: no profile, `stations` aside).
    pub profiles: bool,
    /// Given points.
    pub points: Vec<GivenPoint>,
    /// A limit, kV/m (optional; none built in).
    pub limit_kv_m: Option<f64>,
    /// The ground plane under a point is fitted over this distance either
    /// side, m (3D).
    pub ground_radius: f64,
    /// The ground: a tiled conducting floor around each profile, group of
    /// points, cut and volume (the default; decided 2026-10-29: "keep the
    /// tiled implementation"), or a plane under each point (quick: not
    /// conservative on bumps, see the theory).
    pub ground_model: GroundModel,
    /// With the tiled floor: the tiles' side under the cuts across the
    /// line, m (decided 2026-10-29: coarser by default, a parameter).
    pub cut_tile: f64,
    /// With the tiled floor: the tiles' side under the volumes, m (the
    /// floor along the volume's whole run and `volume_margin` beyond).
    pub volume_tile: f64,
    /// With the tiled floor: how far the floor under a volume reaches
    /// beyond it every way, m (decided 2026-11-01: a setting;
    /// [`VOLUME_MARGIN`] by default); also each part's floor of a volume
    /// too large for one ([`volume_parts`]).
    pub volume_margin: f64,
    /// 3D: the stretches each span is cut into, each at the charge of its
    /// own cross-section (decided 2026-11-01: a parameter; [`STRETCHES`]
    /// by default).
    pub stretches: usize,
    /// The jumpers carry their phase's charge (3D).
    pub jumpers: bool,
    /// The longest straight piece, m (3D; `None`: the solver's).
    pub piece_length: Option<f64>,
    /// Vertical cuts across the line (3D).
    pub cuts: Vec<magnetic::CutSpec>,
    /// Volumes over runs of spans (3D).
    pub volumes: Vec<magnetic::VolumeSpec>,
    /// The levels drawn, kV/m, ascending: display only.
    pub levels: Vec<f64>,
    /// The structures' steel, earthed (decided 2026-10-31: off by default,
    /// none): solved with each tiled floor it stands on; not with the
    /// plane under each point nor in 2D (said).
    pub steel: Vec<SteelMember>,
    /// The structures whose steel is not known (no members: detail level
    /// 1), left out (said).
    pub steel_left_out: Vec<String>,
    /// With the steel: the structures with equipment, whose boxes are left
    /// out (said where one stands on a floor of the run).
    pub equipment_left_out: Vec<EquippedStructure>,
}

/// The profiles', cuts' and volumes' reach to either side by default, m
/// (the magnetic field's is wider, [`crate::magnetic::WIDTH`]: its low
/// levels reach farther; the electric field's limits lie near the wires
/// and its tiled floors grow with the width).
pub const WIDTH: f64 = 50.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            model: Model::ThreeD,
            voltages: Vec::new(),
            height: 1.0,
            width: WIDTH,
            step: 1.0,
            stations: Vec::new(),
            profiles: true,
            points: Vec::new(),
            limit_kv_m: None,
            ground_radius: 10.0,
            ground_model: GroundModel::Tiled(TiledFloor::default()),
            cut_tile: 8.0,
            volume_tile: 8.0,
            volume_margin: VOLUME_MARGIN,
            stretches: STRETCHES,
            jumpers: true,
            piece_length: None,
            cuts: Vec::new(),
            volumes: Vec::new(),
            levels: Vec::new(),
            steel: Vec::new(),
            steel_left_out: Vec::new(),
            equipment_left_out: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Results.

/// The field at one point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldPoint {
    /// Its name (given points), else empty.
    pub name: String,
    /// Easting, m.
    pub x: f64,
    /// Northing, m.
    pub y: f64,
    /// Elevation, m.
    pub z: f64,
    /// To the right of the span's axis, m.
    pub offset: f64,
    /// Above the ground, m.
    pub height: f64,
    /// E (rms of the vector), kV/m.
    pub e_kv_m: f64,
    /// The limit minus E, kV/m (with a limit).
    pub margin_kv_m: Option<f64>,
}

/// A profile across the line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// The span's first structure.
    pub from: String,
    /// Its second.
    pub to: String,
    /// The station, m from the first structure.
    pub at: f64,
    /// The points, left to right.
    pub points: Vec<FieldPoint>,
    /// The largest E, kV/m.
    pub max_kv_m: f64,
    /// Where, m to the right of the axis.
    pub max_offset: f64,
    /// How far the terrain departs from the plane fitted under the
    /// largest value's point, within three ground radii of it, m (the
    /// plane ground's weakness there; 0 on level or evenly sloping
    /// ground).
    pub ground_departure: f64,
    /// The tiles of the floor, with the tiled ground.
    pub tiles: Option<usize>,
}

/// The charge per metre of a wire in a span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WireCharge {
    /// The section.
    pub section: String,
    /// The span's structures.
    pub from: String,
    /// The second.
    pub to: String,
    /// Frequency, Hz.
    pub frequency_hz: f64,
    /// The voltage to earth, kV (rms).
    pub kv: f64,
    /// Charge per metre, nC/m (rms), the whole bundle's.
    pub nc_per_m: f64,
}

/// The electric field of a line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectricField {
    /// 3D or 2D.
    pub model: Model,
    /// The profiles' height above the ground, m.
    pub height: f64,
    /// The limit, kV/m.
    pub limit_kv_m: Option<f64>,
    /// The wires' charges per span.
    pub charges: Vec<WireCharge>,
    /// The profiles.
    pub profiles: Vec<Profile>,
    /// The given points.
    pub points: Vec<FieldPoint>,
    /// The vertical cuts (kV/m).
    pub cuts: Vec<magnetic::FieldCut>,
    /// The volumes (levels in kV/m).
    pub volumes: Vec<magnetic::FieldVolume>,
    /// What was assumed or left out.
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------------------
// The run.

/// Where a circuit's voltage comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoltageSource {
    /// Given for this run ([`Settings::voltages`]).
    Given,
    /// Its system's highest operating voltage, from the line.
    Highest,
    /// Its system's nominal voltage: not on the safe side, said.
    Nominal,
}

/// The voltage a circuit was computed at.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VoltageUsed {
    /// Between phases, kV (rms).
    pub kv: f64,
    /// Where it comes from.
    pub source: VoltageSource,
}

/// The voltages used, by circuit label.
pub(crate) type VoltagesUsed = BTreeMap<String, VoltageUsed>;

/// A circuit's voltage between phases, kV (decided 2026-11-11): the one
/// given for the run, else its system's highest operating voltage where
/// the line gives one, else its nominal voltage.
pub fn circuit_voltage(
    nominal_kv: f64,
    highest_kv: Option<f64>,
    given: Option<f64>,
) -> VoltageUsed {
    match (given, highest_kv) {
        (Some(kv), _) => VoltageUsed {
            kv,
            source: VoltageSource::Given,
        },
        (None, Some(kv)) => VoltageUsed {
            kv,
            source: VoltageSource::Highest,
        },
        (None, None) => VoltageUsed {
            kv: nominal_kv,
            source: VoltageSource::Nominal,
        },
    }
}

/// What a result says of its voltages: always which voltage each circuit
/// was computed at and where it comes from; and, for the circuits at
/// their nominal voltage, that this is not on the safe side (`grows`:
/// what a higher voltage raises, e.g. "field").
pub(crate) fn voltage_notes(used: &VoltagesUsed, grows: &str) -> Vec<String> {
    if used.is_empty() {
        return Vec::new();
    }
    let said: Vec<String> = used
        .iter()
        .map(|(c, v)| {
            format!(
                "{c} {} kV ({})",
                v.kv,
                match v.source {
                    VoltageSource::Given => "given for this run",
                    VoltageSource::Highest => "its system's highest operating voltage",
                    VoltageSource::Nominal => "its system's nominal voltage",
                }
            )
        })
        .collect();
    let mut notes = vec![format!(
        "voltages used, between phases: {}",
        said.join("; ")
    )];
    let nominal: Vec<&str> = used
        .iter()
        .filter(|(_, v)| v.source == VoltageSource::Nominal)
        .map(|(c, _)| c.as_str())
        .collect();
    if !nominal.is_empty() {
        notes.push(format!(
            "NOT ON THE SAFE SIDE: nominal voltage used for {}; the highest operating voltage \
             gives a higher {grows} (give it with the system, or a voltage for this run)",
            nominal.join(", ")
        ));
    }
    notes
}

/// A phase's voltage to earth, V (rms phasor), and its frequency; `None`:
/// DC or no voltage. `used` takes its circuit's voltage and where it
/// comes from ([`circuit_voltage`]).
pub(crate) fn phase_voltage(
    p: &PhaseData,
    given: &[CircuitVoltage],
    used: &mut VoltagesUsed,
) -> Option<(f64, C)> {
    if p.kind == SystemKind::Dc {
        return None;
    }
    let key = CircuitKey {
        circuit: p.circuit.clone(),
        system: p.system.clone(),
    };
    let given = given
        .iter()
        .rev()
        .find(|g| magnetic::matches(&key, &g.circuit))
        .map(|g| g.kv);
    let voltage = circuit_voltage(p.voltage_kv, p.highest_kv, given);
    used.insert(key.label(), voltage);
    let kv = voltage.kv;
    let f = p.frequency_hz.unwrap_or(DEFAULT_FREQUENCY_HZ);
    let v = kv * 1e3 / 3f64.sqrt();
    Some((f, C::from_polar(v, p.angle_deg.to_radians())))
}

/// The charges per metre of a cross-section's wires (the whole bundle's),
/// per frequency: \\( q = P^{-1} V \\), the earth wires at zero voltage and
/// the phases of another frequency at zero too (each frequency apart).
pub(crate) fn cross_section_charges(
    cs: &CrossSection,
    given: &[CircuitVoltage],
    defaulted: &mut VoltagesUsed,
    notes: &mut Vec<String>,
) -> Vec<(f64, Vec<C>)> {
    let mut wires = Vec::new();
    let mut volts = Vec::new();
    // The places in the cross-section of the wires that have charges.
    let mut places = Vec::new();
    for (k, w) in cs.wires.iter().enumerate() {
        let r = 0.5 * w.wire.diameter;
        if w.height <= r {
            notes.push(format!(
                "NOT ALL CHECKED: {} span {} lies at or below the ground there or at a part of the \
                 span, and has no charge there: the field is without it, too low near it. Safe: \
                 the wire clear of the ground, or a terrain surface that is right there",
                w.section,
                w.span + 1
            ));
            continue;
        }
        places.push(k);
        let (_, radius) = matrices::bundle(w.bundle.count.max(1), w.bundle.spacing, r, r);
        wires.push(Wire {
            across: w.offset,
            height: w.height,
            gmr: radius,
            radius,
            resistance: 0.0,
        });
        volts.push(
            w.phase
                .as_ref()
                .and_then(|p| phase_voltage(p, given, defaulted)),
        );
    }
    if wires.is_empty() {
        return Vec::new();
    }
    let mut freqs: Vec<f64> = volts.iter().flatten().map(|v| v.0).collect();
    freqs.sort_by(f64::total_cmp);
    freqs.dedup();
    let mut out = Vec::new();
    for f in freqs {
        let v: Vec<C> = volts
            .iter()
            .map(|x| match x {
                Some((g, v)) if *g == f => *v,
                _ => C::new(0.0, 0.0),
            })
            .collect();
        let Some(q) = charges(&wires, &v) else {
            notes.push(format!(
                "NOT ALL CHECKED: the wires of {}–{} have no charges there, their potential \
                 coefficients singular (wires overlapping?): the field is without them, too low near them. \
                 Safe: these wires corrected",
                cs.station.from, cs.station.to
            ));
            return Vec::new();
        };
        let mut each = vec![C::new(0.0, 0.0); cs.wires.len()];
        for (k, q) in places.iter().zip(q) {
            each[*k] = q;
        }
        out.push((f, each));
    }
    out
}

/// The charges per metre of parallel wires over a perfectly conducting
/// earth at the voltages to earth `volts` (rms phasors, V), C/m:
/// \( q = P^{-1} V \) with the potential coefficients of
/// [`matrices::potential`] (a bundle as its equivalent wire). `None`: the
/// coefficients are singular.
pub fn charges(wires: &[Wire], volts: &[C]) -> Option<Vec<C>> {
    let inv = matrices::complex(&matrices::potential(wires).try_inverse()?);
    let v = DVector::from_iterator(volts.len(), volts.iter().copied());
    Some((&inv * v).iter().copied().collect())
}

/// Charges per (section id, span index): per frequency, per metre, the
/// whole bundle's.
type ChargeMap = BTreeMap<(String, usize), Vec<(f64, C)>>;

/// The stretches a span is cut into along its length for the 3D charges,
/// each at the charge of the cross-section at its middle (decided
/// 2026-10-31): the charge follows the sag (from the span's mean
/// cross-section it read the field 3–4 % low at midspan against hvlbuzz).
/// 24 by default (decided 2026-11-01: "increase a bit the default";
/// [`Settings::stretches`]): measured on the example double circuit
/// against 64, a profile's largest value 1: 7 % off near a structure,
/// 4: 1.2 %, 8: 0.16 %, 16: 0.03 %, 24: 0.005 %, the time unchanged.
pub const STRETCHES: usize = 24;

/// Per (section id, span index): its line span (index) and per stretch,
/// per frequency, the charge per metre (empty: the span's mean taken).
type StretchCharges = BTreeMap<(String, usize), (usize, Vec<Vec<(f64, C)>>)>;

/// One wire's charges in one stretch: (section id, span index), the
/// stretch, per frequency the charge per metre.
type StretchCharge = ((String, usize), usize, Vec<(f64, C)>);

/// The charges of every span's stretches ([`STRETCHES`]): the
/// cross-section at each stretch's middle, \\( q = P^{-1} V \\).
fn stretch_charges(
    src: &Sources<'_>,
    spans: &[cross_section::LineSpan],
    voltages: &[CircuitVoltage],
    n: usize,
    notes: &mut Vec<String>,
) -> StretchCharges {
    // Each span's stretches on all cores (some 0.1 s a span of a long
    // line: its wires placed at each stretch's middle).
    let one = |i: usize| {
        let span = &spans[i];
        let mut out: Vec<StretchCharge> = Vec::new();
        let mut without = Vec::new();
        for k in 0..n {
            let fraction = (k as f64 + 0.5) / n as f64;
            // (Each wire at its clamp where a stretch's middle lies under its
            // strings; before 2027-01-01 such a stretch fell back to the
            // span's mean charges, for every wire. An error here is one of
            // the span, said with its mean cross-section.)
            let at = StationAt::Fraction(fraction);
            let Ok(cs) = cross_section::cross_section_to_the_clamps(src, span, at) else {
                continue;
            };
            let per_f = cross_section_charges(&cs, voltages, &mut BTreeMap::new(), &mut without);
            for (w, wire) in cs.wires.iter().enumerate() {
                out.push((
                    (wire.section.clone(), wire.span),
                    k,
                    per_f.iter().map(|(f, q)| (*f, q[w])).collect(),
                ));
            }
        }
        (i, out, without)
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut parts: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..field_views::threads())
            .map(|_| {
                scope.spawn(|| {
                    let mut got = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= spans.len() {
                            break;
                        }
                        got.push(one(i));
                    }
                    got
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a span's stretches"))
            .collect()
    });
    let mut out = StretchCharges::new();
    // (In the order of the spans, whichever core was first.)
    parts.sort_by_key(|p| p.0);
    for (i, list, without) in parts {
        notes.extend(without);
        for (key, k, q) in list {
            let e = out.entry(key).or_insert_with(|| (i, vec![Vec::new(); n]));
            e.1[k] = q;
        }
    }
    out
}

/// A polyline cut into its runs of pieces in one stretch of the span
/// along `axis` (each piece by its middle): (stretch, points), the runs
/// sharing their end points.
fn stretch_runs(poly: &[[f64; 3]], axis: &Axis, n: usize) -> Vec<(usize, Vec<[f64; 3]>)> {
    let mut out: Vec<(usize, Vec<[f64; 3]>)> = Vec::new();
    for w in poly.windows(2) {
        let mid = [
            0.5 * (w[0][0] + w[1][0]),
            0.5 * (w[0][1] + w[1][1]),
            0.5 * (w[0][2] + w[1][2]),
        ];
        let (t, _) = axis.local(&mid);
        let k = ((t / axis.length.max(1e-9) * n as f64).floor().max(0.0) as usize).min(n - 1);
        match out.last_mut() {
            Some(run) if run.0 == k => run.1.push(w[1]),
            _ => out.push((k, vec![w[0], w[1]])),
        }
    }
    out
}

/// The 3D model: every wire's span with its charge per metre (shared by
/// the subconductors), and the jumpers at their phase's.
fn build_3d(
    src: &Sources<'_>,
    charges: &ChargeMap,
    stretches: &StretchCharges,
    axes: &[Option<Axis>],
    settings: &Settings,
    notes: &mut Vec<String>,
) -> Charges3d {
    let line = src.line;
    let mut out = Charges3d::default();
    if !settings.steel.is_empty() {
        match settings.ground_model {
            GroundModel::Tiled(_) => {
                out.steel = steel_pieces(&settings.steel);
                out.equipped.clone_from(&settings.equipment_left_out);
                let structures: std::collections::BTreeSet<&str> =
                    settings.steel.iter().map(|m| m.structure.as_str()).collect();
                notes.push(format!(
                    "the structures' steel earthed: {} structure(s), {} members in {} pieces of at most {STEEL_PIECE} m, solved with each tiled floor they stand on (the line's charges as without them)",
                    structures.len(),
                    settings.steel.len(),
                    out.steel.len()
                ));
            }
            GroundModel::Plane => notes.push(
                "the structures' steel not modelled with the plane under each point (only on the tiled floor)".into(),
            ),
        }
    }
    if !settings.steel_left_out.is_empty() {
        let n = settings.steel_left_out.len();
        let shown: Vec<&str> = settings
            .steel_left_out
            .iter()
            .take(10)
            .map(String::as_str)
            .collect();
        notes.push(format!(
            "steel of {n} structure(s) not known (no members: detail level 1), left out: {}{}",
            shown.join(", "),
            if n > 10 { ", …" } else { "" }
        ));
    }
    for section in &line.sections {
        let Some(shape) = src.shapes.iter().find(|s| s.section == section.id) else {
            continue;
        };
        for (j, sp) in shape.spans.iter().enumerate() {
            let Some(list) = charges.get(&(section.id.clone(), j)) else {
                continue;
            };
            if sp.points.len() < 2 {
                continue;
            }
            let centre = match settings.piece_length {
                Some(max) => magnetic::refine(&sp.points, max, sp.polyline_error).0,
                None => sp.points.clone(),
            };
            let subs = section.subconductor_polylines(&centre);
            let n = subs.len().max(1) as f64;
            // Each stretch of the span at the charge of its own
            // cross-section (the wire lower in the middle carries more).
            let along = stretches
                .get(&(section.id.clone(), j))
                .and_then(|(i, bins)| Some((axes.get(*i)?.as_ref()?, bins)));
            for poly in &subs {
                match along {
                    Some((axis, bins)) => {
                        for (k, run) in stretch_runs(poly, axis, settings.stretches.max(1)) {
                            let list = match bins.get(k) {
                                Some(b) if !b.is_empty() => b,
                                _ => list,
                            };
                            for &(f, q) in list {
                                out.push(f, &run, q / n);
                            }
                        }
                    }
                    None => {
                        for &(f, q) in list {
                            out.push(f, poly, q / n);
                        }
                    }
                }
            }
        }
    }
    if !settings.jumpers && !src.jumpers.is_empty() {
        notes.push(cross_section::without_jumpers(src.jumpers.len()));
    }
    if settings.jumpers {
        let mut left_out = Vec::new();
        for shape in src.jumpers {
            let Some(j) = line.jumpers.iter().find(|j| j.id == shape.jumper) else {
                continue;
            };
            // The charge per metre of the section at its first end.
            let mut at_an_end = false;
            let end = [&j.from, &j.to].into_iter().find_map(|e| {
                let p = e.point()?;
                line.sections.iter().find_map(|sec| {
                    let n = sec.points.len();
                    if n < 2 {
                        return None;
                    }
                    let span = if sec.points[0] == *p {
                        0
                    } else if sec.points[n - 1] == *p {
                        n - 2
                    } else {
                        return None;
                    };
                    at_an_end = true;
                    charges.get(&(sec.id.clone(), span))
                })
            });
            match end {
                Some(list) => {
                    for &(f, q) in list {
                        out.push(f, &shape.points, q);
                    }
                }
                // (At a section's end without charges: a DC pole's, or what
                // is said of that section.)
                None if at_an_end => {}
                None => left_out.push(j.id.clone()),
            }
        }
        notes.extend(crate::joint::jumpers_without_voltage("", &left_out));
    }
    out
}

/// The electric field of the line solved in one weather case (`src`), as
/// `settings` ask. `progress`: to follow and stop it from another thread.
pub fn run(
    src: &Sources<'_>,
    settings: &Settings,
    progress: Option<&Progress>,
) -> Result<ElectricField, String> {
    run_keeping(src, settings, progress).map(|r| r.0)
}

/// [`run`], and the 3D model's charges kept (3D only) for cuts computed
/// later at other places: [`Charges3d::field`] at a point with the ground
/// plane [`GroundPlane::fitted`] under it (over
/// [`Settings::ground_radius`]).
///
/// Where the terrain given has no ground the ground is taken straight
/// between the structures' feet, counted and said (2026-12-24).
pub fn run_keeping(
    src: &Sources<'_>,
    settings: &Settings,
    progress: Option<&Progress>,
) -> Result<(ElectricField, Option<Charges3d>), String> {
    let asked = Asked::new(src.ground);
    let height = |x: f64, y: f64| asked.height(x, y);
    // The tiles of the floor round about, counted apart: they reach far
    // beyond the places the field is computed at.
    let around = Asked::new(src.ground);
    let src = Sources {
        ground: asked.given().then_some(&height as _),
        ..*src
    };
    let (mut field, kept) = run_on(&src, &around, settings, progress)?;
    if let Some((none, all)) = around.without() {
        field.notes.push(format!(
            "ground round about: the terrain has none under {none} of the {all} corners of the \
             floor's tiles, there straight between the structures' feet and level across the line"
        ));
    }
    // A wire without a charge is found in every cross-section it lies in the
    // ground at: said once.
    let mut seen = std::collections::BTreeSet::new();
    field.notes.retain(|n| seen.insert(n.clone()));
    let (higher, width) = HIGHER_GROUND;
    let note = (asked.straight(higher, width)).or_else(|| asked.note(higher, width));
    field.notes.extend(note);
    Ok((field, kept))
}

/// What the electric field's 2D method does near a line angle and between
/// differently arranged structures, against the 3D method (the test
/// `beside_2d`, over level ground).
const ANGLE_2D: &str = ": on examples the largest field of a profile 10 m from the structure by \
                        up to 3 % at 10°, 7 % at 30° and 14 % at 60°, 50 m from it by about 1 %";
const REARRANGED_2D: &str = ": on examples the largest field of a profile 30 m and more from the \
                             structures by up to 1.6 %";

/// What is said of 2D profiles and points on ground that rises across the
/// line: `steep` of `all` places, each its rise and its place.
fn steep_note(steep: &[(f64, String)], all: usize) -> Option<String> {
    let (most, at) = steep.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    let from = cross_section::STEEP_DEG;
    Some(format!(
        "NOT ON THE SAFE SIDE: 2D on ground that rises across the line by {from}° or more towards \
         an outer phase: {} of {all} places, the most at {at}: {most:.0}°. The 2D method takes \
         the ground level, at its height under the line, and the largest field comes out too \
         low: on examples by 1 to 8 % at 5°, 3 to 15 % at 10° and 12 to 24 % at 20°. Safe: the \
         3D method",
        steep.len()
    ))
}

/// Why the electric field on the ground taken straight is not on the safe
/// side, and the gradient at the wires over it ([`crate::surface_gradient`]:
/// the same words, since one window shows both), and how far a terrain has
/// to reach.
pub(crate) const HIGHER_GROUND: (&str, &str) = (
    "Real ground higher than that is nearer to the wires: the electric field on it and the \
     surface gradient of the wires are higher.",
    magnetic::HIGHER_GROUND.1,
);

/// [`run_keeping`] on the ground as it is asked for; the floors' tiles
/// take theirs from `around`.
fn run_on(
    src: &Sources<'_>,
    around: &Asked<'_>,
    settings: &Settings,
    progress: Option<&Progress>,
) -> Result<(ElectricField, Option<Charges3d>), String> {
    let line = src.line;
    if !(settings.step > 0.0 && settings.width >= 0.0 && settings.height.is_finite()) {
        return Err("a step above 0 m and a width of at least 0 m".into());
    }
    magnetic::check_across(settings.width, settings.step)?;
    if let Some(l) = settings.limit_kv_m
        && !(l.is_finite() && l > 0.0)
    {
        return Err(format!("a limit above 0 kV/m, not {l}"));
    }
    if !(settings.ground_radius.is_finite() && settings.ground_radius > 0.0) {
        return Err("a ground plane radius above 0 m".into());
    }
    if settings.model == Model::TwoD && !(settings.cuts.is_empty() && settings.volumes.is_empty()) {
        return Err("cuts and volumes are computed in 3D".into());
    }
    let mut notes = Vec::new();
    let spans = cross_section::line_spans(line);
    if spans.is_empty() {
        return Err("the line has no spans".into());
    }
    let axes: Vec<Option<Axis>> = spans.iter().map(|s| Axis::of(line, s).ok()).collect();
    // Charges per span from its mean cross-section.
    let (means, mean_notes) = cross_section::span_cross_sections(src, line.electrical.mean_height);
    notes.extend(mean_notes);
    notes.extend(cross_section::missing_from(&means));
    let mut defaulted = BTreeMap::new();
    let mut charges = ChargeMap::new();
    let mut rows = Vec::new();
    for (span, cs) in &means {
        for (f, q) in cross_section_charges(cs, &settings.voltages, &mut defaulted, &mut notes) {
            for (w, qk) in cs.wires.iter().zip(q) {
                charges
                    .entry((w.section.clone(), w.span))
                    .or_default()
                    .push((f, qk));
                rows.push(WireCharge {
                    section: w.section.clone(),
                    from: span.from.clone(),
                    to: span.to.clone(),
                    frequency_hz: f,
                    kv: w
                        .phase
                        .as_ref()
                        .and_then(|p| phase_voltage(p, &settings.voltages, &mut BTreeMap::new()))
                        .filter(|v| v.0 == f)
                        .map_or(0.0, |v| v.1.norm() / 1e3),
                    nc_per_m: qk.norm() * 1e9,
                });
            }
        }
    }
    // Which voltage each circuit was computed at, always; the nominal
    // one said as not on the safe side (2026-11-11).
    notes.extend(voltage_notes(&defaulted, "field"));
    if line.systems.iter().any(|s| s.kind == SystemKind::Dc) {
        notes.push("DC systems left out (a static field with space charge; not computed)".into());
    }
    notes.push(
        "the structures, trees and buildings not modelled (earthed objects lower the field near them and raise it at their tops); the earth a perfect conductor".into(),
    );
    if settings.model == Model::TwoD && !settings.steel.is_empty() {
        notes.push(
            "the structures' steel not modelled in 2D (only in 3D on the tiled floor)".into(),
        );
    }
    let model3d = (settings.model == Model::ThreeD).then(|| {
        let n = settings.stretches.max(1);
        let stretches = stretch_charges(src, &spans, &settings.voltages, n, &mut notes);
        build_3d(src, &charges, &stretches, &axes, settings, &mut notes)
    });
    if let Some(m) = &model3d {
        let ground = match settings.ground_model {
            GroundModel::Plane => format!(
                "the ground under each point a plane fitted over ±{} m, the charges' images in it (exact for level or evenly sloping ground, a simplification on uneven ground)",
                settings.ground_radius
            ),
            GroundModel::Tiled(_) => {
                "the ground a conducting floor of tiles around each profile, group of points, cut and volume (said with each)".to_owned()
            }
        };
        notes.push(format!(
            "3D: {} straight pieces of charge, each span in {} stretches at the charge of its own cross-section; {ground}",
            m.count(),
            settings.stretches.max(1)
        ));
    }
    // The ground: the terrain's, else straight between the structures'
    // feet and level across, by the nearest span.
    let or_feet = |z: Option<f64>, x: f64, y: f64| -> f64 {
        if let Some(z) = z {
            return z;
        }
        let mut best: Option<(f64, f64)> = None;
        for a in axes.iter().flatten() {
            let (t, s) = a.local(&[x, y, 0.0]);
            let tc = t.clamp(0.0, a.length);
            let d = (t - tc).hypot(s);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, a.ground(None, tc, 0.0)));
            }
        }
        best.map_or(0.0, |b| b.1)
    };
    let ground = |x: f64, y: f64| or_feet(src.ground.and_then(|g| g(x, y)), x, y);
    let floor_ground = |x: f64, y: f64| or_feet(around.height(x, y), x, y);
    let radius = settings.ground_radius;
    let e_at = |ps: &[[f64; 3]]| -> Vec<f64> {
        let m = model3d.as_ref().expect("3D");
        ps.iter()
            .map(|&p| m.field(p, &GroundPlane::fitted(&ground, p[0], p[1], radius)))
            .collect()
    };
    let limit = settings.limit_kv_m;
    // Stations.
    let mut stations: Vec<(usize, f64)> = Vec::new();
    if !settings.profiles {
        // No profile asked.
    } else if settings.stations.is_empty() {
        for (i, s) in spans.iter().enumerate() {
            if let Some(a) = &axes[i] {
                stations.push((i, magnetic::lowest_station(src, s, a)));
            }
        }
    } else {
        for st in &settings.stations {
            let i = spans
                .iter()
                .position(|s| {
                    (s.from == st.from && s.to == st.to) || (s.from == st.to && s.to == st.from)
                })
                .ok_or_else(|| format!("no span between structures {} and {}", st.from, st.to))?;
            let a = axes[i]
                .as_ref()
                .ok_or_else(|| format!("span {}–{}: no axis", st.from, st.to))?;
            let t = match st.fraction {
                Some(f) if (0.0..=1.0).contains(&f) => f * a.length,
                Some(f) => return Err(format!("a place in the span from 0 to 1, not {f}")),
                None => magnetic::lowest_station(src, &spans[i], a),
            };
            stations.push((i, t));
        }
    }
    let n_across = (2.0 * settings.width / settings.step).round() as usize + 1;
    let offsets: Vec<f64> = (0..n_across)
        .map(|k| -settings.width + k as f64 * settings.step)
        .collect();
    if let Some(p) = progress {
        p.total.store(
            stations.len() * n_across + settings.points.len(),
            Ordering::Relaxed,
        );
        p.done.store(0, Ordering::Relaxed);
        // Every floor of the run announced now, so that the time left
        // counts them from the start (a floor of thousands of tiles takes
        // seconds, its profile's points milliseconds).
        if let (Some(_), GroundModel::Tiled(floor)) = (&model3d, settings.ground_model) {
            for _ in &stations {
                p.plan_floor(floor.tiles(settings.width));
            }
            for c in &settings.cuts {
                let cut_floor = TiledFloor {
                    fine: settings.cut_tile,
                    coarse: settings.cut_tile.max(floor.coarse),
                    ..floor
                };
                p.plan_floor(cut_floor.tiles(c.width));
            }
            for v in &settings.volumes {
                if let Ok(run) = magnetic::run_spans(&spans, &v.from, &v.to)
                    && let Ok(path) = magnetic::run_path(src, &spans, &run)
                {
                    let (parts, tiles) = volume_parts(
                        path.length(),
                        v.width,
                        settings.volume_tile,
                        settings.volume_margin,
                    );
                    for _ in 0..parts {
                        p.plan_floor(tiles);
                    }
                }
            }
        }
    }
    // The profiles' floors solved side by side (decided 2026-10-31: "see
    // for time optimisations"; a floor's dense system takes seconds on one
    // core): several at once, each with its own memory.
    let mut profile_floors: Vec<Option<Floor>> = (0..stations.len()).map(|_| None).collect();
    if let (Some(m), GroundModel::Tiled(floor)) = (&model3d, settings.ground_model) {
        let tiles = floor.tiles(settings.width);
        let at_once = floors_at_once(tiles).min(stations.len()).max(1);
        if let Some(p) = progress {
            p.parallel_floors(at_once);
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let solved: Vec<(usize, Result<Floor, String>)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..at_once)
                .map(|_| {
                    scope.spawn(|| {
                        let mut out = Vec::new();
                        loop {
                            let k = next.fetch_add(1, Ordering::Relaxed);
                            if k >= stations.len() || magnetic::check_cancel(progress).is_err() {
                                break;
                            }
                            let (i, t) = stations[k];
                            let span = &spans[i];
                            let axis = axes[i].as_ref().expect("an axis");
                            out.push((
                                k,
                                with_floor(
                                    progress,
                                    &format!("profile {}–{}", span.from, span.to),
                                    tiles,
                                    || {
                                        Floor::solve(
                                            m,
                                            Frame::of(axis),
                                            t,
                                            settings.width,
                                            &floor,
                                            &floor_ground,
                                        )
                                    },
                                ),
                            ));
                        }
                        out
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().expect("a floor"))
                .collect()
        });
        if let Some(p) = progress {
            p.parallel_floors(1);
        }
        for (k, r) in solved {
            profile_floors[k] = Some(r?);
        }
    }
    let angles = magnetic::line_angles(line, &spans, &axes);
    let others = magnetic::OtherSpans::new(src, &spans, &axes);
    // The 2D method's places where it is not valid.
    let mut steep: Vec<(f64, String)> = Vec::new();
    let mut not_2d = magnetic::Not2d::default();
    let mut look =
        |i: usize, axis: &Axis, t: f64, across: [f64; 2], cs: &CrossSection, at: String| {
            let within = settings.width.max(across[1].abs());
            let rise = cross_section::rise_across(src, axis, t, cs);
            steep.extend(
                rise.filter(|r| *r >= cross_section::STEEP_DEG)
                    .map(|r| (r, at.clone())),
            );
            let span = &spans[i];
            let beside = magnetic::beside_2d(src, span, axis, &angles, &others, t, within, across);
            not_2d.look(beside, at);
        };
    let mut profiles = Vec::new();
    for (k, &(i, t)) in stations.iter().enumerate() {
        magnetic::check_cancel(progress)?;
        let span = &spans[i];
        let axis = axes[i].as_ref().expect("an axis");
        let places: Vec<([f64; 3], f64)> = offsets
            .iter()
            .map(|&s| {
                let p = axis.plan(t, s);
                let g = axis.ground(src.ground, t, s);
                ([p[0], p[1], g + settings.height], g)
            })
            .collect();
        let mut tiles = None;
        let values: Vec<f64> = match (&model3d, settings.ground_model) {
            (Some(m), GroundModel::Tiled(_)) => {
                let fl = profile_floors[k]
                    .take()
                    .ok_or_else(|| "stopped".to_owned())?;
                tiles = Some(fl.tiles());
                let pts: Vec<[f64; 3]> = places.iter().map(|p| p.0).collect();
                let f =
                    |ps: &[[f64; 3]]| -> Vec<f64> { ps.iter().map(|&p| fl.field(p, m)).collect() };
                compute_all(&pts, &f, progress)?
            }
            (Some(_), GroundModel::Plane) => {
                let pts: Vec<[f64; 3]> = places.iter().map(|p| p.0).collect();
                compute_all(&pts, &e_at, progress)?
            }
            (None, _) => {
                let cs =
                    cross_section::cross_section(src, span, StationAt::Fraction(t / axis.length))?;
                let at = format!("{}–{} {t:.1} m", span.from, span.to);
                look(i, axis, t, [-settings.width, settings.width], &cs, at);
                let lines = own_charges_2d(&cs, &settings.voltages, &mut notes);
                let g0 = cs.ground.elevation;
                if let Some(pr) = progress {
                    pr.done.fetch_add(offsets.len(), Ordering::Relaxed);
                }
                offsets
                    .iter()
                    .zip(&places)
                    .map(|(&s, p)| field_2d(&lines, -s, p.0[2] - g0))
                    .collect()
            }
        };
        let points: Vec<FieldPoint> = offsets
            .iter()
            .zip(&places)
            .zip(&values)
            .map(|((&s, (p, g)), &e)| FieldPoint {
                name: String::new(),
                x: p[0],
                y: p[1],
                z: p[2],
                offset: s,
                height: p[2] - g,
                e_kv_m: e / 1e3,
                margin_kv_m: limit.map(|l| l - e / 1e3),
            })
            .collect();
        let (max_offset, max_kv_m) =
            points
                .iter()
                .map(|p| (p.offset, p.e_kv_m))
                .fold(
                    (0.0, f64::NEG_INFINITY),
                    |a, b| if b.1 > a.1 { b } else { a },
                );
        let ground_departure = {
            let p = axis.plan(t, max_offset);
            let plane = GroundPlane::fitted(&ground, p[0], p[1], radius);
            let n = plane.normal;
            let reach = 3.0 * radius;
            let mut worst: f64 = 0.0;
            for a in -6..=6 {
                for b in -6..=6 {
                    let (x, y) = (p[0] + reach * a as f64 / 6.0, p[1] + reach * b as f64 / 6.0);
                    // The plane's elevation at (x, y).
                    let zp = plane.point[2]
                        - (n[0] * (x - plane.point[0]) + n[1] * (y - plane.point[1])) / n[2];
                    worst = worst.max((ground(x, y) - zp).abs());
                }
            }
            worst
        };
        profiles.push(Profile {
            from: span.from.clone(),
            to: span.to.clone(),
            at: t,
            points,
            max_kv_m,
            max_offset,
            ground_departure,
            tiles,
        });
    }
    // Given points (3D; in 2D at the nearest span's cross-section there).
    // On the tiled floor: the points near one another along a span share
    // its floor (each group's floor around its middle, its fine tiles
    // reaching its farthest point across).
    let mut floor_e: BTreeMap<usize, f64> = BTreeMap::new();
    if let (Some(m), GroundModel::Tiled(floor)) = (&model3d, settings.ground_model) {
        // Per (span, stretch along it): (point, station, offset, place).
        type Near = Vec<(usize, f64, f64, [f64; 3])>;
        let mut groups: BTreeMap<(usize, i64), Near> = BTreeMap::new();
        for (n, gp) in settings.points.iter().enumerate() {
            let mut best: Option<(f64, usize, f64, f64)> = None;
            for (i, a) in axes.iter().enumerate() {
                let Some(a) = a else { continue };
                let (t, s) = a.local(&[gp.x, gp.y, 0.0]);
                let tc = t.clamp(0.0, a.length);
                let d = (t - tc).hypot(s);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, i, t, s));
                }
            }
            let Some((_, i, t, s)) = best else { continue };
            let g = ground(gp.x, gp.y);
            let z = match (gp.z, gp.height) {
                (Some(z), _) => z,
                (None, Some(h)) => g + h,
                (None, None) => g + settings.height,
            };
            let bucket = (t / (2.0 * floor.fine_along)).floor() as i64;
            groups
                .entry((i, bucket))
                .or_default()
                .push((n, t, s, [gp.x, gp.y, z]));
        }
        if let Some(p) = progress {
            for list in groups.values() {
                let across = list.iter().map(|p| p.2.abs()).fold(0.0, f64::max);
                p.plan_floor(floor.tiles(across));
            }
        }
        for ((i, _), list) in groups {
            magnetic::check_cancel(progress)?;
            let axis = axes[i].as_ref().expect("an axis");
            let t0 = list.iter().map(|p| p.1).sum::<f64>() / list.len() as f64;
            let across = list.iter().map(|p| p.2.abs()).fold(0.0, f64::max);
            let fl = with_floor(progress, "given points", floor.tiles(across), || {
                Floor::solve(m, Frame::of(axis), t0, across, &floor, &floor_ground)
            })?;
            for (n, _, _, p) in list {
                floor_e.insert(n, fl.field(p, m));
            }
        }
    }
    let mut points = Vec::new();
    for (n, gp) in settings.points.iter().enumerate() {
        let g = ground(gp.x, gp.y);
        let z = match (gp.z, gp.height) {
            (Some(z), _) => z,
            (None, Some(h)) => g + h,
            (None, None) => g + settings.height,
        };
        let e = match &model3d {
            Some(_) if floor_e.contains_key(&n) => floor_e[&n],
            Some(_) => e_at(&[[gp.x, gp.y, z]])[0],
            None => {
                let mut best: Option<(f64, usize, f64, f64)> = None;
                for (i, a) in axes.iter().enumerate() {
                    let Some(a) = a else { continue };
                    let (t, s) = a.local(&[gp.x, gp.y, 0.0]);
                    let tc = t.clamp(0.0, a.length);
                    let d = (t - tc).hypot(s);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, i, tc, s));
                    }
                }
                let (_, i, t, s) = best.ok_or("no span to place a point beside")?;
                let a = axes[i].as_ref().expect("an axis");
                let cs = cross_section::cross_section(
                    src,
                    &spans[i],
                    StationAt::Fraction(t / a.length),
                )?;
                look(i, a, t, [s, s], &cs, format!("point {}", gp.name));
                field_2d(
                    &own_charges_2d(&cs, &settings.voltages, &mut notes),
                    -s,
                    z - cs.ground.elevation,
                )
            }
        };
        points.push(FieldPoint {
            name: gp.name.clone(),
            x: gp.x,
            y: gp.y,
            z,
            offset: 0.0,
            height: z - g,
            e_kv_m: e / 1e3,
            margin_kv_m: limit.map(|l| l - e / 1e3),
        });
    }
    notes.extend(steep_note(&steep, stations.len() + settings.points.len()));
    notes.extend(not_2d.notes(ANGLE_2D, REARRANGED_2D));
    // Cuts and volumes (3D).
    let mut cuts = Vec::new();
    let mut volumes = Vec::new();
    if model3d.is_some() {
        let kv = |ps: &[[f64; 3]]| -> Vec<f64> { e_at(ps).into_iter().map(|e| e / 1e3).collect() };
        let views = src.line.alignment_views();
        // Each cut on its own (decided 2026-11-14): one that fails is said
        // in the notes, the others computed.
        let mut failed: Vec<String> = Vec::new();
        for (k, c) in settings.cuts.iter().enumerate() {
            magnetic::check_cancel(progress)?;
            if let Some(p) = progress {
                p.next_step(format!("cut {} of {}", k + 1, settings.cuts.len()));
            }
            let name = c.label.clone().unwrap_or_else(|| c.at.describe());
            let one = || -> Result<magnetic::FieldCut, String> {
                let placed = magnetic::place_cut(src, &views, &spans, &axes, c)?;
                let i = placed.span;
                let axis = axes[i]
                    .as_ref()
                    .ok_or_else(|| format!("span {}–{}: no axis", spans[i].from, spans[i].to))?;
                let cut = magnetic::cut_box(src, &spans[i], axis, &placed, c);
                let g = |x: f64, y: f64| Some(ground(x, y));
                let values: CutValues = match (&model3d, settings.ground_model) {
                    (Some(m), GroundModel::Tiled(floor)) => {
                        let floor = TiledFloor {
                            fine: settings.cut_tile,
                            coarse: settings.cut_tile.max(floor.coarse),
                            ..floor
                        };
                        // The cut's own floor, in the cut's frame (station
                        // 0 on the plane, offsets along it).
                        let fl = with_floor(
                            progress,
                            &format!("cut {name}"),
                            floor.tiles(c.width),
                            || {
                                Floor::solve(
                                    m,
                                    Frame::of_cut(placed.plane.origin, placed.plane.right()),
                                    0.0,
                                    c.width,
                                    &floor,
                                    &floor_ground,
                                )
                            },
                        )?;
                        let f = |ps: &[[f64; 3]]| -> Vec<f64> {
                            ps.iter().map(|&p| fl.field(p, m) / 1e3).collect()
                        };
                        field_views::vertical_cut(&cut, &f, Some(&g), progress)?
                    }
                    _ => field_views::vertical_cut(&cut, &kv, Some(&g), progress)?,
                };
                Ok(magnetic::FieldCut {
                    label: c.label.clone(),
                    alignment: placed.alignment.clone(),
                    station: placed.station,
                    angle_point: placed.angle_point,
                    from: spans[i].from.clone(),
                    to: spans[i].to.clone(),
                    at: placed.at,
                    pieces: model3d.as_ref().map_or(0, Charges3d::count),
                    left_out: None,
                    values,
                })
            };
            match one() {
                Ok(cut) => cuts.push(cut),
                Err(e) => {
                    magnetic::check_cancel(progress)?;
                    failed.push(format!("cut {name}: {e}"));
                }
            }
        }
        notes.extend(magnetic::failed_cuts_note(settings.cuts.len(), &failed));
        let pieces: Vec<[[f64; 3]; 2]> = if settings.volumes.is_empty() {
            Vec::new()
        } else {
            model3d
                .as_ref()
                .map(|m| {
                    m.groups
                        .iter()
                        .flat_map(|g| &g.1)
                        .flat_map(|p| {
                            (0..p.len.len()).map(move |k| {
                                [
                                    [p.x[k], p.y[k], p.z[k]],
                                    [p.x[k + 1], p.y[k + 1], p.z[k + 1]],
                                ]
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut boxes: Vec<VolumeBox> = Vec::new();
        for v in &settings.volumes {
            magnetic::check_cancel(progress)?;
            let run =
                magnetic::run_spans(&spans, &v.from, &v.to).map_err(|e| format!("volume: {e}"))?;
            let path = magnetic::run_path(src, &spans, &run)?;
            let mut low = f64::INFINITY;
            let (nt, ns) = magnetic::volume_ground(path.length(), v.width)?;
            for a in 0..=nt {
                magnetic::check_cancel(progress)?;
                for b in 0..=ns {
                    let t = path.length() * a as f64 / nt.max(1) as f64;
                    let s = -v.width + 2.0 * v.width * b as f64 / ns.max(1) as f64;
                    let p = path.place(t, s);
                    low = low.min(ground(p[0], p[1]));
                }
            }
            let high = run
                .iter()
                .filter_map(|&i| magnetic::highest_wire(src, &spans[i]))
                .reduce(f64::max);
            let bounds = VolumeBox {
                path,
                width: v.width,
                bottom: low.floor(),
                top: high.unwrap_or(low + 50.0) + v.above,
                step: v.step,
            };
            let name = format!(
                "volume {}–{}",
                spans[run[0]].from,
                spans[run[run.len() - 1]].to
            );
            let before: Vec<&VolumeBox> = boxes.iter().collect();
            let values: VolumeValues = match (&model3d, settings.ground_model) {
                (Some(m), GroundModel::Tiled(_)) => {
                    let (tile, margin) = (settings.volume_tile, settings.volume_margin);
                    let len = bounds.path.length();
                    let (parts, tiles) = volume_parts(len, bounds.width, tile, margin);
                    if parts == 1 {
                        let fl = with_floor(progress, "volume", tiles, || {
                            Floor::under(m, &bounds.path, bounds.width, tile, margin, &floor_ground)
                        })?;
                        notes.push(format!(
                            "{name}: a tiled floor of {} tiles of {tile} m along it and {margin} m beyond",
                            fl.tiles(),
                        ));
                        let f = |ps: &[[f64; 3]]| -> Vec<f64> {
                            ps.iter().map(|&p| fl.field(p, m) / 1e3).collect()
                        };
                        field_views::volume_beside(
                            &bounds,
                            &settings.levels,
                            &f,
                            &pieces,
                            progress,
                            &before,
                            &name,
                        )?
                    } else {
                        // Too large for one floor (decided 2026-11-01):
                        // a floor per part, each lattice point taking
                        // its part's.
                        let mut floors = Vec::with_capacity(parts);
                        for k in 0..parts {
                            let (t0, t1) = (
                                len * k as f64 / parts as f64,
                                len * (k + 1) as f64 / parts as f64,
                            );
                            let what = format!("volume, part {} of {parts}", k + 1);
                            floors.push(with_floor(progress, &what, tiles, || {
                                Floor::around(
                                    m,
                                    &bounds.path.plan_between(t0, t1),
                                    bounds.width + margin,
                                    tile,
                                    &floor_ground,
                                )
                            })?);
                        }
                        let most = floors.iter().map(Floor::tiles).max().unwrap_or(0);
                        notes.push(format!(
                            "{name}: one tiled floor would take {} tiles ({:.1} GB): {parts} floors, \
                             one per part of {:.0} m, each of at most {most} tiles of {tile} m \
                             over the ground within {margin} m of its part of the volume; each \
                             point of the volume takes its part's floor (an approximation, see \
                             the theory)",
                            Floor::tiles_under(len, bounds.width, tile, margin),
                            floor_bytes(Floor::tiles_under(len, bounds.width, tile, margin)) / 1e9,
                            len / parts as f64,
                        ));
                        let path = &bounds.path;
                        let f = |ps: &[[f64; 3]]| -> Vec<f64> {
                            ps.iter()
                                .map(|&p| {
                                    let t = path.station([p[0], p[1]]);
                                    let k = ((t / len * parts as f64) as usize).min(parts - 1);
                                    floors[k].field(p, m) / 1e3
                                })
                                .collect()
                        };
                        field_views::volume_beside(
                            &bounds,
                            &settings.levels,
                            &f,
                            &pieces,
                            progress,
                            &before,
                            &name,
                        )?
                    }
                }
                _ => field_views::volume_beside(
                    &bounds,
                    &settings.levels,
                    &kv,
                    &pieces,
                    progress,
                    &before,
                    &name,
                )?,
            };
            let elsewhere = field_views::elsewhere_text(&values);
            if !elsewhere.is_empty() {
                notes.push(format!(
                    "{name}: {elsewhere}{}",
                    if matches!(settings.ground_model, GroundModel::Tiled(_)) {
                        " (there with that volume's tiled floor)"
                    } else {
                        ""
                    }
                ));
            }
            drop(before);
            boxes.push(bounds);
            volumes.push(magnetic::FieldVolume {
                from: spans[run[0]].from.clone(),
                to: spans[run[run.len() - 1]].to.clone(),
                pieces: pieces.len(),
                left_out: None,
                values,
                label: None,
            });
        }
    }
    if let Some(p) = progress {
        p.done
            .store(p.total.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    notes.extend(model3d.as_ref().and_then(Charges3d::equipment_note));
    Ok((
        ElectricField {
            model: settings.model,
            height: settings.height,
            limit_kv_m: limit,
            charges: rows,
            profiles,
            points,
            cuts,
            volumes,
            notes,
        },
        model3d,
    ))
}

// ---------------------------------------------------------------------------
// The reference ground: a tiled conducting floor.

/// The ground as a conducting floor of tiles (decided 2026-10-29: "a
/// comparison with a tiled floor … in a valley area as well as flatland").
/// Around a profile's station, square tiles of side `fine` within
/// `fine_along` along the line and the profile's width and `fine_margin`
/// across it, of side `coarse` beyond, to `reach` every way; each tile a
/// quadrilateral on the terrain carrying a uniform charge per square metre,
/// solved so that the floor is at zero potential at every tile's centre
/// under the line's charges (\\( A\,\sigma = -\varphi_{line} \\)). The
/// field: the line's charges and the tiles'. A reference for the plane
/// under each point: it follows hollows and ridges; its own errors are the
/// tiles' size and the floor's end at `reach` (measured on level ground,
/// where the plane is exact).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TiledFloor {
    /// Fine tiles' side, m.
    pub fine: f64,
    /// Coarse tiles' side, m (a whole multiple of `fine`).
    pub coarse: f64,
    /// Fine tiles this far along the line either side of the station, m.
    pub fine_along: f64,
    /// And this far beyond the profile's width across, m.
    pub fine_margin: f64,
    /// The floor reaches this far every way, m.
    pub reach: f64,
}

impl Default for TiledFloor {
    fn default() -> Self {
        Self {
            fine: 2.0,
            coarse: 8.0,
            fine_along: 30.0,
            fine_margin: 10.0,
            reach: 200.0,
        }
    }
}

/// The ground model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum GroundModel {
    /// A plane fitted under each point, the charges' images in it.
    Plane,
    /// The profiles over a tiled conducting floor ([`TiledFloor`]).
    Tiled(TiledFloor),
}

/// A floor's frame in plan: stations along `ahead` (unit) from `origin`,
/// offsets to its right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Station 0, offset 0.
    pub origin: [f64; 2],
    /// Ahead (unit).
    pub ahead: [f64; 2],
}

impl Frame {
    fn plan(&self, t: f64, s: f64) -> [f64; 2] {
        // Right of ahead: (ahead.y, −ahead.x).
        [
            self.origin[0] + t * self.ahead[0] + s * self.ahead[1],
            self.origin[1] + t * self.ahead[1] - s * self.ahead[0],
        ]
    }

    fn of(axis: &Axis) -> Self {
        Self {
            origin: axis.plan(0.0, 0.0),
            ahead: axis.u,
        }
    }

    /// A vertical cut's frame: station 0 on it, its offsets to the right.
    pub fn of_cut(origin: [f64; 2], right: [f64; 2]) -> Self {
        Self {
            origin,
            ahead: [-right[1], right[0]],
        }
    }
}

/// A tiled floor solved under the line's charges: its tiles and their
/// charges per square metre (per frequency).
pub struct Floor {
    panels: Vec<Panel>,
    sigma: Vec<Vec<C>>,
    /// The structures' steel standing on it and its charges per metre,
    /// per frequency.
    steel: Vec<SteelPiece>,
    steel_q: Vec<Vec<C>>,
}

impl Floor {
    /// The floor of `settings` around station `t0` of `frame`, its fine
    /// tiles to `across` either side (plus the floor's margin), solved
    /// under `charges`; the ground's elevation from `ground`.
    pub fn solve(
        charges: &Charges3d,
        frame: Frame,
        t0: f64,
        across: f64,
        floor: &TiledFloor,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> Result<Self, String> {
        let panels = floor_panels(frame, t0, across, floor, ground);
        let steel = charges.steel_on(&panels);
        let (sigma, steel_q) = solve_floor(&panels, &steel, charges)?;
        Ok(Self {
            panels,
            sigma,
            steel,
            steel_q,
        })
    }

    /// The floor under a volume: square tiles of side `tile` along `path`
    /// (its stations beyond its ends too), `width` and
    /// `margin` either side, and as far beyond its ends.
    pub fn under(
        charges: &Charges3d,
        path: &field_views::Path,
        width: f64,
        tile: f64,
        margin: f64,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> Result<Self, String> {
        if !(tile.is_finite() && tile > 0.0) {
            return Err(format!("a tile above 0 m, not {tile}"));
        }
        let place = |t: f64, s: f64| {
            let p = path.place_beyond(t, s);
            [p[0], p[1], ground(p[0], p[1])]
        };
        let (t0, t1) = (-margin, path.length() + margin);
        let half = width + margin;
        let (nt, ns) = (
            ((t1 - t0) / tile).ceil() as usize,
            (2.0 * half / tile).ceil() as usize,
        );
        let mut panels = Vec::with_capacity(nt * ns);
        for a in 0..nt {
            for b in 0..ns {
                let (t, s) = (t0 + a as f64 * tile, -half + b as f64 * tile);
                panels.push(panel(&place, t, s, tile));
            }
        }
        let steel = charges.steel_on(&panels);
        let (sigma, steel_q) = solve_floor(&panels, &steel, charges)?;
        Ok(Self {
            panels,
            sigma,
            steel,
            steel_q,
        })
    }

    /// The tiles of the floor [`Floor::under`] lays under a volume.
    pub fn tiles_under(length: f64, width: f64, tile: f64, margin: f64) -> usize {
        let nt = ((length + 2.0 * margin) / tile).ceil() as usize;
        let ns = (2.0 * (width + margin) / tile).ceil() as usize;
        nt.saturating_mul(ns)
    }

    /// A floor of square tiles of side `tile` on a plan grid (along the
    /// line from the first to the last of `core`), every tile whose centre
    /// lies within `reach` of the line `core` (plan points) in plan,
    /// solved under `charges`; the ground's elevation from `ground`
    /// (decided 2026-11-01: the floor of a part of a volume, the ground
    /// within the margin by distance — a line angle's other leg, a line
    /// nearby — and no tiles folding over each other at an angle).
    pub fn around(
        charges: &Charges3d,
        core: &[[f64; 2]],
        reach: f64,
        tile: f64,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> Result<Self, String> {
        if !(tile.is_finite() && tile > 0.0) {
            return Err(format!("a tile above 0 m, not {tile}"));
        }
        let cells = plan_cells(core, reach, tile);
        let (o, u, v) = plan_frame(core);
        let place = |a: f64, b: f64| {
            let x = o[0] + a * u[0] + b * v[0];
            let y = o[1] + a * u[1] + b * v[1];
            [x, y, ground(x, y)]
        };
        let panels: Vec<Panel> = cells
            .iter()
            .map(|&(a, b)| panel(&place, a, b, tile))
            .collect();
        let steel = charges.steel_on(&panels);
        let (sigma, steel_q) = solve_floor(&panels, &steel, charges)?;
        Ok(Self {
            panels,
            sigma,
            steel,
            steel_q,
        })
    }

    /// E (rms) at `p`, V/m: the line's charges, the floor's and its
    /// steel's.
    pub fn field(&self, p: [f64; 3], charges: &Charges3d) -> f64 {
        floor_field(p, self, charges)
    }

    /// The pieces of steel solved with it.
    pub fn steel_pieces(&self) -> usize {
        self.steel.len()
    }

    /// Its tiles.
    pub fn tiles(&self) -> usize {
        self.panels.len()
    }
}

impl TiledFloor {
    /// The tiles of a floor whose fine part reaches `across` either side
    /// of its station (plus the margin).
    pub fn tiles(&self, across: f64) -> usize {
        let n_fine = (self.coarse / self.fine).round().max(1.0) as usize;
        let cells = 2 * (self.reach / self.coarse).ceil() as usize;
        let fine_t = ((2.0 * self.fine_along) / self.coarse).ceil() as usize + 1;
        let fine_s = ((2.0 * (across + self.fine_margin)) / self.coarse).ceil() as usize + 1;
        let fine = fine_t.min(cells) * fine_s.min(cells);
        cells * cells - fine + fine * n_fine * n_fine
    }

    /// About how long a floor of `tiles` takes to solve on this computer,
    /// s (measured here, 2026-10-31, 10 cores): its table and the line's
    /// potential at its tiles, some 0.8 s at 4 660 tiles, growing with the
    /// tiles' square; its LU on all cores (faer), some 0.4 s, growing with
    /// their cube. The run's progress corrects it by the floors solved.
    pub fn seconds(tiles: usize) -> f64 {
        let r = tiles as f64 / 4660.0;
        0.8 * r * r + 0.4 * r * r * r
    }
}

/// A plan frame along `core`: its first point, the unit direction to its
/// last (else along its first straight, else east) and the left normal.
fn plan_frame(core: &[[f64; 2]]) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let o = core[0];
    let dir = |a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy);
        (l > 1e-9).then(|| [dx / l, dy / l])
    };
    let u = dir(o, core[core.len() - 1])
        .or_else(|| core.get(1).and_then(|&b| dir(o, b)))
        .unwrap_or([1.0, 0.0]);
    (o, u, [-u[1], u[0]])
}

/// The plan distance from `p` to the line through `core`.
fn plan_distance(core: &[[f64; 2]], p: [f64; 2]) -> f64 {
    if core.len() == 1 {
        return (p[0] - core[0][0]).hypot(p[1] - core[0][1]);
    }
    core.windows(2)
        .map(|w| {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l2 = (dx * dx + dy * dy).max(1e-18);
            let u = (((p[0] - w[0][0]) * dx + (p[1] - w[0][1]) * dy) / l2).clamp(0.0, 1.0);
            (p[0] - w[0][0] - u * dx).hypot(p[1] - w[0][1] - u * dy)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The cells ([`plan_frame`] coordinates of their corner) of a floor
/// around `core`: every square of side `tile` whose centre lies within
/// `reach` of it.
fn plan_cells(core: &[[f64; 2]], reach: f64, tile: f64) -> Vec<(f64, f64)> {
    let (o, u, v) = plan_frame(core);
    let local = |p: [f64; 2]| {
        let d = [p[0] - o[0], p[1] - o[1]];
        (d[0] * u[0] + d[1] * u[1], d[0] * v[0] + d[1] * v[1])
    };
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for &p in core {
        let (a, b) = local(p);
        lo = [lo[0].min(a), lo[1].min(b)];
        hi = [hi[0].max(a), hi[1].max(b)];
    }
    let (a0, b0) = (lo[0] - reach, lo[1] - reach);
    let na = ((hi[0] + reach - a0) / tile).ceil() as usize;
    let nb = ((hi[1] + reach - b0) / tile).ceil() as usize;
    let mut out = Vec::new();
    for i in 0..na {
        for j in 0..nb {
            let (a, b) = (a0 + i as f64 * tile, b0 + j as f64 * tile);
            let (ca, cb) = (a + 0.5 * tile, b + 0.5 * tile);
            let c = [o[0] + ca * u[0] + cb * v[0], o[1] + ca * u[1] + cb * v[1]];
            if plan_distance(core, c) <= reach {
                out.push((a, b));
            }
        }
    }
    out
}

/// How a volume of `length` along its run and `width` either side is
/// floored (decided 2026-11-01: "split only when it doesn't fit"): one
/// floor along the whole run and `margin` beyond when it fits
/// [`floor_memory`] — `(1, its tiles)` —, else `parts` equal parts of the
/// run each with its own floor over the ground within `width + margin`
/// of its part ([`Floor::around`]), each part as long as `margin` (the
/// time of the floors, growing with the cube of their tiles, is least
/// there): `(parts, the tiles of a straight part's floor)`, an upper
/// bound of each part's.
pub fn volume_parts(length: f64, width: f64, tile: f64, margin: f64) -> (usize, usize) {
    let one = Floor::tiles_under(length, width, tile, margin);
    if floor_bytes(one) <= floor_memory() {
        return (1, one);
    }
    let parts = (length / margin.max(tile)).ceil().max(2.0) as usize;
    let core = length / parts as f64;
    let side = 2.0 * (width + margin);
    let tiles =
        (((core + side) / tile).ceil() as usize).saturating_mul((side / tile).ceil() as usize);
    (parts, tiles)
}

/// The memory a floor of `tiles` takes while it is solved, bytes: its
/// table of coefficients and faer's factors of it (8 bytes each, two
/// copies of tiles² coefficients).
pub fn floor_bytes(tiles: usize) -> f64 {
    16.0 * (tiles as f64).powi(2)
}

/// The smallest tile, m, from `from` up in steps of 0.5 m to `to`, whose
/// floor (`tiles` of a tile size) fits [`floor_memory`]: what a window
/// offers at least, so that a run is not refused for its memory (decided
/// 2026-11-12). `None`: not even `to` fits.
pub fn smallest_tile(from: f64, to: f64, tiles: impl Fn(f64) -> usize) -> Option<f64> {
    let mut t = from;
    while t <= to + 1e-9 {
        if floor_bytes(tiles(t)) <= floor_memory() {
            return Some(t);
        }
        t += 0.5;
    }
    None
}

/// The most memory one floor may take by default, bytes (decided
/// 2026-10-31: laptops of 16 to 32 GB): 2 GB, some 11 000 tiles. A larger
/// floor is refused, said, rather than slowing the computer down by
/// swapping. The applications may set another limit
/// ([`set_floor_memory`]; decided 2026-11-12: a setting of the whole
/// software, offered up to the memory this computer has).
pub const FLOOR_MEMORY: f64 = 2.0e9;

/// The limit in force, bytes (0: the default, [`FLOOR_MEMORY`]).
static FLOOR_LIMIT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The most memory one floor may take now, bytes: what the application
/// set ([`set_floor_memory`]), else [`FLOOR_MEMORY`].
pub fn floor_memory() -> f64 {
    match FLOOR_LIMIT.load(std::sync::atomic::Ordering::Relaxed) {
        0 => FLOOR_MEMORY,
        b => b as f64,
    }
}

/// Sets the most memory one floor may take, bytes (none: the default).
pub fn set_floor_memory(bytes: Option<f64>) {
    let b = bytes
        .filter(|b| b.is_finite() && *b > 0.0)
        .map_or(0, |b| b as u64);
    FLOOR_LIMIT.store(b, std::sync::atomic::Ordering::Relaxed);
}

/// How many floors of `tiles` are solved at the same time: at most 2 (each
/// LU already on all cores with faer: 4 real spans' profiles 5.8 s one at
/// a time, 4.5 s two, 4.3 s four) and as many as 1 GB holds (some 350 MB
/// for a profile's 4 660 tiles).
fn floors_at_once(tiles: usize) -> usize {
    let by_memory = (1.0e9 / floor_bytes(tiles).max(1.0)).floor() as usize;
    (field_views::threads() / 2).min(by_memory).clamp(1, 2)
}

/// Runs `solve` (a floor of `tiles`) with `progress` saying so (its
/// time counted apart from the points').
fn with_floor<T>(
    progress: Option<&Progress>,
    what: &str,
    tiles: usize,
    solve: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    if floor_bytes(tiles) > floor_memory() {
        return Err(format!(
            "{what}: a tiled floor of {tiles} tiles would take {:.1} GB of memory (at most {:.0} GB): \
             coarser tiles, a smaller width or floor margin, or the plane under each point",
            floor_bytes(tiles) / 1e9,
            floor_memory() / 1e9
        ));
    }
    let token = progress.map(|p| {
        p.set_stage(format!("{what}: a tiled floor of {tiles} tiles"));
        p.floor_begins(tiles)
    });
    let out = solve();
    if let (Some(p), Some(t)) = (progress, token) {
        p.floor_ends(t);
        p.set_stage(String::new());
    }
    out
}

/// A volume's floor reaches this far beyond it every way, m.
pub const VOLUME_MARGIN: f64 = 100.0;

/// Quadrature points per tile side.
const Q: usize = 6;

/// A tile of the floor.
struct Panel {
    centre: [f64; 3],
    area: f64,
    size: f64,
    sub: Vec<[f64; 3]>,
    /// Its corners (in order round it).
    corners: [[f64; 3]; 4],
    /// Its unit normal.
    normal: [f64; 3],
}

/// A tile: the quadrilateral of side `size` from station `t` and offset
/// `s` of `place` (plan station and offset to a point on the ground).
fn panel(place: &dyn Fn(f64, f64) -> [f64; 3], t: f64, s: f64, size: f64) -> Panel {
    let c = [
        place(t, s),
        place(t + size, s),
        place(t + size, s + size),
        place(t, s + size),
    ];
    let d1: [f64; 3] = std::array::from_fn(|k| c[2][k] - c[0][k]);
    let d2: [f64; 3] = std::array::from_fn(|k| c[3][k] - c[1][k]);
    let x = [
        d1[1] * d2[2] - d1[2] * d2[1],
        d1[2] * d2[0] - d1[0] * d2[2],
        d1[0] * d2[1] - d1[1] * d2[0],
    ];
    let area = 0.5 * (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
    let mut sub = Vec::with_capacity(Q * Q);
    for i in 0..Q {
        for j in 0..Q {
            sub.push(place(
                t + size * (i as f64 + 0.5) / Q as f64,
                s + size * (j as f64 + 0.5) / Q as f64,
            ));
        }
    }
    let n = if area > 0.0 {
        x.map(|v| v / (2.0 * area))
    } else {
        [0.0, 0.0, 1.0]
    };
    Panel {
        centre: std::array::from_fn(|k| 0.25 * (c[0][k] + c[1][k] + c[2][k] + c[3][k])),
        area,
        size,
        sub,
        corners: c,
        normal: n,
    }
}

/// The floor's tiles around station `t0` of a span's axis.
fn floor_panels(
    frame: Frame,
    t0: f64,
    width: f64,
    floor: &TiledFloor,
    ground: &dyn Fn(f64, f64) -> f64,
) -> Vec<Panel> {
    let place = |t: f64, s: f64| {
        let p = frame.plan(t, s);
        [p[0], p[1], ground(p[0], p[1])]
    };
    let quad = |t: f64, s: f64, size: f64| panel(&place, t, s, size);
    let n_fine = (floor.coarse / floor.fine).round().max(1.0) as usize;
    let fine = floor.coarse / n_fine as f64;
    let cells = (floor.reach / floor.coarse).ceil() as i64;
    let across = width + floor.fine_margin;
    let mut out = Vec::new();
    for a in -cells..cells {
        for b in -cells..cells {
            let (t, s) = (t0 + a as f64 * floor.coarse, b as f64 * floor.coarse);
            let near = t + floor.coarse > t0 - floor.fine_along
                && t < t0 + floor.fine_along
                && s + floor.coarse > -across
                && s < across;
            if near {
                for i in 0..n_fine {
                    for j in 0..n_fine {
                        out.push(quad(t + i as f64 * fine, s + j as f64 * fine, fine));
                    }
                }
            } else {
                out.push(quad(t, s, floor.coarse));
            }
        }
    }
    out
}

impl Charges3d {
    /// The pieces of the steel standing on the floor of `panels` (their
    /// middle within its extent in plan); the structures with equipment there
    /// are kept for [`Self::equipment_note`].
    fn steel_on(&self, panels: &[Panel]) -> Vec<SteelPiece> {
        if (self.steel.is_empty() && self.equipped.is_empty()) || panels.is_empty() {
            return Vec::new();
        }
        let on = within(panels);
        let there = (self.equipped.iter().enumerate()).filter(|(_, e)| on(&e.at));
        (self.met.lock().unwrap_or_else(|e| e.into_inner())).extend(there.map(|(k, _)| k));
        let on_it = |s: &&SteelPiece| on(&[s.mid()[0], s.mid()[1]]);
        self.steel.iter().filter(on_it).copied().collect()
    }

    /// That the equipment of the structures on the floors solved is not in
    /// their steel; none: no such structure.
    fn equipment_note(&self) -> Option<String> {
        let met = self.met.lock().unwrap_or_else(|e| e.into_inner());
        let shown: Vec<&str> = (met.iter().take(10))
            .map(|&k| self.equipped[k].structure.as_str())
            .collect();
        (!met.is_empty()).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: the equipment on {} structure(s) is not in the earthed \
                 steel: {}{}. Left out: its boxes at earth potential. Why it can be unsafe: the \
                 field at the surface of a piece, and just beside it, is higher than computed \
                 here. To make it safe: do not take a value near a piece from this result; assess \
                 the field there apart, or keep people away from it",
                met.len(),
                shown.join(", "),
                match met.len() - shown.len() {
                    0 => String::new(),
                    n => format!(" and {n} more"),
                }
            )
        })
    }
}

/// Whether a place in plan lies within the extent of `panels`.
fn within(panels: &[Panel]) -> impl Fn(&[f64; 2]) -> bool + use<> {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in panels {
        for c in &p.corners {
            for k in 0..2 {
                lo[k] = lo[k].min(c[k]);
                hi[k] = hi[k].max(c[k]);
            }
        }
    }
    move |m| (0..2).all(|k| m[k] >= lo[k] && m[k] <= hi[k])
}

/// Per frequency of the line's charges, a charge for each unknown.
type PerFrequency = Vec<Vec<C>>;

/// The tiles' charges per square metre and the steel's per metre, per
/// frequency of the line's charges: zero potential at every tile's centre
/// and on every piece of steel.
fn solve_floor(
    panels: &[Panel],
    steel: &[SteelPiece],
    charges: &Charges3d,
) -> Result<(PerFrequency, PerFrequency), String> {
    let tiles = panels.len();
    let n = tiles + steel.len();
    if floor_bytes(n) > floor_memory() {
        return Err(format!(
            "a tiled floor of {tiles} tiles and {} pieces of steel would take {:.1} GB of memory (at most {:.0} GB)",
            steel.len(),
            floor_bytes(n) / 1e9,
            floor_memory() / 1e9
        ));
    }
    // Where the potential is held at zero: tiles' centres, then the
    // steel's surfaces.
    let at: Vec<[f64; 3]> = panels
        .iter()
        .map(|p| p.centre)
        .chain(steel.iter().map(SteelPiece::surface))
        .collect();
    let w = 1.0 / (Q * Q) as f64;
    // The potential coefficients column by column on all cores, into one
    // column-major table (n² coefficients: some 170 MB at 4 600 tiles).
    let coefficient = |i: usize, j: usize| -> f64 {
        let ci = at[i];
        if j >= tiles {
            // A piece of steel, 1 C/m (on itself: a thin wire of its
            // radius).
            return steel[j - tiles].potential(ci);
        }
        let pj = &panels[j];
        if i == j {
            // A disc of the tile's area, at its centre.
            (pj.area / PI).sqrt() / (2.0 * EPS0)
        } else if dist(ci, pj.centre) > 4.0 * pj.size {
            K * pj.area / dist(ci, pj.centre)
        } else {
            pj.sub
                .iter()
                .map(|q| K * pj.area * w / dist(ci, *q).max(1e-6))
                .sum()
        }
    };
    let mut table = vec![0.0; n * n];
    std::thread::scope(|scope| {
        let per = n.div_ceil(field_views::threads()).max(1);
        for (c, cols) in table.chunks_mut(per * n).enumerate() {
            scope.spawn(move || {
                for (k, col) in cols.chunks_mut(n).enumerate() {
                    let j = c * per + k;
                    for (i, v) in col.iter_mut().enumerate() {
                        *v = coefficient(i, j);
                    }
                }
            });
        }
    });
    // LU with partial pivoting on all cores (faer; decided 2026-10-31: some
    // 20 times nalgebra's on one core at 4 600 tiles, the same values to
    // 1e-14).
    let lu = faer::MatRef::from_column_major_slice(&table, n, n).partial_piv_lu();
    drop(table);
    let mut out = Vec::new();
    let mut out_steel = Vec::new();
    for (_, polys) in &charges.groups {
        // The line's potential at every tile and piece of steel, on all
        // cores (every piece of the line at each: seconds on one core for
        // a long line).
        let line_at = |p: &[f64; 3]| -> C {
            polys
                .iter()
                .map(|poly| poly.charge * poly.potential(*p))
                .sum()
        };
        let phi: Vec<C> = std::thread::scope(|scope| {
            let chunk = n.div_ceil(field_views::threads()).max(1);
            let handles: Vec<_> = at
                .chunks(chunk)
                .map(|c| scope.spawn(move || c.iter().map(line_at).collect::<Vec<C>>()))
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().expect("a tile's potential"))
                .collect()
        });
        // The real and imaginary parts as two right-hand sides.
        let rhs =
            faer::Mat::<f64>::from_fn(n, 2, |i, k| if k == 0 { -phi[i].re } else { -phi[i].im });
        let x = faer::linalg::solvers::Solve::solve(&lu, &rhs);
        if (0..n).any(|i| !(x[(i, 0)].is_finite() && x[(i, 1)].is_finite())) {
            return Err("the tiled floor's system could not be solved".into());
        }
        out.push((0..tiles).map(|i| C::new(x[(i, 0)], x[(i, 1)])).collect());
        out_steel.push((tiles..n).map(|i| C::new(x[(i, 0)], x[(i, 1)])).collect());
    }
    Ok((out, out_steel))
}

/// E (rms) at `p` over the tiled floor, V/m: the line's charges, the
/// tiles' and the steel's.
fn floor_field(p: [f64; 3], floor: &Floor, charges: &Charges3d) -> f64 {
    let (panels, sigma) = (&floor.panels, &floor.sigma);
    let mut inv = Vec::new();
    let direct = charges.sums(p, &mut inv);
    let w = 1.0 / (Q * Q) as f64;
    let mut sum = 0.0;
    for (g, d) in direct.iter().enumerate() {
        let mut e = *d;
        if let Some(qs) = floor.steel_q.get(g) {
            for (piece, &q) in floor.steel.iter().zip(qs) {
                let f = segment_field(piece.a, piece.b, p);
                for k in 0..3 {
                    e[k] += q * f[k];
                }
            }
        }
        for (pj, &s) in panels.iter().zip(&sigma[g]) {
            let mut add = |q: [f64; 3], a: f64| {
                let r = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
                let r2 = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).max(1e-12);
                let r3 = r2 * r2.sqrt();
                for k in 0..3 {
                    e[k] += s * (K * a * r[k] / r3);
                }
            };
            let d = dist(p, pj.centre);
            if d > 4.0 * pj.size {
                add(pj.centre, pj.area);
            } else if d > 1.5 * pj.size {
                for q in &pj.sub {
                    add(*q, pj.area * w);
                }
            } else {
                // Close to the tile: points closer together than the
                // distance to its plane (some per cent off otherwise a
                // metre above a coarse tile).
                let r = [
                    p[0] - pj.centre[0],
                    p[1] - pj.centre[1],
                    p[2] - pj.centre[2],
                ];
                let h = (r[0] * pj.normal[0] + r[1] * pj.normal[1] + r[2] * pj.normal[2])
                    .abs()
                    .max(0.1);
                let k = ((2.0 * pj.size / h).ceil() as usize).clamp(Q, 96);
                let c = &pj.corners;
                let a = pj.area / (k * k) as f64;
                for i in 0..k {
                    let u = (i as f64 + 0.5) / k as f64;
                    for j in 0..k {
                        let v = (j as f64 + 0.5) / k as f64;
                        let q: [f64; 3] = std::array::from_fn(|m| {
                            (1.0 - u) * (1.0 - v) * c[0][m]
                                + u * (1.0 - v) * c[1][m]
                                + u * v * c[2][m]
                                + (1.0 - u) * v * c[3][m]
                        });
                        add(q, a);
                    }
                }
            }
        }
        let r = rms(&e);
        sum += r * r;
    }
    sum.sqrt()
}

/// A 2D line charge: across, height, per frequency the charge per metre.
type LineCharge = (f64, f64, Vec<(f64, C)>);

/// A cross-section's line charges for the 2D model: (across, height above
/// the cross-section's ground, per frequency the charge per metre), from
/// its own wires (decided 2026-10-31: against hvlbuzz the span's mean
/// cross-section read the field 3–4 % low where the wires hang lowest):
/// \\( q = P^{-1} V \\) of this cross-section, the bundle's charge shared by
/// its subconductors.
fn own_charges_2d(
    cs: &CrossSection,
    voltages: &[CircuitVoltage],
    notes: &mut Vec<String>,
) -> Vec<LineCharge> {
    let per_f = cross_section_charges(cs, voltages, &mut BTreeMap::new(), notes);
    cs.wires
        .iter()
        .enumerate()
        .map(|(k, w)| {
            (
                // Left is positive in the 2D frame.
                -w.offset,
                w.elevation - cs.ground.elevation,
                per_f.iter().map(|(f, q)| (*f, q[k])).collect(),
            )
        })
        .collect()
}

/// E (rms) at `(y, z)` of 2D line charges over level ground, V/m.
fn field_2d(lines: &[LineCharge], y: f64, z: f64) -> f64 {
    let mut by_f: Vec<(f64, [C; 2])> = Vec::new();
    for (yk, zk, list) in lines {
        let f = line_field(*yk, *zk, y, z);
        for &(freq, q) in list {
            let e = match by_f.iter_mut().find(|e| e.0 == freq) {
                Some(e) => e,
                None => {
                    by_f.push((freq, [C::new(0.0, 0.0); 2]));
                    by_f.last_mut().expect("pushed")
                }
            };
            e.1[0] += q * f[0];
            e.1[1] += q * f[1];
        }
    }
    by_f.iter()
        .map(|(_, e)| e[0].norm_sqr() + e[1].norm_sqr())
        .sum::<f64>()
        .sqrt()
}

// ---------------------------------------------------------------------------
// Kept for later, CSV out (the OHL-Design window, 2026-10-29).

/// The ground [`run`] takes where no terrain gives it: straight between
/// the structures' feet and level across, by the nearest span. Owned (for
/// the field computed later, on another thread).
pub fn feet_ground(line: &ohl_line::Line) -> impl Fn(f64, f64) -> f64 + Send + Sync + 'static {
    let axes: Vec<Axis> = cross_section::line_spans(line)
        .iter()
        .filter_map(|s| Axis::of(line, s).ok())
        .collect();
    move |x: f64, y: f64| {
        let mut best: Option<(f64, f64)> = None;
        for a in &axes {
            let (t, s) = a.local(&[x, y, 0.0]);
            let tc = t.clamp(0.0, a.length);
            let d = (t - tc).hypot(s);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, a.ground(None, tc, 0.0)));
            }
        }
        best.map_or(0.0, |b| b.1)
    }
}

/// The results as CSV: one row per profile point, given point and cut
/// point (kV/m; a cut's rows with its label in the column before the last;
/// last each row's status against the limit).
pub fn csv(e: &ElectricField) -> String {
    use std::fmt::Write;
    let mut out = String::from(
        "kind,from,to,station_m,name,x,y,z,offset_m,height_m,e_kv_m,limit_kv_m,margin_kv_m,label,status\n",
    );
    let written = Written::new(e.limit_kv_m, &e.notes);
    let num = |x: Option<f64>| x.map_or(String::new(), |v| format!("{v:.4}"));
    let row = |out: &mut String,
               kind: &str,
               from: &str,
               to: &str,
               at: Option<f64>,
               p: &FieldPoint,
               label: &str,
               status: &str| {
        let [value, limit, margin] = written.cells(p.e_kv_m);
        let _ = writeln!(
            out,
            "{kind},{},{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{value},{limit},{margin},{},{status}",
            csv_field(from),
            csv_field(to),
            num(at),
            csv_field(&p.name),
            p.x,
            p.y,
            p.z,
            p.offset,
            p.height,
            csv_field(label),
        );
    };
    for pr in &e.profiles {
        for p in &pr.points {
            let status = written.place(p.e_kv_m, p.height);
            row(
                &mut out,
                "profile",
                &pr.from,
                &pr.to,
                Some(pr.at),
                p,
                "",
                status,
            );
        }
    }
    for p in &e.points {
        let status = written.place(p.e_kv_m, p.height);
        row(&mut out, "point", "", "", None, p, "", status);
    }
    for c in &e.cuts {
        let v = &c.values;
        let nc = v.offsets.len();
        let status = written.cut(v, e.height);
        for (r, &z) in v.elevations.iter().enumerate() {
            for (k, &s) in v.offsets.iter().enumerate() {
                let xy = v.cut.at(s);
                let kv = v.values[r * nc + k];
                let p = FieldPoint {
                    name: String::new(),
                    x: xy[0],
                    y: xy[1],
                    z,
                    offset: s,
                    height: v.ground[k].map_or(f64::NAN, |g| z - g),
                    e_kv_m: kv,
                    margin_kv_m: e.limit_kv_m.map(|l| l - kv),
                };
                row(
                    &mut out,
                    "cut",
                    &c.from,
                    &c.to,
                    Some(c.at),
                    &p,
                    c.label.as_deref().unwrap_or(""),
                    status(r * nc + k),
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wire at or below the ground takes no charge; the others keep the
    /// one they have without it (2026-12-24: before, every wire of the
    /// cross-section lost its charge, a field of 0).
    #[test]
    fn a_wire_below_the_ground_leaves_the_others_their_charge() {
        use crate::cross_section::{
            BundleData, CrossWire, Ground, PhaseData, Station, StationAt, WireData,
        };
        let wire = |offset: f64, height: f64| CrossWire {
            section: format!("S{offset}"),
            span: 0,
            offset,
            height,
            elevation: height,
            length: 300.0,
            bundle: BundleData {
                count: 1,
                spacing: None,
                rotation_deg: 0.0,
            },
            wire: WireData {
                cable: "w".into(),
                diameter: 0.028,
                gmr: None,
                resistance: None,
                resistance_is_dc: false,
                temperature_c: 20.0,
            },
            phase: Some(PhaseData {
                system: "1".into(),
                index: 0,
                label: "A".into(),
                circuit: String::new(),
                kind: SystemKind::Ac,
                voltage_kv: 110.0,
                highest_kv: None,
                frequency_hz: Some(50.0),
                angle_deg: 0.0,
            }),
        };
        let of = |wires: Vec<CrossWire>| {
            let cs = CrossSection {
                station: Station {
                    from: "T1".into(),
                    to: "T2".into(),
                    span_length: 300.0,
                    at: StationAt::Fraction(0.5),
                },
                ground: Ground {
                    elevation: 0.0,
                    slope_across: 0.0,
                    soil_resistivity_ohm_m: 100.0,
                    soil_resistivity_assumed: true,
                },
                wires,
                other_lines: Vec::new(),
                notes: Vec::new(),
            };
            let mut notes = Vec::new();
            let q = cross_section_charges(&cs, &[], &mut BTreeMap::new(), &mut notes);
            (q, notes)
        };
        let (alone, none) = of(vec![wire(0.0, 12.0)]);
        let (both, notes) = of(vec![wire(5.0, -0.5), wire(0.0, 12.0)]);
        assert!(none.is_empty() && notes.len() == 1, "{notes:?}");
        assert!(notes[0].contains("S5 span 1"), "{notes:?}");
        assert_eq!(both[0].1.len(), 2);
        assert_eq!(both[0].1[0], C::new(0.0, 0.0));
        assert!(alone[0].1[0].norm() > 0.0);
        assert_eq!(both[0].1[1], alone[0].1[0]);
    }

    /// Earthed steel solved with the floor (decided 2026-10-31): a long
    /// earthed bar parallel to a charged wire over flat ground takes the
    /// induced charge of 2D, \\( q_2 = -\frac{p_{21}}{p_{22}} q_1 \\) (the
    /// potential coefficients with images): the field 1 m above the ground
    /// at the middle, with the bar against without it, as in 2D (the
    /// ratio: the floor's finite extent cancels) — within 0.4 % of the
    /// field (the bar lowers it to 0.88 at 15 m).
    #[test]
    fn an_earthed_bar_takes_its_2d_charge() {
        let q1 = C::new(1e-6, 0.0);
        let (y1, z1) = (0.0, 20.0);
        let (y2, z2, r2) = (6.0, 12.0, 0.05);
        let mut m = Charges3d::default();
        m.push(50.0, &[[-300.0, y1, z1], [300.0, y1, z1]], q1);
        let floor = TiledFloor {
            fine: 4.0,
            coarse: 8.0,
            reach: 120.0,
            ..TiledFloor::default()
        };
        let frame = Frame {
            origin: [0.0, 0.0],
            ahead: [1.0, 0.0],
        };
        let ground = |_: f64, _: f64| 0.0;
        let without = Floor::solve(&m, frame, 0.0, 20.0, &floor, &ground).unwrap();
        m.steel = steel_pieces(&[SteelMember {
            structure: "bar".into(),
            points: vec![[-100.0, y2, z2], [100.0, y2, z2]],
            radius: r2,
        }]);
        // Equipment on a structure on the floor is said, not beyond it.
        let at = |structure: &str, at| EquippedStructure {
            structure: structure.into(),
            at,
        };
        assert_eq!(m.equipment_note(), None);
        m.equipped = vec![at("T9", [2000.0, 0.0])];
        Floor::solve(&m, frame, 0.0, 20.0, &floor, &ground).unwrap();
        assert_eq!(m.equipment_note(), None);
        m.equipped.push(at("T2", [30.0, 5.0]));
        let with = Floor::solve(&m, frame, 0.0, 20.0, &floor, &ground).unwrap();
        let said = m.equipment_note().unwrap();
        assert!(said.contains("on 1 structure(s) is not in the earthed steel: T2. Left"));
        assert_eq!(with.steel_pieces(), 67);
        // 2D: the bar's charge from zero potential on it.
        let p = |a: (f64, f64), b: (f64, f64)| {
            let d = (a.0 - b.0).hypot(a.1 - b.1);
            let di = (a.0 - b.0).hypot(a.1 + b.1);
            (di / d).ln() / (2.0 * PI * EPS0)
        };
        let p22 = (2.0 * z2 / r2).ln() / (2.0 * PI * EPS0);
        let q2 = -p((y1, z1), (y2, z2)) / p22 * q1.re;
        for y in [-15.0, -6.0, 0.0, 6.0, 9.0, 15.0] {
            let e = |q2: f64| {
                let a = line_field(y1, z1, y, 1.0);
                let b = line_field(y2, z2, y, 1.0);
                (q1.re * a[0] + q2 * b[0]).hypot(q1.re * a[1] + q2 * b[1])
            };
            let ratio_2d = e(q2) / e(0.0);
            let ratio_3d = with.field([0.0, y, 1.0], &m) / without.field([0.0, y, 1.0], &m);
            assert!(
                (ratio_3d - ratio_2d).abs() < 0.006,
                "at {y} m: 3D {ratio_3d:.4}, 2D {ratio_2d:.4}"
            );
        }
    }

    /// A long piece's field is the infinite line charge's
    /// \\( \lambda/(2\pi\varepsilon_0\rho) \\), across it.
    #[test]
    fn long_piece_is_the_infinite_line() {
        let e = segment_field([-1e6, 0.0, 0.0], [1e6, 0.0, 0.0], [0.0, 3.0, 4.0]);
        let want = 2.0 * K / 5.0;
        let got = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
        assert!((got - want).abs() < 1e-9 * want, "{got} {want}");
        assert!(e[0].abs() < 1e-9 * want);
        assert!((e[1] / got - 0.6).abs() < 1e-9 && (e[2] / got - 0.8).abs() < 1e-9);
    }

    /// The closed form against Coulomb's law integrated numerically
    /// (Simpson, 20 000 intervals), beside and beyond a piece.
    #[test]
    fn piece_against_numerical_integration() {
        let (a, b): ([f64; 3], [f64; 3]) = ([1.0, 2.0, 3.0], [11.0, -4.0, 8.0]);
        for p in [[4.0, 5.0, 1.0], [15.0, -6.0, 11.0], [0.0, 0.0, 0.0]] {
            let n = 20_000;
            let len = ((b[0] - a[0]) * (b[0] - a[0])
                + (b[1] - a[1]) * (b[1] - a[1])
                + (b[2] - a[2]) * (b[2] - a[2]))
                .sqrt();
            let mut s = [0.0; 3];
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let w = if i == 0 || i == n {
                    1.0
                } else if i % 2 == 1 {
                    4.0
                } else {
                    2.0
                };
                let x: [f64; 3] = std::array::from_fn(|k| a[k] + t * (b[k] - a[k]));
                let r: [f64; 3] = std::array::from_fn(|k| p[k] - x[k]);
                let d3 = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).powf(1.5);
                for k in 0..3 {
                    s[k] += w * r[k] / d3;
                }
            }
            let h = len / n as f64 / 3.0;
            let num: [f64; 3] = std::array::from_fn(|k| K * s[k] * h);
            let e = segment_field(a, b, p);
            for k in 0..3 {
                assert!(
                    (e[k] - num[k]).abs() < 1e-8 * num[k].abs().max(1.0),
                    "{e:?} {num:?}"
                );
            }
        }
    }

    /// One wire over level ground: \\( q = 2\pi\varepsilon_0 V / \ln(2h/r) \\)
    /// from the potential coefficients, and under it at the ground
    /// \\( E = q/(\pi\varepsilon_0 h) \\), straight down — in 2D and from a
    /// long straight 3D wire with its image in the ground plane.
    #[test]
    fn one_wire_over_level_ground() {
        let (h, r, v) = (20.0, 0.015, 100e3);
        let p = crate::earth::potential_coefficient([0.0, h], [0.0, h], r);
        let q = v / p;
        assert!((q - 2.0 * PI * EPS0 * v / (2.0 * h / r).ln()).abs() < 1e-12 * q);
        let want = q / (PI * EPS0 * h);
        let e2 = line_field(0.0, h, 0.0, 0.0);
        assert!(e2[0].abs() < 1e-9 && (e2[1] * q + want).abs() < 1e-9 * want);
        let mut m = Charges3d::default();
        m.push(50.0, &[[-1e5, 0.0, h], [1e5, 0.0, h]], C::new(q, 0.0));
        let plane = GroundPlane {
            point: [0.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        };
        let e3 = m.field([0.0, 0.0, 0.0], &plane);
        assert!((e3 - want).abs() < 1e-6 * want, "{e3} {want}");
        // A tilted plane: the same wire and point turned with it give the
        // same field.
        let th: f64 = 0.3;
        let rot = |p: [f64; 3]| {
            [
                p[0],
                p[1] * th.cos() - p[2] * th.sin(),
                p[1] * th.sin() + p[2] * th.cos(),
            ]
        };
        let mut mt = Charges3d::default();
        mt.push(
            50.0,
            &[rot([-1e5, 0.0, h]), rot([1e5, 0.0, h])],
            C::new(q, 0.0),
        );
        let tilted = GroundPlane {
            point: [0.0, 0.0, 0.0],
            normal: rot([0.0, 0.0, 1.0]),
        };
        let et = mt.field(rot([0.0, 5.0, 1.0]), &tilted);
        let el = m.field([0.0, 5.0, 1.0], &plane);
        assert!((et - el).abs() < 1e-9 * el, "{et} {el}");
    }

    /// A plane fitted to an evenly sloping ground is that slope.
    #[test]
    fn a_fitted_plane() {
        let g = |x: f64, y: f64| 100.0 + 0.1 * x - 0.2 * y;
        let p = GroundPlane::fitted(&g, 10.0, 5.0, 10.0);
        assert!((p.point[2] - 100.0).abs() < 1e-12);
        let n = p.normal;
        assert!((n[0] / n[2] + 0.1).abs() < 1e-12 && (n[1] / n[2] - 0.2).abs() < 1e-12);
        let m = p.mirror([10.0, 5.0, 110.0]);
        assert!(((m[2] - 100.0) + 10.0 * n[2] * n[2]).abs() < 1e-9 || m[2] < 100.0);
    }

    /// Exact: a long wire 20 m above the bottom of a 90° V-valley (its
    /// sides z = |y|): the charge and three images (a 90° wedge). The
    /// plane under each point and the tiled floor against it, 1 m above the
    /// ground across the valley (decided 2026-10-29: "can you test the per
    /// point plane too?").
    #[test]
    fn a_v_valley_exactly() {
        let (h, q) = (20.0, 1e-6);
        let g = |_x: f64, y: f64| y.abs();
        // The exact 2D field: the charge, its mirrors in each side (−q)
        // and in both (+q).
        let exact = |y: f64, z: f64| {
            let mut e = [0.0; 2];
            for (yk, zk, s) in [
                (0.0, h, 1.0),
                (h, 0.0, -1.0),
                (-h, 0.0, -1.0),
                (0.0, -h, 1.0),
            ] {
                let (dy, dz) = (y - yk, z - zk);
                let r2 = dy * dy + dz * dz;
                e[0] += s * q * 2.0 * K * dy / r2;
                e[1] += s * q * 2.0 * K * dz / r2;
            }
            e[0].hypot(e[1])
        };
        let mut m = Charges3d::default();
        m.push(50.0, &[[-2e4, 0.0, h], [2e4, 0.0, h]], C::new(q, 0.0));
        let axis = Axis {
            a: [-2e4, 0.0, 0.0],
            b: [2e4, 0.0, 0.0],
            u: [1.0, 0.0],
            right: [0.0, -1.0],
            length: 4e4,
        };
        // (A floor smaller than the default: the test stays quick.)
        let floor = TiledFloor {
            fine: 2.0,
            coarse: 8.0,
            fine_along: 16.0,
            fine_margin: 4.0,
            reach: 96.0,
        };
        let panels = floor_panels(Frame::of(&axis), 2e4, 26.0, &floor, &g);
        let (sigma, steel_q) = solve_floor(&panels, &[], &m).unwrap();
        let floor_v = Floor {
            panels,
            sigma,
            steel: Vec::new(),
            steel_q,
        };
        let ys: Vec<f64> = (-25..=25).map(|k| k as f64).collect();
        let ex: Vec<f64> = ys.iter().map(|&y| exact(y, y.abs() + 1.0)).collect();
        let top = ex.iter().copied().fold(0.0, f64::max);
        let (mut plane_worst, mut tiled_worst, mut plane_at_top) = (0.0f64, 0.0f64, 0.0);
        for (k, &y) in ys.iter().enumerate() {
            let p = [0.0, y, y.abs() + 1.0];
            let pl = m.field(p, &GroundPlane::fitted(&g, p[0], p[1], 10.0));
            let ti = floor_field(p, &floor_v, &m);
            plane_worst = plane_worst.max((pl - ex[k]).abs() / top);
            tiled_worst = tiled_worst.max((ti - ex[k]).abs() / top);
            if ex[k] == top {
                plane_at_top = (pl - ex[k]) / ex[k];
            }
        }
        eprintln!(
            "V-valley: exact largest {top:.1} V/m; plane under each point off by at most {:.1} % of it ({:+.1} % at the largest); tiled floor at most {:.1} %",
            plane_worst * 100.0,
            plane_at_top * 100.0,
            tiled_worst * 100.0
        );
        // (4.8 % with the default floor, 8.5 % with this smaller one.)
        assert!(tiled_worst < 0.10, "{tiled_worst}");
        assert!(
            plane_worst > tiled_worst,
            "the plane is the less exact here"
        );
    }

    /// The smallest tile offered keeps a volume's floor within the memory
    /// a floor may take; a larger tile fits too, a smaller one would not.
    #[test]
    fn the_smallest_tile_fits_the_memory() {
        let tiles = |t| volume_parts(2000.0, 60.0, t, VOLUME_MARGIN).1;
        let t = smallest_tile(2.0, 32.0, tiles).unwrap();
        assert!(floor_bytes(tiles(t)) <= floor_memory());
        assert!(t == 2.0 || floor_bytes(tiles(t - 0.5)) > floor_memory());
        assert_eq!(smallest_tile(2.0, 2.0, |_| 1_000_000), None);
    }
}
