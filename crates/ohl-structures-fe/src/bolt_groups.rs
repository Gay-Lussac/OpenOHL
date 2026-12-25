// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The force each bolt of a group carries (stage 4.5 of the joint details,
//! 2026-11-19: the checks of the joints themselves; built, in active
//! development, not approved yet). No code's rule here — the mechanics the
//! joint checks share; the design codes' plugins check each bolt
//! (`joint-check-groups`), the structure application gathers the groups
//! and their forces (`ohl_structure_link::joint_groups`).
//!
//! **The elastic method** (Kulak, G. L., Fisher, J. W. and Struik, J. H. A.,
//! *Guide to Design Criteria for Bolted and Riveted Joints*, 2nd ed.,
//! Wiley, New York, 1987, its chapter on eccentrically loaded joints — the
//! guide ASCE 10-97's commentary cites as Kulak et al. 1988): the part the
//! bolts hold is rigid and every bolt equally stiff, so a force through the
//! group's centroid is shared equally and a moment about it in proportion
//! to each bolt's distance from the centroid, square to its radius:
//!
//! f_k = F / n + M_c (ẑ × r_k) / Σ_j |r_j|²,  M_c = M + (a − c) × F
//!
//! with c the centroid, r_k = p_k − c, a the point the force acts at. It is
//! the simpler and the more conservative of the guide's two analyses (the
//! ultimate-strength one lets ductile bolts share more): an assumption **on
//! the safe side** for bolts that bear. One bolt (or bolts all at the
//! centroid) cannot carry a moment: [`Elastic::shared`] false — the caller
//! says so (a pin), never a share.

use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};

/// A point or vector in a plane, m or N.
pub type V2 = [f64; 2];
/// A point or vector in the structure's axes.
pub type V3 = [f64; 3];

/// A plane: its origin, two axes in it and its normal (unit, right-handed:
/// u × v = n).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// The origin, m.
    pub origin: V3,
    /// First axis in the plane (unit).
    pub u: V3,
    /// Second axis in the plane (unit), n × u.
    pub v: V3,
    /// The normal (unit).
    pub n: V3,
}

impl Plane {
    /// The plane through `origin` square to `normal` (none: no normal);
    /// `u` along `towards` laid into the plane, else the axis of x, y, z
    /// least along the normal laid into it.
    pub fn new(origin: V3, normal: V3, towards: Option<V3>) -> Option<Plane> {
        let l = norm(normal);
        if l < 1e-12 {
            return None;
        }
        let n = scale(normal, 1.0 / l);
        let lay = |d: V3| {
            let x = sub(d, scale(n, dot(d, n)));
            let lx = norm(x);
            (lx > 1e-9).then(|| scale(x, 1.0 / lx))
        };
        let u = towards.and_then(lay).or_else(|| {
            let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            let least = axes
                .iter()
                .copied()
                .min_by(|a, b| dot(*a, n).abs().total_cmp(&dot(*b, n).abs()))?;
            lay(least)
        })?;
        Some(Plane {
            origin,
            u,
            v: cross(n, u),
            n,
        })
    }

    /// Where point `p` is in the plane.
    pub fn point(&self, p: V3) -> V2 {
        let d = sub(p, self.origin);
        [dot(d, self.u), dot(d, self.v)]
    }

    /// The part of vector `f` in the plane.
    pub fn vector(&self, f: V3) -> V2 {
        [dot(f, self.u), dot(f, self.v)]
    }

    /// The part of vector `f` along the normal.
    pub fn normal_part(&self, f: V3) -> f64 {
        dot(f, self.n)
    }

    /// The plane's vector `f` in the structure's axes.
    pub fn to_3d(&self, f: V2) -> V3 {
        add(scale(self.u, f[0]), scale(self.v, f[1]))
    }
}

/// A force system in a plane: a force acting at a point and a moment about
/// the plane's normal.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlaneLoad {
    /// The force, N.
    pub force: V2,
    /// Where it acts, m.
    pub at: V2,
    /// A moment about the normal, N·m (counter-clockwise positive).
    pub moment: f64,
}

/// What [`elastic`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Elastic {
    /// The force on each bolt, N, in the order of the points.
    pub forces: Vec<V2>,
    /// The group's centroid, m.
    pub centroid: V2,
    /// The moment about the centroid, N·m.
    pub moment: f64,
    /// Σ |r|², m².
    pub polar: f64,
    /// The moment is shared out (false: one bolt, or every bolt at the
    /// centroid — the moment not carried, left out of `forces`).
    pub shared: bool,
}

impl Elastic {
    /// The most loaded bolt and its force's size (none: no bolt).
    pub fn largest(&self) -> Option<(usize, f64)> {
        self.forces
            .iter()
            .enumerate()
            .map(|(k, f)| (k, f[0].hypot(f[1])))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// The centroid of `points` (the origin for none).
pub fn centroid(points: &[V2]) -> V2 {
    if points.is_empty() {
        return [0.0, 0.0];
    }
    let n = points.len() as f64;
    let s = points
        .iter()
        .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    [s[0] / n, s[1] / n]
}

/// The bolts at `points` (in the plane, m) sharing `load` by the elastic
/// method (module docs): the force equally, the moment about their
/// centroid by each bolt's distance from it.
pub fn elastic(points: &[V2], load: &PlaneLoad) -> Elastic {
    let c = centroid(points);
    let n = points.len();
    let lever = [load.at[0] - c[0], load.at[1] - c[1]];
    let moment = load.moment + cross2(lever, load.force);
    let polar: f64 = points
        .iter()
        .map(|p| (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2))
        .sum();
    // Bolts within a tenth of a millimetre of their centroid: no lever.
    let shared = n > 1 && polar > 1e-8 * n as f64;
    let forces = points
        .iter()
        .map(|p| {
            let r = [p[0] - c[0], p[1] - c[1]];
            let direct = [load.force[0] / n as f64, load.force[1] / n as f64];
            if shared {
                [
                    direct[0] - moment * r[1] / polar,
                    direct[1] + moment * r[0] / polar,
                ]
            } else {
                direct
            }
        })
        .collect();
    Elastic {
        forces,
        centroid: c,
        moment,
        polar,
        shared,
    }
}

/// What [`tension`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Tension {
    /// Each bolt's share along the plane's normal, N (positive along it),
    /// in the order of the points.
    pub forces: Vec<f64>,
    /// The part of the moment the bolts cannot carry by tension (about a
    /// line all of them lie on, or every moment for one bolt), N·m.
    pub left: f64,
}

/// The bolts at `points` (in a plane, m) sharing a force `normal` along
/// the plane's normal (N) and a moment `moment` about axes in the plane
/// (its components along the plane's u and v, N·m) **elastically about
/// their centroid** (2026-11-19, the bolts in tension): the plies rigid,
/// every bolt equally stiff in tension, no contact between the plies
/// taken. The force is shared equally; the moment by each bolt's distance
/// from the centroid, `t_k = N/n + s · r_k` with `I s = n̂ × M`, `I = Σ r_k
/// r_kᵀ`. Taking no contact is **on the safe side**: contact of the plies
/// beyond the bolts would lengthen the levers and lower the bolts' forces.
/// A moment about a line through every bolt (one bolt, one row of bolts
/// about the row) cannot be carried by them in tension: it is `left`, for
/// the caller to say.
pub fn tension(points: &[V2], normal: f64, moment: V2) -> Tension {
    let n = points.len();
    if n == 0 {
        return Tension {
            forces: Vec::new(),
            left: moment[0].hypot(moment[1]),
        };
    }
    let c = centroid(points);
    let r: Vec<V2> = points.iter().map(|p| [p[0] - c[0], p[1] - c[1]]).collect();
    let (ixx, ixy, iyy) = r.iter().fold((0.0, 0.0, 0.0), |s, q| {
        (s.0 + q[0] * q[0], s.1 + q[0] * q[1], s.2 + q[1] * q[1])
    });
    // n̂ × M in the plane's axes.
    let g = [-moment[1], moment[0]];
    // The principal directions of I: the major one at half the angle of
    // (2 I_xy, I_xx - I_yy), the other its normal, so the two together
    // carry the whole moment whatever the angle (equal second moments, four
    // bolts on a square: any angle is right; 2026-12-25; before, each from
    // its own second moment where I_xy was above a threshold: rounding could
    // give the same direction twice). A stiffness below a tenth of a
    // millimetre's square per bolt carries nothing.
    let half = (ixx - iyy) / 2.0;
    let (mean, root) = ((ixx + iyy) / 2.0, half.hypot(ixy));
    let (sin, cos) = (0.5 * ixy.atan2(half)).sin_cos();
    let principal = [(mean + root, [cos, sin]), (mean - root, [-sin, cos])];
    let small = 1e-8 * n as f64;
    let mut s = [0.0, 0.0];
    let mut left2 = 0.0;
    for (l, e) in principal {
        let ge = g[0] * e[0] + g[1] * e[1];
        if l > small {
            s = [s[0] + e[0] * ge / l, s[1] + e[1] * ge / l];
        } else {
            left2 += ge * ge;
        }
    }
    Tension {
        forces: r
            .iter()
            .map(|q| normal / n as f64 + s[0] * q[0] + s[1] * q[1])
            .collect(),
        left: left2.sqrt(),
    }
}

/// a × b of two plane vectors (the normal's component), N·m for a lever
/// and a force.
pub fn cross2(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An eccentric group with a moment, worked by hand (invented data):
    /// four bolts on an 80 × 60 mm rectangle round their centroid, 100 kN
    /// down acting 150 mm beside it. M = 0.15 × −100 = −15 kN m, Σr² =
    /// 4 × (0.04² + 0.03²) = 0.01 m². Bolt (40, 30): F/n = (0, −25), the
    /// moment's share −15 / 0.01 × (−0.03, 0.04) = (45, −60) kN, together
    /// (45, −85), 96.18 kN — the most loaded, with (40, −30); those at x =
    /// −40 mm (±45, 35), 57.01 kN.
    #[test]
    fn an_eccentric_group_shares_its_moment() {
        let pts = [[0.04, 0.03], [0.04, -0.03], [-0.04, 0.03], [-0.04, -0.03]];
        let e = elastic(
            &pts,
            &PlaneLoad {
                force: [0.0, -100e3],
                at: [0.15, 0.0],
                moment: 0.0,
            },
        );
        assert!(e.shared);
        assert!((e.moment + 15e3).abs() < 1e-9, "{}", e.moment);
        assert!((e.polar - 0.01).abs() < 1e-15);
        let f0 = e.forces[0];
        assert!(
            (f0[0] - 45e3).abs() < 1e-6 && (f0[1] + 85e3).abs() < 1e-6,
            "{f0:?}"
        );
        let (k, f) = e.largest().unwrap();
        assert!(k < 2 && (f - 9250f64.sqrt() * 1e3).abs() < 1e-6, "{f}");
        let f2 = e.forces[2];
        assert!((f2[0].hypot(f2[1]) - 3250f64.sqrt() * 1e3).abs() < 1e-6);
        // The bolts' forces sum to the load and their moments to M.
        let s = e
            .forces
            .iter()
            .fold([0.0, 0.0], |s, f| [s[0] + f[0], s[1] + f[1]]);
        assert!(s[0].abs() < 1e-6 && (s[1] + 100e3).abs() < 1e-6);
        let m: f64 = pts.iter().zip(&e.forces).map(|(p, f)| cross2(*p, *f)).sum();
        assert!((m + 15e3).abs() < 1e-6);
    }

    /// A force through the centroid: equal shares (ASCE 10-97 4.1's
    /// assumption); one bolt cannot share a moment.
    #[test]
    fn equal_shares_and_a_pin() {
        let pts = [[0.0, 0.0], [0.05, 0.0], [0.1, 0.0]];
        let e = elastic(
            &pts,
            &PlaneLoad {
                force: [90e3, 0.0],
                at: [0.05, 0.0],
                moment: 0.0,
            },
        );
        for f in &e.forces {
            assert!((f[0] - 30e3).abs() < 1e-9 && f[1].abs() < 1e-9);
        }
        let one = elastic(
            &[[0.0, 0.0]],
            &PlaneLoad {
                force: [10e3, 0.0],
                at: [0.0, 0.0],
                moment: 500.0,
            },
        );
        assert!(!one.shared);
        assert!((one.forces[0][0] - 10e3).abs() < 1e-9);
    }

    /// A force and moments square to a group's plane (invented, by hand):
    /// four bolts on an 80 × 60 mm rectangle, 40 kN pulling square to the
    /// plane, 10 each; a moment of 1.2 kN m about v (bending about the
    /// 60 mm side's axis): I s = n̂ × M = (−1.2, 0) kN m, Σx² = 4 × 0.04² =
    /// 0.0064 m², s = (−187.5 kN/m, 0): the bolts at x = +40 mm −7.5 kN,
    /// at −40 mm +7.5 kN; together 2.5 and 17.5 kN. Their moment about the
    /// centroid is the one applied. A row of bolts along u cannot carry a
    /// moment about u: all of it left.
    #[test]
    fn bolts_share_a_pull_and_a_moment_out_of_their_plane() {
        let pts = [[0.04, 0.03], [0.04, -0.03], [-0.04, 0.03], [-0.04, -0.03]];
        let t = tension(&pts, 40e3, [0.0, 1.2e3]);
        assert!(t.left.abs() < 1e-9, "{t:?}");
        for (p, f) in pts.iter().zip(&t.forces) {
            let want = if p[0] > 0.0 { 2.5e3 } else { 17.5e3 };
            assert!((f - want).abs() < 1e-6, "{p:?} {f}");
        }
        // Σ r × (f n̂) = M: about u Σ y f, about v −Σ x f.
        let mu: f64 = pts.iter().zip(&t.forces).map(|(p, f)| p[1] * f).sum();
        let mv: f64 = pts.iter().zip(&t.forces).map(|(p, f)| -p[0] * f).sum();
        assert!(mu.abs() < 1e-6 && (mv - 1.2e3).abs() < 1e-6, "{mu} {mv}");
        // A moment about an oblique axis is carried too.
        let t = tension(&pts, 0.0, [0.5e3, -0.7e3]);
        let mu: f64 = pts.iter().zip(&t.forces).map(|(p, f)| p[1] * f).sum();
        let mv: f64 = pts.iter().zip(&t.forces).map(|(p, f)| -p[0] * f).sum();
        assert!((mu - 0.5e3).abs() < 1e-6 && (mv + 0.7e3).abs() < 1e-6);
        let row = [[0.0, 0.0], [0.05, 0.0], [0.1, 0.0]];
        let t = tension(&row, 30e3, [0.9e3, 0.0]);
        assert!((t.left - 0.9e3).abs() < 1e-9, "{t:?}");
        for f in &t.forces {
            assert!((f - 10e3).abs() < 1e-6);
        }
        let one = tension(&[[0.0, 0.0]], 5e3, [0.3e3, 0.4e3]);
        assert!((one.left - 0.5e3).abs() < 1e-9 && (one.forces[0] - 5e3).abs() < 1e-9);
    }

    /// Square groups turned by many angles and far from the origin (50 m up,
    /// on planes every way): their two second moments are equal, and the
    /// bolts' forces balance the pull and the moment about both axes.
    /// Before, rounding in I_xy could give the same direction twice: of
    /// (300, 400) N m on 150 mm the 400 were gone, with nothing left over.
    #[test]
    fn a_square_group_carries_the_moment_about_both_axes() {
        let given = [300.0, 400.0];
        let mut worst = 0.0f64;
        for step in 0..720 {
            let turn = f64::from(step) * 0.5f64.to_radians();
            let tilt = f64::from(step) * 1.7;
            let normal = [tilt.cos(), tilt.sin(), (0.37 * tilt).sin()];
            for side in [0.05, 0.08, 0.10, 0.15, 0.30] {
                let at = [3.1, -2.7, 50.0];
                let lying = Plane::new(at, normal, None).unwrap();
                let (sin, cos) = turn.sin_cos();
                let bolts = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]].map(|c| {
                    let [x, y] = c.map(|v: f64| v * side / 2.0);
                    add(at, lying.to_3d([cos * x - sin * y, sin * x + cos * y]))
                });
                // Seen from the structure's origin, as the joints see them.
                let seen = Plane::new([0.0; 3], normal, None).unwrap();
                let pts = bolts.map(|b| seen.point(b));
                let t = tension(&pts, 1000.0, given);
                let c = centroid(&pts);
                let (mut u, mut v, mut n) = (0.0, 0.0, 0.0);
                for (p, f) in pts.iter().zip(&t.forces) {
                    u += (p[1] - c[1]) * f;
                    v -= (p[0] - c[0]) * f;
                    n += f;
                }
                for off in [u - given[0], v - given[1], n - 1000.0, t.left] {
                    worst = worst.max(off.abs());
                }
                // By hand: 500 N m on a square pulls no bolt more than
                // M / (√2 side) beside its quarter of the force.
                let most = 500.0 / (2f64.sqrt() * side) + 250.0;
                assert!(t.forces.iter().all(|f| f.abs() <= most * (1.0 + 1e-9)));
            }
        }
        assert!(worst < 1e-6, "{worst} N m or N out of balance");
    }

    /// A plane's axes: right-handed, u along the direction given.
    #[test]
    fn a_plane_and_its_axes() {
        let p = Plane::new([1.0, 2.0, 3.0], [0.0, 0.0, 2.0], Some([1.0, 0.0, 0.5])).unwrap();
        assert_eq!(p.u, [1.0, 0.0, 0.0]);
        assert_eq!(p.v, [0.0, 1.0, 0.0]);
        assert_eq!(p.point([2.0, 4.0, 9.0]), [1.0, 2.0]);
        assert_eq!(p.normal_part([0.0, 0.0, -3.0]), -3.0);
        assert!(Plane::new([0.0; 3], [0.0; 3], None).is_none());
        let q = Plane::new([0.0; 3], [1.0, 1.0, 0.0], None).unwrap();
        assert!(dot(q.u, q.n).abs() < 1e-12 && dot(q.v, q.n).abs() < 1e-12);
        assert!((dot(cross(q.u, q.v), q.n) - 1.0).abs() < 1e-12);
    }
}
