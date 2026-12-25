// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Member capacities by **SIA 263:2013** (*Construction en acier / Stahlbau*,
//! Swiss Society of Engineers and Architects) — a capacity method of the
//! structure check beside ASCE 10-97 (`[analysis] capacity =
//! "sia263-2013"`; decided 2026-11-03), moved out of OpenOHL's core into
//! this plugin unchanged (decided 2026-11-17; the core's
//! `ohl_structures_fe::sia263` before 2026-11-18). Built, in active
//! development, not approved yet. Clause, table and formula numbers are
//! the standard's; the theory page (`docs/theory/sia263.md`) explains
//! every step.
//!
//! The capacities are **design values** with the resistance factors
//! γ_M1 = 1.05 and γ_M2 = 1.25 (4.1.3; the plugin's parameter file may
//! give others, [`crate::params`]) — the load case's strength factor
//! still multiplies them (1 for SIA load cases; decided 2026-11-03).
//!
//! - **Section class** (Tables 5a, 5b) from the compressed elements'
//!   b/t, the class of uniform compression for every check (on the safe
//!   side for bending); class 4: effective widths b_eff = ρ b_c, ρ =
//!   0.9/λ̄_P ≤ 1 (4.5.3.2, 4.5.3.3; k from Table 9: 0.426 an outstand, 4.0
//!   an internal element).
//! - **Flexural buckling** (4.5.1): χ_K by the curves a–d (formula 8,
//!   Table 8, Figure 7), N_K,Rd = χ_K f_y A/γ_M1 (7); class 4 with A_eff
//!   (λ̄_K by 5.3.8). Buckling lengths L_K = L between the joints held
//!   (5.4.1.3; the member's length ratios, else 1, said), single angles
//!   connected eccentrically and crossed angles about the minor axis with
//!   L_K = 0.9 L (5.4.1.6). Torsional and torsional-flexural buckling
//!   (4.5.1.2: "dans des cas spéciaux") by elastic theory, as for ASCE
//!   10-97 ([`crate::shared::torsional_slenderness`]).
//! - **Single angles bolted by one leg** (decided 2026-11-03: the literal
//!   reading): 5.4.1.6 and the bending from the connection's eccentricity
//!   (5.4.1.2), N·e about both principal axes, in formula (50) (classes
//!   1–3; lateral-torsional buckling about the major axis by Annex B) or
//!   (62)/(63) (class 4, with the imperfections of Figure 3 and the
//!   effective section's centroid shift).
//! - **Frames** (bending): formula (50) in compression, the linear sum
//!   in tension (5.1.6, 5.2: elastic interaction, on the safe side).
//! - **Tension** (5.1.2): the least of f_y A/γ_M1 (38), 0.9 f_u A_net/γ_M2
//!   (39), an angle bolted by one leg 6.2.4.4 (83) or (84), the bolts'
//!   shear and bearing (Table 16).
//! - **Bolts** (6.2.2, Table 16): shear 0.6 or 0.5 f_ub A_s/γ_M2 per plane
//!   by the grade (73, 74; threads in the plane), bearing (76); minimum
//!   distances (Table 17) for the bolt tools ([`bolt_minimums`]).
//!
//! **Missing data are assumed on the safe side and said per member**, as
//! for ASCE 10-97.

use crate::lengths::Worked;
use crate::model::{
    Bolts, ConnectedLeg, EndDesign, Member, MemberClass, MemberDesign, MemberForces, Section,
    Source,
};
pub use crate::params::{gamma_m1, gamma_m2};
use crate::shared::Capacity;
use ohl_lattice_common::check::moments_along;

/// The method's name in files and results.
pub const NAME: &str = "sia263-2013";

/// The standard's name in results.
pub const TITLE: &str = "SIA 263:2013";

/// The reference yield strength of ε = √(235/f_y), Pa (Table 5b).
const FY_REF: f64 = 235e6;

/// Buckling curves (Table 8, Figure 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// Curve a.
    A,
    /// Curve b.
    B,
    /// Curve c.
    C,
    /// Curve d.
    D,
}

impl Curve {
    /// The imperfection factor α_K (Table 8).
    pub fn alpha(self) -> f64 {
        match self {
            Curve::A => 0.21,
            Curve::B => 0.34,
            Curve::C => 0.49,
            Curve::D => 0.76,
        }
    }

    /// The equivalent bow w_0 over the bar's length, elastic method EE
    /// (Figure 3): 1/300, 1/250, 1/200, 1/150.
    pub fn bow(self) -> f64 {
        1.0 / match self {
            Curve::A => 300.0,
            Curve::B => 250.0,
            Curve::C => 200.0,
            Curve::D => 150.0,
        }
    }

    /// Its letter.
    pub fn letter(self) -> char {
        match self {
            Curve::A => 'a',
            Curve::B => 'b',
            Curve::C => 'c',
            Curve::D => 'd',
        }
    }
}

/// The reduction factor χ_K for the relative slenderness λ̄_K and the
/// imperfection factor α (formula 8): Φ = 0.5 [1 + α (λ̄ − 0.2) + λ̄²],
/// χ = 1/(Φ + √(Φ² − λ̄²)) ≤ 1.
pub fn chi(lambda_bar: f64, alpha: f64) -> f64 {
    let phi = 0.5 * (1.0 + alpha * (lambda_bar - 0.2) + lambda_bar * lambda_bar);
    (1.0 / (phi + (phi * phi - lambda_bar * lambda_bar).max(0.0).sqrt())).min(1.0)
}

/// The lateral-torsional reduction factor χ_D (formula 10): Φ_D = 0.5 [1 +
/// α_D (λ̄_D − 0.4) + λ̄_D²], χ_D = 1/(Φ_D + √(Φ_D² − λ̄_D²)) ≤ 1.
pub fn chi_lt(lambda_bar: f64, alpha: f64) -> f64 {
    let phi = 0.5 * (1.0 + alpha * (lambda_bar - 0.4) + lambda_bar * lambda_bar);
    (1.0 / (phi + (phi * phi - lambda_bar * lambda_bar).max(0.0).sqrt())).min(1.0)
}

/// ε = √(235 MPa/f_y) (Table 5b).
pub fn epsilon(fy: f64) -> f64 {
    (FY_REF / fy).sqrt()
}

/// The effective width factor ρ = 0.9/λ̄_P ≤ 1 of a plate of b/t with the
/// buckling coefficient k (4.5.3.3): λ̄_P = (b/t)/(28.4 ε √k).
pub fn rho(b_t: f64, k: f64, fy: f64) -> f64 {
    let lp = b_t / (28.4 * epsilon(fy) * k.sqrt());
    if lp <= 0.0 { 1.0 } else { (0.9 / lp).min(1.0) }
}

/// k of an outstand and of an internal element in uniform compression
/// (Table 9, ψ = 1).
pub(crate) const K_OUTSTAND: f64 = 0.426;
pub(crate) const K_INTERNAL: f64 = 4.0;

/// η of a moment distribution (formula 94, ψ = M_min/M_max with signs):
/// 1.75 − 1.05 ψ + 0.3 ψ², valid for ψ ≥ −0.5; below, its value at −0.5
/// (Figure 41 ends there; the lower η is on the safe side).
pub fn eta(psi: f64) -> f64 {
    let p = psi.clamp(-0.5, 1.0);
    1.75 - 1.05 * p + 0.3 * p * p
}

/// ω of a moment distribution (5.1.9.1, Figure 16): 0.6 + 0.4 ψ ≥ 0.4.
pub fn omega(psi: f64) -> f64 {
    (0.6 + 0.4 * psi.clamp(-1.0, 1.0)).max(0.4)
}

/// The class limits of an element in uniform compression, b/t over ε:
/// classes 1, 2, 3 (Tables 5a, 5b); a tube's D/t over ε².
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Element {
    /// Supported at both edges (Table 5a, compression: 33, 38, 42).
    Internal(f64),
    /// Free at one edge (Table 5b, compression: 9, 10, 14).
    Outstand(f64),
    /// A tube's D/t (Table 5a, tubes: 50, 70, 90 ε²).
    Tube(f64),
}

impl Element {
    /// The section class of this element at yield strength `fy`.
    pub(crate) fn class(self, fy: f64) -> u8 {
        let e = epsilon(fy);
        let (x, limits) = match self {
            Element::Internal(b_t) => (b_t / e, [33.0, 38.0, 42.0]),
            Element::Outstand(b_t) => (b_t / e, [9.0, 10.0, 14.0]),
            Element::Tube(d_t) => (d_t / (e * e), [50.0, 70.0, 90.0]),
        };
        limits
            .iter()
            .position(|l| x <= *l)
            .map_or(4, |k| k as u8 + 1)
    }
}

/// The compressed elements of a profile for its class (b as Tables 5a,
/// 5b measure it, on the safe side where they do not say: an angle's leg
/// and an I section's half flange taken whole) and the plates of its
/// effective section (b from the theoretical lines, 4.5.3.3), m.
struct Plates {
    /// For the class: the elements.
    class: Vec<Element>,
    /// For the effective section: (b, t, k, count).
    effective: Vec<(f64, f64, f64, f64)>,
}

fn plates(shape: &ohl_sections::Shape) -> Option<Plates> {
    use ohl_sections::Shape as S;
    Some(match *shape {
        S::EqualAngle { h, t, .. } => Plates {
            class: vec![Element::Outstand(h / t)],
            effective: vec![(h - t / 2.0, t, K_OUTSTAND, 2.0)],
        },
        S::UnequalAngle { h, b, t, .. } => Plates {
            class: vec![Element::Outstand(h.max(b) / t)],
            effective: vec![
                (h - t / 2.0, t, K_OUTSTAND, 1.0),
                (b - t / 2.0, t, K_OUTSTAND, 1.0),
            ],
        },
        S::DoubleAngle { h, b, t, .. } | S::StarAngle { h, b, t, .. } => Plates {
            class: vec![Element::Outstand(h.max(b) / t)],
            effective: vec![
                (h - t / 2.0, t, K_OUTSTAND, 2.0),
                (b - t / 2.0, t, K_OUTSTAND, 2.0),
            ],
        },
        S::CrossAngle { h, t, .. } => Plates {
            class: vec![Element::Outstand(h / t)],
            effective: vec![(h - t / 2.0, t, K_OUTSTAND, 8.0)],
        },
        S::ISection { h, b, tw, tf, .. } => Plates {
            class: vec![
                Element::Outstand(b / 2.0 / tf),
                Element::Internal((h - 2.0 * tf) / tw),
            ],
            effective: vec![
                (b / 2.0, tf, K_OUTSTAND, 4.0),
                (h - tf, tw, K_INTERNAL, 1.0),
            ],
        },
        S::Channel { h, b, tw, tf, .. } => Plates {
            class: vec![
                Element::Outstand(b / tf),
                Element::Internal((h - 2.0 * tf) / tw),
            ],
            effective: vec![
                (b - tw / 2.0, tf, K_OUTSTAND, 2.0),
                (h - tf, tw, K_INTERNAL, 1.0),
            ],
        },
        // Two channels back to back: each one's plates.
        S::DoubleChannel { h, b, tw, tf, .. } => Plates {
            class: vec![
                Element::Outstand(b / tf),
                Element::Internal((h - 2.0 * tf) / tw),
            ],
            effective: vec![
                (b - tw / 2.0, tf, K_OUTSTAND, 4.0),
                (h - tf, tw, K_INTERNAL, 2.0),
            ],
        },
        S::RectangularHollow { h, b, t } => Plates {
            // Table 5a: b less 1.5 t at each side.
            class: vec![Element::Internal((h.max(b) - 3.0 * t) / t)],
            effective: vec![(h - t, t, K_INTERNAL, 2.0), (b - t, t, K_INTERNAL, 2.0)],
        },
        S::CircularHollow { d, t } => Plates {
            class: vec![Element::Tube(d / t)],
            effective: Vec::new(),
        },
        S::PolygonalHollow { sides, d, t } => {
            let n = f64::from(sides.max(3));
            let flat = (d - t) * (std::f64::consts::PI / n).tan();
            Plates {
                class: vec![Element::Internal(flat / t)],
                effective: vec![(flat, t, K_INTERNAL, n)],
            }
        }
        S::RoundBar { .. } => Plates {
            class: Vec::new(),
            effective: Vec::new(),
        },
        S::General { .. } => return None,
    })
}

/// A section's class and effective area, m², and the least ρ of its
/// plates (for W_eff ≈ ρ_min W_el, on the safe side); class 4 of a tube:
/// no rule (none).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Classed {
    class: u8,
    a_eff: f64,
    rho_min: f64,
}

fn classify(s: &Section, fy: f64) -> Option<Classed> {
    let p = s.profile.as_ref()?;
    let pl = plates(&p.shape)?;
    let class = pl.class.iter().map(|e| e.class(fy)).max().unwrap_or(1);
    if class < 4 {
        return Some(Classed {
            class,
            a_eff: s.area,
            rho_min: 1.0,
        });
    }
    if pl.effective.is_empty() {
        return None;
    }
    let mut a_eff = s.area;
    let mut rho_min: f64 = 1.0;
    for (b, t, k, n) in pl.effective {
        let r = rho(b / t, k, fy);
        rho_min = rho_min.min(r);
        a_eff -= n * (1.0 - r) * b * t;
    }
    Some(Classed {
        class,
        a_eff: a_eff.max(0.0),
        rho_min,
    })
}

/// The buckling curve of a section about its strong (`strong`) or weak
/// axis (Figure 7), and what it assumed: rolled and welded I sections
/// not told apart (b/c up to t_f 40 mm, else c/d: the welded ones'),
/// hollow sections as cold-formed (c), a `general` profile d.
fn curve(s: &Section, strong: bool) -> (Curve, Option<&'static str>) {
    use ohl_sections::Shape as S;
    match s.profile.as_ref().map(|p| &p.shape) {
        Some(S::ISection { tf, .. }) => {
            let thick = *tf > 0.040;
            let c = match (strong, thick) {
                (true, false) => Curve::B,
                (false, false) | (true, true) => Curve::C,
                (false, true) => Curve::D,
            };
            (c, Some("I section as welded (curves b/c, c/d)"))
        }
        Some(
            S::RectangularHollow { .. } | S::CircularHollow { .. } | S::PolygonalHollow { .. },
        ) => (Curve::C, Some("hollow section as cold-formed (curve c)")),
        Some(S::General { .. }) | None => (Curve::D, Some("curve d (profile not known)")),
        _ => (Curve::C, None),
    }
}

/// The name of the axis a crossing diagonal bends about out of its plane.
const OUT_OF_PLANE: &str = "out of plane";

/// One axis of the stability check (formulas 50, 62, 63).
#[derive(Debug, Clone, PartialEq)]
pub struct Axis {
    /// Its name ("y", "z", "u", "v").
    pub name: &'static str,
    /// The elastic critical load N_cr = π² E I/L_K², N (a crossing diagonal
    /// not held out of its plane: at most the one out of it).
    pub n_cr: f64,
    /// The bending resistance M_Rd = f_y W/γ_M1, N·m (W plastic for
    /// classes 1 and 2 where the profile gives it, elastic for 3, ρ_min
    /// W_el for 4).
    pub m_rd: f64,
    /// Its section modulus W (as in `m_rd`), m³.
    pub w: f64,
    /// Its elastic section modulus (gross), m³ (λ̄_D = √(W f_y/M_cr), M_cr
    /// = W_el σ_cr,D).
    pub w_el: f64,
    /// The eccentricity of the axial force for bending about this axis,
    /// m (N·e; an angle bolted by one leg, the effective section's shift).
    pub e: f64,
    /// The equivalent bow w_0 (Figure 3), m.
    pub w0: f64,
    /// Lateral-torsional buckling about this (major) axis: σ_cr,D at η =
    /// 1, Pa, and α_D (Annex B, 4.5.2.3).
    pub lt: Option<(f64, f64)>,
}

/// What the stability check of a member under N and bending needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Stability {
    /// The section class (4: formulas (62)/(63), else (50)).
    pub class: u8,
    /// The axes: major (strong) first.
    pub axes: [Axis; 2],
    /// N_K,Rd (least over the axes), N.
    pub n_k: f64,
    /// The tension resistance of the member (5.1.2), N.
    pub n_t: f64,
    /// The area, m² (class 4: the effective one).
    pub a_eff: f64,
    /// f_y, Pa.
    pub fy: f64,
    /// The bending moments are the axial force's eccentricity (an angle
    /// bolted by one leg: uniform, ω = 1), not the frame's end moments.
    pub eccentric: bool,
}

/// The bending moments of a member about the two axes of [`Stability`]
/// (major first), N·m.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Moments {
    /// At its ends, `[M_i, M_j]`, as internal moments with signs.
    pub ends: [[f64; 2]; 2],
    /// The largest size anywhere along it (at least its ends').
    pub largest: [f64; 2],
    /// The most the loads between its ends bend it away from the straight
    /// line between the end moments (q L²/8).
    pub between: [f64; 2],
}

impl From<[[f64; 2]; 2]> for Moments {
    /// Of end moments alone: a straight line between them.
    fn from(ends: [[f64; 2]; 2]) -> Self {
        Self {
            ends,
            largest: ends.map(|[i, j]| i.abs().max(j.abs())),
            between: [0.0; 2],
        }
    }
}

impl Axis {
    /// The bending resistance against lateral-torsional buckling with the
    /// end moments in the ratio `psi` (4.5.2.2, formula 9), N·m; `m_rd`
    /// where the axis does not buckle so.
    fn m_d(&self, psi: f64, fy: f64) -> f64 {
        self.lt.map_or(self.m_rd, |(sigma0, alpha)| {
            let sigma = eta(psi) * sigma0;
            let lb = (fy / sigma * self.w / self.w_el.max(f64::MIN_POSITIVE)).sqrt();
            chi_lt(lb, alpha) * self.m_rd
        })
    }
}

impl Stability {
    /// The same with a compression (`true`) or tension resistance given on
    /// the member in place of the code's, N: it has the connection's
    /// eccentricity in it.
    pub fn with_given(&self, compression: bool, resistance: f64) -> Self {
        let mut s = self.clone();
        if compression {
            s.n_k = resistance;
        } else {
            s.n_t = resistance;
        }
        // (Its moments stay uniform, as without an axial force: nothing jumps
        // at N = 0.)
        if s.eccentric {
            for a in &mut s.axes {
                a.e = 0.0;
            }
        }
        s
    }

    /// The usage under axial force `n` (tension positive) and bending, with
    /// the load case's strength factor: the largest of
    ///
    /// - the **section** where it is bent most (Table 7, "résistance"):
    ///   N/N_Rd + ΣM/M_Rd, (44) for classes 1 and 2, (54) for 3, (60) for 4;
    /// - **lateral-torsional buckling** (4.5.2.1, 5.6.2.1): M/M_D,Rd about
    ///   the major axis + M/M_Rd about the minor one, whatever the axial
    ///   force; a tension would hold the compressed flange: left out, on the
    ///   safe side;
    /// - in compression the **stability** with both: (50), class 4 (62) and
    ///   (63).
    ///
    /// Formula (50) lowers a moment that is not uniform by ω, so it does
    /// not hold the bar's ends: the section does (2026-12-24; before,
    /// (50) alone in compression, and no lateral-torsional buckling without
    /// a compression).
    pub fn usage(&self, n: f64, moments: impl Into<Moments>, strength: f64) -> (f64, String) {
        let b: Moments = moments.into();
        if n.is_nan() || b.ends.iter().flatten().any(|m| m.is_nan()) {
            return (f64::NAN, "forces that are not numbers".into());
        }
        let section = self.section_usage(n, &b, strength);
        let bending = self.bending_usage(n, &b, strength);
        let mut worst = if n < 0.0 {
            self.compressed_usage(-n, &b, strength)
        } else {
            section.clone()
        };
        for u in [section, bending] {
            // (Beyond rounding: formula (50) says more.)
            if u.0 > worst.0 * (1.0 + 1e-12) {
                worst = u;
            }
        }
        worst
    }

    /// The largest moment about axis `a`, N·m, and ψ of its ends.
    fn largest(b: &Moments, a: usize) -> (f64, f64) {
        let [mi, mj] = b.ends[a];
        let (big, small) = if mi.abs() >= mj.abs() {
            (mi, mj)
        } else {
            (mj, mi)
        };
        let psi = if big == 0.0 { 1.0 } else { small / big };
        (b.largest[a].max(big.abs()), psi)
    }

    /// The section where it is bent most (44), (54), (60).
    fn section_usage(&self, n: f64, b: &Moments, strength: f64) -> (f64, String) {
        let kn = |x: f64| x / 1000.0;
        let (what, n_rd) = if n < 0.0 {
            // (A resistance given on the member may be above the code's.)
            let squash = self.a_eff * self.fy / gamma_m1();
            ("compression", squash.max(self.n_k))
        } else {
            ("tension", self.n_t)
        };
        let mut u = n.abs() / (strength * n_rd);
        let mut words = vec![format!(
            "{what} {:.1} kN of {:.1} kN",
            kn(n.abs()),
            kn(n_rd)
        )];
        for (a, ax) in self.axes.iter().enumerate() {
            let (m, _) = Self::largest(b, a);
            if m > 0.0 && ax.m_rd > 0.0 {
                u += m / (strength * ax.m_rd);
                words.push(format!(
                    "M{} {:.2} kN m of {:.2}",
                    ax.name,
                    kn(m),
                    kn(ax.m_rd)
                ));
            }
        }
        let mut words = words.join(" + ");
        if n < 0.0 {
            words.push_str(&format!(
                " (the section bent most, formula {})",
                match self.class {
                    4 => 60,
                    3 => 54,
                    _ => 44,
                }
            ));
        }
        (u, words)
    }

    /// Lateral-torsional buckling by the bending alone (4.5.2.1), with the
    /// moment an eccentric compression makes.
    fn bending_usage(&self, n: f64, b: &Moments, strength: f64) -> (f64, String) {
        if self.axes[0].lt.is_none() {
            return (0.0, String::new());
        }
        let kn = |x: f64| x / 1000.0;
        let mut u = 0.0;
        let mut words = Vec::new();
        for (a, ax) in self.axes.iter().enumerate() {
            let (m, psi, between) = self.bent(n, b, a);
            if (m == 0.0 && between == 0.0) || ax.m_rd <= 0.0 {
                continue;
            }
            let (share, m_d) = self.reduced(a, m, psi, between, b.largest[a], 1.0);
            u += share / strength;
            words.push(format!(
                "M{} {:.2} kN m of {:.2}",
                ax.name,
                kn(m.max(b.largest[a])),
                kn(m_d)
            ));
        }
        (
            u,
            format!("{} (lateral-torsional buckling, 4.5.2)", words.join(" + ")),
        )
    }

    /// The moment about axis `a`, ψ, and what the loads between the ends
    /// add: an eccentric connection's N·e, and with it (2026-11-18; before,
    /// left out) the moments OpenOHL sends — a frame's, a shift's where
    /// only bars meet — added by size, uniform (on the safe side).
    fn bent(&self, n: f64, b: &Moments, a: usize) -> (f64, f64, f64) {
        let (m, psi) = Self::largest(b, a);
        if self.eccentric || self.axes[a].e != 0.0 {
            ((-n).max(0.0) * self.axes[a].e.abs() + m, 1.0, 0.0)
        } else {
            let end = b.ends[a][0].abs().max(b.ends[a][1].abs());
            (end, psi, b.between[a])
        }
    }

    /// The share of the bending resistance of axis `a` a moment takes: the
    /// end moment `m` (times ω) with their ψ and the loads between them
    /// (`between`) as a uniform moment; never more than the `largest`
    /// moment taken as uniform (5.1.9.1: ω = 1 for a bar loaded across).
    /// With the resistance taken for `m`.
    fn reduced(
        &self,
        a: usize,
        m: f64,
        psi: f64,
        between: f64,
        largest: f64,
        omega: f64,
    ) -> (f64, f64) {
        let ax = &self.axes[a];
        let (own, uniform) = (ax.m_d(psi, self.fy), ax.m_d(1.0, self.fy));
        let parts = omega * m / own + between / uniform;
        (parts.min(largest.max(m) / uniform), own)
    }

    /// The stability under a compression `comp`: (50), class 4 (62), (63).
    fn compressed_usage(&self, comp: f64, b: &Moments, strength: f64) -> (f64, String) {
        let kn = |x: f64| x / 1000.0;
        if self.class == 4 {
            // (62), (63): σ = N/A_eff + amplified about one axis.
            let fyd = strength * self.fy / gamma_m1();
            let mut worst = (0.0f64, String::new());
            for k in 0..2 {
                let mut sigma = comp / self.a_eff;
                for (a, ax) in self.axes.iter().enumerate() {
                    let (m, _) = Self::largest(b, a);
                    let m = m + comp * (ax.e.abs() + ax.w0);
                    let amp = if a == k {
                        if comp >= ax.n_cr {
                            return (f64::INFINITY, format!("N at N_cr,{} (class 4)", ax.name));
                        }
                        1.0 / (1.0 - comp / ax.n_cr)
                    } else {
                        1.0
                    };
                    if ax.w > 0.0 {
                        sigma += amp * m / ax.w;
                    }
                }
                let u = sigma / fyd;
                if u > worst.0 {
                    worst = (
                        u,
                        format!(
                            "compression {:.1} kN, class 4: σ {:.0} MPa of {:.0} (formula {})",
                            kn(comp),
                            sigma / 1e6,
                            fyd / 1e6,
                            if k == 0 { 62 } else { 63 }
                        ),
                    );
                }
            }
            return worst;
        }
        // (50).
        let mut u = comp / (strength * self.n_k);
        let mut words = vec![format!(
            "compression {:.1} kN of {:.1} kN",
            kn(comp),
            kn(self.n_k)
        )];
        for (a, ax) in self.axes.iter().enumerate() {
            let (m, psi, between) = self.bent(-comp, b, a);
            if (m == 0.0 && between == 0.0) || ax.m_rd <= 0.0 {
                continue;
            }
            if comp >= ax.n_cr {
                return (f64::INFINITY, format!("N at N_cr,{} (formula 50)", ax.name));
            }
            let (share, mrd) = self.reduced(a, m, psi, between, b.largest[a], omega(psi));
            u += share / (1.0 - comp / ax.n_cr) / strength;
            words.push(format!(
                "M{} {:.2} kN m of {:.2}{}",
                ax.name,
                kn(m.max(b.largest[a])),
                kn(mrd),
                if ax.lt.is_some() && mrd < ax.m_rd {
                    " (lateral-torsional)"
                } else {
                    ""
                }
            ));
        }
        let words = if words.len() > 1 {
            format!("{} (formula 50)", words.join(" + "))
        } else {
            words.remove(0)
        };
        (u, words)
    }
}

/// The slenderness limit λ_K of a member class (4.5.1.7): bracing and
/// secondary members 250, main load-carrying members 200 (a tower's
/// legs and loaded bracing: their loads are computed); the members
/// without a class 200.
fn class_limit(class: Option<MemberClass>) -> (f64, &'static str) {
    match class {
        Some(MemberClass::Redundant) => (250.0, "secondary"),
        _ => (200.0, "load-carrying"),
    }
}

/// The holes of standard bolts (Table 17): (bolt, hole), m.
const HOLES: [(f64, f64); 7] = [
    (0.010, 0.012),
    (0.012, 0.014),
    (0.016, 0.018),
    (0.020, 0.022),
    (0.024, 0.026),
    (0.027, 0.030),
    (0.030, 0.033),
];

/// The minimum distances of Table 17 by bolt: (bolt, p_1 = p_2, e_1, e_2), m.
const MINIMUMS: [(f64, f64, f64, f64); 7] = [
    (0.010, 0.030, 0.015, 0.012),
    (0.012, 0.035, 0.020, 0.015),
    (0.016, 0.040, 0.025, 0.020),
    (0.020, 0.045, 0.030, 0.025),
    (0.024, 0.055, 0.035, 0.030),
    (0.027, 0.065, 0.040, 0.035),
    (0.030, 0.070, 0.045, 0.040),
];

fn by_size<T: Copy>(table: &[(f64, T)], d: f64) -> Option<T> {
    table
        .iter()
        .find(|(size, _)| (size - d).abs() < 1e-5)
        .map(|r| r.1)
}

/// The minimum end distance e_1, spacing p_1 and edge distance e_2 of a
/// bolt of diameter `d` (Table 17, M10 to M30), m; none for another size.
pub fn bolt_minimums(d: f64) -> Option<[f64; 3]> {
    let rows: Vec<(f64, [f64; 3])> = MINIMUMS.iter().map(|r| (r.0, [r.2, r.1, r.3])).collect();
    by_size(&rows, d)
}

/// The standard hole of a bolt (Table 17), m.
pub fn standard_hole(d: f64) -> Option<f64> {
    by_size(&HOLES, d)
}

/// The shear factor of a bolt grade with the threads in the shear plane
/// (Table 16): 0.6 for 4.6, 5.6 and 8.8 (73), 0.5 for 4.8, 5.8, 6.8 and
/// 10.9 (74); another grade or none: 0.5 (the lower; said by the caller).
pub(crate) fn shear_factor(grade: Option<crate::model::Grade>) -> (f64, bool) {
    match grade.map(|g| (g.major, g.minor)) {
        Some((4, 6) | (5, 6) | (8, 8)) => (0.6, true),
        Some((4, 8) | (5, 8) | (6, 8) | (10, 9)) => (0.5, true),
        _ => (0.5, false),
    }
}

/// The root area over the gross area when nothing better is known (as
/// for ASCE 10-97: on the safe side against the tensile stress area A_s
/// of Table 16).
const ROOT_AREA: f64 = 0.6;

/// The force basis of the bolt tools' minimum distances without an
/// analysis (third round, 2026-11-18; before, ASCE 10-97's bolt shear
/// from the core for every code): the design shear resistance of one bolt
/// by Table 16, all its shear planes, N, as the member check takes it
/// ([`end_check`]) — a given capacity (through the shank when the threads
/// are said to be out of the shear plane) over γ_M2, else F_v,Rd = 0.6
/// (73) or 0.5 (74; a grade not known: 0.5) f_ub A_s/γ_M2 with A_s taken
/// as 0.6 of the gross area; and the words of where it comes from. None
/// without a capacity or f_ub. (Table 17's minimum distances take no
/// force: this changes the force shown with them, not the distances.)
pub fn bolt_shear(
    d: f64,
    planes: u32,
    shear: Option<f64>,
    shank: Option<f64>,
    threads_in: Option<bool>,
    fub: Option<f64>,
    grade: Option<crate::model::Grade>,
) -> Option<(f64, String)> {
    let area = std::f64::consts::PI * d.powi(2) / 4.0;
    let out = threads_in == Some(false);
    let (per_plane, words) = match (shank.filter(|_| out), shear, fub) {
        (Some(v), _, _) | (None, Some(v), _) => (
            v / gamma_m2(),
            format!(
                "the bolt's design shear resistance, its given capacity / γ_M2 {} (SIA 263 Table 16)",
                gamma_m2()
            ),
        ),
        (None, None, Some(fub)) => {
            let (k, _) = shear_factor(grade);
            (
                k * fub * ROOT_AREA * area / gamma_m2(),
                format!(
                    "the bolt's design shear resistance, SIA 263 Table 16 ({}): {k} f_ub A_s / γ_M2 {}, A_s 0.6 of the gross",
                    if k == 0.6 { "73" } else { "74" },
                    gamma_m2()
                ),
            )
        }
        _ => return None,
    };
    Some((f64::from(planes) * per_plane, words))
}

/// The reduction of the bolts' shear resistance for a long joint (SIA 263
/// 6.2.2.2, Figure 25; O49 stage 1c, 2026-11-27): the force passed on
/// over a length `lj` (from the first bolt to the last along the force, m)
/// above 15 d — β_Lf = 1 − (L_j − 15 d)/(200 d), 0.75 ≤ β_Lf ≤ 1.0; 1 for
/// L_j ≤ 15 d. (The clause's exception, a force passed on evenly over the
/// whole length guaranteed, is never taken: on the safe side.)
pub fn long_joint(lj: f64, d: f64) -> f64 {
    if d <= 0.0 || lj <= 15.0 * d {
        return 1.0;
    }
    (1.0 - (lj - 15.0 * d) / (200.0 * d)).clamp(0.75, 1.0)
}

/// The reduction of the bolts' shear resistance for packings in their grip
/// (SIA 263 6.2.2.5; O49 stage 1c, 2026-11-27): packings of total
/// thickness t_p above d/3 — β_p = 9 d/(8 d + 3 t_p) ≤ 1.0; 1 for t_p ≤
/// d/3.
pub fn packing_factor(tp: f64, d: f64) -> f64 {
    if d <= 0.0 || tp <= d / 3.0 {
        return 1.0;
    }
    (9.0 * d / (8.0 * d + 3.0 * tp)).min(1.0)
}

/// One end's connection as the check takes it.
struct EndCheck {
    /// The bolts' shear, N.
    shear: Option<f64>,
    /// Bearing, N.
    bearing: Option<f64>,
    /// The tension capacity at this end and what governs it.
    tension: (f64, String),
    /// What the connection assumed or could not check.
    notes: Vec<String>,
    /// Conditions of a formula not met.
    limits: Vec<String>,
}

/// The bolt taken for the holes of a member end whose data gives no bolts
/// or holes when no end of the member gives one either (O19 stage 5, the
/// decision of 2026-11-23, built 2026-11-24): a 20 mm bolt, m — the
/// program's default, not SIA 263's (a common lattice-tower bolt; a larger
/// one is said not on the safe side with the member), its hole Table 17's.
pub const DEFAULT_BOLT: f64 = 0.020;

/// The legs of an angle section that each take a bolt hole where the data
/// gives none: a single angle 2, two angles back to back or in a star 4,
/// four in a cross 8; none for another shape (the gross section, said).
pub fn leg_holes(shape: Option<&ohl_sections::Shape>) -> Option<u32> {
    use ohl_sections::Shape;
    match shape? {
        Shape::EqualAngle { .. } | Shape::UnequalAngle { .. } => Some(2),
        Shape::DoubleAngle { .. } | Shape::StarAngle { .. } => Some(4),
        Shape::CrossAngle { .. } => Some(8),
        _ => None,
    }
}

/// The connection's capacities at one end. `typical`: the member's typical
/// bolt (diameter, hole, m) for an end whose data gives no bolts or holes.
#[allow(clippy::too_many_arguments)]
fn end_check(
    d: &MemberDesign,
    end: Option<&EndDesign>,
    s: &Section,
    thickness: Option<f64>,
    fy: f64,
    a: f64,
    angle: Option<(f64, f64)>,
    onto: Option<&crate::model::OntoLeg>,
    typical: Option<(f64, Option<f64>)>,
) -> EndCheck {
    let mut notes: Vec<String> = Vec::new();
    let mut limits: Vec<String> = Vec::new();
    let plies = f64::from(d.plies.unwrap_or(1));
    let gross = (fy * a / gamma_m1(), "gross section (38)".to_owned());
    let bolts = crate::shared::end_bolts(d, end, &mut notes);
    let Some((b, shank, threads_in)) = bolts else {
        // A bolted end (not continuous, welded or seated) whose data gives
        // no bolts or holes: a bolt hole in each leg of an angle in the net
        // section (39) until the bolts are known (O19 stage 5, the
        // decision of 2026-11-23: as a tower program takes it, on the safe
        // side; before, the gross section) — the member's typical bolt's
        // hole, else [`DEFAULT_BOLT`]'s of Table 17.
        let unbolted =
            end.is_some_and(|e| e.continuous || e.kind.as_deref().is_some_and(|k| k != "bolted"));
        let mut tension = gross;
        let legs = leg_holes(s.profile.as_ref().map(|p| &p.shape));
        if notes.is_empty() {
            notes.push(if legs.is_some() {
                "no bolts given: connection not checked (bolt shear, bearing and 6.2.4.4 left \
                 out; the net section on an assumed hole in each leg, which larger or more \
                 holes lower)"
                    .into()
            } else {
                "no bolts given: connection not checked (bolt shear, bearing, 6.2.4.4 and the \
                 net section left out: the tension on the gross section, which holes lower)"
                    .into()
            });
        }
        if let (false, Some(legs), Some(t)) = (unbolted, legs, thickness) {
            // The member's other end's bolt (data), else OpenOHL's default
            // bolt for the member (2026-11-26), else the plugin's own.
            let sent = d.default_bolt.as_ref();
            let (hole, whose) = match (typical, sent.and_then(|b| b.diameter)) {
                (Some((dia, hole)), _) => (
                    hole.or_else(|| standard_hole(dia)).unwrap_or(dia + 0.003),
                    format!("the member's other end's {:.0} mm bolt", dia * 1e3),
                ),
                (None, Some(dia)) => {
                    let b = sent.expect("a diameter sent");
                    (
                        b.hole.or_else(|| standard_hole(dia)).unwrap_or(dia + 0.003),
                        format!(
                            "OpenOHL's default bolt, {}{}",
                            b.why,
                            if b.hole.is_some() {
                                ""
                            } else if standard_hole(dia).is_some() {
                                ", its hole Table 17's"
                            } else {
                                ", its hole the bolt + 3 mm"
                            }
                        ),
                    )
                }
                (None, None) => (
                    standard_hole(DEFAULT_BOLT).unwrap_or(DEFAULT_BOLT + 0.003),
                    format!(
                        "a {:.0} mm bolt, the program's default (not the code's), and its hole \
                         (Table 17){}",
                        DEFAULT_BOLT * 1e3,
                        sent.map(|b| format!("; no default bolt from OpenOHL: {}", b.why))
                            .unwrap_or_default()
                    ),
                ),
            };
            match s.ultimate {
                Some(fu) => {
                    notes.push(format!(
                        "no bolts or holes given: a {:.1} mm hole in each leg ({legs} in the \
                         section; {whose}) until the bolts are known",
                        hole * 1e3
                    ));
                    let net = 0.9 * fu * (a - f64::from(legs) * hole * t).max(0.0) / gamma_m2();
                    if net < tension.0 {
                        tension = (net, "net section (39)".to_owned());
                    }
                }
                None => notes.push("net section not checked (no ultimate strength)".into()),
            }
        }
        return EndCheck {
            shear: None,
            bearing: None,
            tension,
            notes,
            limits,
        };
    };
    let hole = match b.hole.or_else(|| standard_hole(b.diameter)) {
        Some(h) => {
            if b.hole.is_none() {
                notes.push("standard hole (Table 17)".into());
            }
            h
        }
        None => {
            notes.push("hole: the bolt + 3 mm".into());
            b.diameter + 0.003
        }
    };
    // Shear (Table 16) and bearing (76).
    let mut shear = None;
    let mut bearing = None;
    if b.count == 0 {
        notes.push("no end bolts: connection not checked".into());
    } else {
        let area = std::f64::consts::PI * b.diameter.powi(2) / 4.0;
        let out = threads_in == Some(false);
        let per_plane = match (shank.filter(|_| out), b.shear_capacity, b.ultimate) {
            (Some(v), _, _) | (None, Some(v), _) => {
                if out && shank.is_none() {
                    notes.push("bolt shear as with the threads in the shear plane".into());
                }
                Some(v / gamma_m2())
            }
            (None, None, Some(fub)) => {
                let (k, known) = shear_factor(b.grade);
                if !known {
                    notes.push("bolt grade not known: 0.5 f_ub (74)".into());
                }
                if threads_in.is_none() {
                    notes.push("bolt threads in the shear plane".into());
                }
                notes.push("tensile stress area 0.6 of the gross".into());
                Some(k * fub * ROOT_AREA * area / gamma_m2())
            }
            _ => {
                notes.push("bolt shear not checked (no capacity)".into());
                None
            }
        };
        shear = per_plane.map(|v| f64::from(b.count) * f64::from(b.shear_planes) * v);
        let lines = b.holes.unwrap_or(1).max(1);
        let per_line = b.count.div_ceil(lines).max(1);
        // 6.2.2.2 (long joints, O49 stage 1c): L_j from the end's bolt
        // pattern — its bolts per line less one times the pitch; the pitch
        // not given, Table 17's minimum spacing (the shortest joint), said
        // not checked for a wider one.
        if per_line > 1
            && let Some(v) = shear
        {
            let given = end.and_then(|e| e.pitch).or(d.spacing);
            let p = given.or_else(|| bolt_minimums(b.diameter).map(|m| m[1]));
            if let Some(p) = p {
                let lj = f64::from(per_line - 1) * p;
                let beta = long_joint(lj, b.diameter);
                if beta < 1.0 {
                    shear = Some(v * beta);
                    notes.push(format!(
                        "long joint: L_j {:.0} mm above 15 d {:.0} mm, bolt shear × β_Lf {beta:.3} \
                         (SIA 263 6.2.2.2, Figure 25)",
                        lj * 1e3,
                        15.0 * b.diameter * 1e3
                    ));
                }
                if given.is_none() {
                    notes.push(format!(
                        "long joint (SIA 263 6.2.2.2) not checked for a pitch wider than Table \
                         17's minimum {:.0} mm (no pitch given: L_j {:.0} mm with it) — a wider \
                         pitch makes a longer joint, its bolt shear up to 25 % lower; give the \
                         pitch (`spacing`, or lay out the joint)",
                        p * 1e3,
                        lj * 1e3
                    ));
                }
            } else {
                notes.push(format!(
                    "long joint (SIA 263 6.2.2.2) not checked: no pitch given and Table 17 has \
                     no M{:.0} — a joint longer than 15 d has its bolt shear up to 25 % lower; \
                     give the pitch",
                    b.diameter * 1e3
                ));
            }
        }
        let e1 = end
            .and_then(|e| e.end_distance)
            .or(d.end_distance)
            .or_else(|| {
                let m = bolt_minimums(b.diameter)?[0];
                notes.push("end distance the minimum of Table 17".into());
                Some(m)
            });
        let p1 = end.and_then(|e| e.pitch).or(d.spacing);
        let e2 = end.and_then(|e| e.edge_distance).or(d.edge_distance);
        match (s.ultimate, thickness, e1) {
            (Some(fu), Some(t), Some(e1)) => {
                // An inner bolt with p_1 < e_1 + d_0/2: p_1 − d_0/2 (Table 16).
                let mut e = e1;
                if per_line > 1 {
                    match p1 {
                        Some(p) if p < e1 + hole / 2.0 => e = p - hole / 2.0,
                        Some(_) => {}
                        None => {
                            notes.push("pitch not known: bearing by e_1 alone".into());
                        }
                    }
                }
                let one = (0.85 * e / hole * fu * b.diameter * t).min(2.4 * fu * b.diameter * t)
                    / gamma_m2();
                // A built-up member's plies at member level (O19 stage 5,
                // the decision of 2026-11-23, built 2026-11-24): all
                // where the end bolts onto a plate of known thickness (the
                // plate between, checked in the joint checks), else one
                // ply's thickness as the plate between, said.
                let plate = end.is_some_and(|e| {
                    e.onto == Some(crate::model::Onto::Plate) && e.onto_thickness.is_some()
                });
                let plies = if plies > 1.0 && !plate {
                    notes.push(format!(
                        "bearing on the plate between the {plies:.0} plies not checked (no plate \
                         defined at the end): taken as one ply's {:.0} mm, a thinner plate bears \
                         less",
                        t * 1e3
                    ));
                    1.0
                } else {
                    plies
                };
                bearing = Some(f64::from(b.count) * one * plies);
                // And on the leg it bolts onto, when weaker. Its end
                // distance there is not known: the smaller of this
                // member's and Table 17's minimum (that leg may end as near
                // the bolts as the code allows: on the safe side, decided
                // 2026-11-08); without a minimum for the bolt, this
                // member's, said not on the safe side.
                if let Some(o) = onto
                    && let Some(fo) = o.fu
                {
                    let to = o.thickness;
                    let (eo, why) = match bolt_minimums(b.diameter) {
                        Some(m) if m[0] < e => (
                            m[0],
                            format!("e_1 there the minimum of Table 17, {:.0} mm", m[0] * 1e3),
                        ),
                        Some(_) => (e, "e_1 there as this member's".to_owned()),
                        None => (
                            e,
                            "e_1 there taken as this member's (no minimum for the bolt: not \
                             checked whether that leg ends nearer)"
                                .to_owned(),
                        ),
                    };
                    let v = f64::from(b.count)
                        * (0.85 * eo / hole * fo * b.diameter * to).min(2.4 * fo * b.diameter * to)
                        / gamma_m2();
                    if bearing.is_none_or(|own| v < own) {
                        bearing = Some(v);
                        notes.push(format!(
                            "bearing on {}'s leg ({:.0} mm), the weaker; {why}",
                            o.id,
                            to * 1e3
                        ));
                    }
                }
                if let Some(e2) = e2
                    && e2 < hole
                {
                    limits.push(format!(
                        "e_2 {:.0} mm below d_0 {:.0} mm (SIA 263 Table 16)",
                        e2 * 1e3,
                        hole * 1e3
                    ));
                }
            }
            (None, _, _) => notes.push("bearing not checked (no ultimate strength)".into()),
            (_, None, _) => notes.push("bearing not checked (no thickness)".into()),
            (_, _, None) => notes.push("bearing not checked (no end distance)".into()),
        }
    }
    // Tension: net section (39), an angle bolted by one leg 6.2.4.4.
    let leg = end.and_then(|e| e.leg).or(d.connected_leg);
    let mut tension = gross;
    match (thickness, s.ultimate) {
        (Some(t), Some(fu)) => {
            let holes = f64::from(b.holes.unwrap_or_else(|| {
                notes.push("one hole per section".into());
                1
            }));
            let net = 0.9 * fu * (a - holes * hole * t).max(0.0) / gamma_m2();
            if net < tension.0 {
                tension = (net, "net section (39)".to_owned());
            }
            let one_leg = leg.is_none_or(ConnectedLeg::one_leg);
            if let (true, Some((long, short)), true) = (one_leg, angle, b.count > 0) {
                if leg.is_none() {
                    notes.push(if long > short {
                        "one leg bolted, the short one".into()
                    } else {
                        "one leg bolted".into()
                    });
                }
                let width = if leg == Some(ConnectedLeg::Long) || (leg.is_none() && long == short) {
                    long
                } else {
                    short
                };
                match angle_connection(d, end, &b, hole, t, width, fy, fu) {
                    Ok((v, what, said)) => {
                        if let Some(w) = said {
                            notes.push(w.into());
                        }
                        if v < tension.0 {
                            tension = (v, what.to_owned());
                        }
                    }
                    Err(why) => notes.push(format!("6.2.4.4 not checked ({why})")),
                }
            }
        }
        (None, _) => notes.push("net section not checked (no thickness)".into()),
        (_, None) => notes.push("net section not checked (no ultimate strength)".into()),
    }
    for (v, what) in [(shear, "bolt shear"), (bearing, "bearing")] {
        if let Some(v) = v
            && v < tension.0
        {
            tension = (v, what.to_owned());
        }
    }
    EndCheck {
        shear,
        bearing,
        tension,
        notes,
        limits,
    }
}

/// An angle bolted by one leg in tension (6.2.4.4, Figure 30): one bolt
/// (84) 0.9 f_u (2 e_2 − d_0) t/γ_M2; several on a line (83) (0.9 f_u
/// A_t plus f_y/√3 A_v)/γ_M2 with A_t = (e_2 − d_0/2) t, A_v = ((n − 1) p + e_1)
/// t, e_2 from the line to the leg's toe. Several gauge lines (6.2.4.6:
/// "une attention particulière"): the outer line alone carrying the force
/// (on the safe side, said).
#[allow(clippy::too_many_arguments)]
fn angle_connection(
    d: &MemberDesign,
    end: Option<&EndDesign>,
    b: &Bolts,
    hole: f64,
    t: f64,
    width: f64,
    fy: f64,
    fu: f64,
) -> Result<(f64, &'static str, Option<&'static str>), &'static str> {
    let lines = b.holes.unwrap_or(1).max(1);
    // The fewest bolts a line can have: which line the odd bolt is on is
    // not known (2026-12-24; before, the most).
    let n = (b.count / lines).max(1);
    let gauges = end.map(|e| e.gauges.as_slice()).unwrap_or(&[]);
    let toe = match gauges.iter().copied().reduce(f64::max) {
        Some(g) => width - g,
        None => end
            .and_then(|e| e.edge_distance)
            .or(d.edge_distance)
            .ok_or("no edge distance")?,
    };
    let said = (lines > 1).then_some("6.2.4.4: the outer gauge line alone");
    if n == 1 {
        let v = 0.9 * fu * (2.0 * toe - hole).max(0.0) * t / gamma_m2();
        return Ok((v, "one bolt (84)", said));
    }
    let e1 = end
        .and_then(|e| e.end_distance)
        .or(d.end_distance)
        .ok_or("no end distance")?;
    let p = end.and_then(|e| e.pitch).or(d.spacing).ok_or("no pitch")?;
    let at = (toe - hole / 2.0).max(0.0) * t;
    let av = (f64::from(n - 1) * p + e1) * t;
    let v = (0.9 * fu * at + fy / 3f64.sqrt() * av) / gamma_m2();
    Ok((v, "shear and tearing (83)", said))
}

/// The SIA 263 capacities of member `m`, and what the stability check
/// with bending needs ([`Stability`]). `partner_in_tension` as for
/// ASCE 10-97's: for a crossing diagonal with a partner, whether that
/// partner is in tension in this load case (none: no partner, or not a
/// crossing diagonal).
pub fn capacity(m: &Member, partner_in_tension: Option<bool>) -> (Capacity, Option<Stability>) {
    capacity_worked(m, partner_in_tension, None)
}

/// The same with buckling lengths worked out from the member's bracing
/// in this load case (`worked`, [`crate::lengths`]; none: its own or
/// assumed, as [`capacity`]).
pub fn capacity_worked(
    m: &Member,
    partner_in_tension: Option<bool>,
    worked: Option<&Worked>,
) -> (Capacity, Option<Stability>) {
    crate::memo::capacity(
        &m.id,
        partner_in_tension,
        worked.map_or(0, |w| w.key),
        || capacity_of(m, partner_in_tension, worked),
    )
}

fn capacity_of(
    m: &Member,
    partner_in_tension: Option<bool>,
    worked: Option<&Worked>,
) -> (Capacity, Option<Stability>) {
    let s = &m.section;
    let d = &m.design;
    let mut out = Capacity::default();
    let Some(fy) = s.yield_strength else {
        return (out, None);
    };
    let e_mod = s.e;
    let a = s.area;
    let mut assumed: Vec<String> = Vec::new();
    let mut limits: Vec<String> = Vec::new();
    let props = s.profile.as_ref().and(s.properties.clone());
    let shape = s.profile.as_ref().map(|p| p.shape.clone());
    let single_angle = matches!(
        shape,
        Some(ohl_sections::Shape::EqualAngle { .. } | ohl_sections::Shape::UnequalAngle { .. })
    );
    let crossed = matches!(shape, Some(ohl_sections::Shape::CrossAngle { .. }));
    // Buckling lengths (5.4.1.3): between the joints held.
    let length = match worked {
        // (A piece of a cut member has the whole one's `lk`.)
        Some(_) => m.length,
        None => m.lk.unwrap_or(m.length),
    };
    let ratios = match (worked, d.length_ratios) {
        (Some(w), _) => [&w.y, &w.z, &w.v].map(|x| x.length / m.length),
        (None, Some(r)) => r,
        (None, None) => {
            if m.lk.is_none() && m.k == 1.0 {
                assumed.push("buckling lengths L (5.4.1.3)".into());
            }
            [if m.lk.is_some() { 1.0 } else { m.k }; 3]
        }
    };
    // What the lengths from the bracing took (a free end, supports not
    // counted).
    if let Some(w) = worked {
        assumed.extend(w.notes.iter().cloned());
    }
    let ends = &m.conditions;
    let eccentric = ends.eccentric.iter().any(|c| c.value != Some(false));
    if ends.eccentric.iter().any(|c| c.source == Source::Assumed) && single_angle {
        assumed.push("connected eccentrically".into());
    }
    // Class and effective area.
    // A round tube of class 4 has no resistance in compression or bending
    // by the code: refused (2026-12-21; before, its tension's net section
    // was left out too).
    let outside = s.profile.is_some()
        && matches!(shape, Some(ohl_sections::Shape::CircularHollow { .. }))
        && classify(s, fy).is_none();
    let classed = match classify(s, fy) {
        Some(c) => c,
        None if outside => Classed {
            class: 4,
            a_eff: a,
            rho_min: 1.0,
        },
        None => {
            assumed.push("section class 3 (no library profile)".into());
            Classed {
                class: 3,
                a_eff: a,
                rho_min: 1.0,
            }
        }
    };
    let class4 = classed.class == 4;
    // The axes: (name, I, L_K, curve).
    let (strong_curve, said) = curve(s, true);
    let (weak_curve, _) = curve(s, false);
    if let Some(w) = said {
        assumed.push(w.into());
    }
    let mut axes: Vec<(&'static str, f64, f64, Curve)> = Vec::new();
    match (&props, single_angle || crossed) {
        (Some(q), true) => {
            // Worked out: u and v between the joints held along each.
            let (lu, lv) = match worked {
                Some(w) => (w.u.length, w.v.length),
                None => (ratios[0].max(ratios[1]) * length, ratios[2] * length),
            };
            let lv = lv * if eccentric || crossed { 0.9 } else { 1.0 };
            axes.push(("u", q.iu, lu, strong_curve));
            axes.push(("v", q.iv, lv, weak_curve));
        }
        _ => {
            let (strong_y, ia, ib) = if s.iy >= s.iz {
                (true, s.iy, s.iz)
            } else {
                (false, s.iz, s.iy)
            };
            let (la, lb) = if strong_y {
                (ratios[0] * length, ratios[1] * length)
            } else {
                (ratios[1] * length, ratios[0] * length)
            };
            let (na, nb) = if strong_y { ("y", "z") } else { ("z", "y") };
            axes.push((na, ia, la, strong_curve));
            axes.push((nb, ib, lb, weak_curve));
            if !single_angle && s.i_min > 0.0 && s.i_min < ib * 0.999 {
                axes.push(("v", s.i_min, ratios[2] * length, weak_curve));
            }
        }
    }
    // A crossing diagonal whose partner is not in tension: its whole
    // length out of the plane (as for ASCE 10-97); worked out from the
    // bracing, the crossing holds in its plane only already.
    if d.class == Some(MemberClass::Crossing)
        && partner_in_tension != Some(true)
        && worked.is_none()
    {
        let geometric = s.iy.min(s.iz);
        if geometric > 0.0 {
            axes.push((OUT_OF_PLANE, geometric, m.whole_length(), weak_curve));
            assumed.push(if partner_in_tension.is_some() {
                "crossing partner not in as much tension as this compression (Table 13, note 2): \
                 unbraced out of plane"
                    .into()
            } else {
                "crossing diagonal without a partner: unbraced out of plane".into()
            });
        }
    }
    // Flexural buckling (4.5.1), λ̄_K by 5.3.8 for class 4.
    let area_factor = (classed.a_eff / a).sqrt();
    let lambda_e = std::f64::consts::PI * (e_mod / fy).sqrt();
    let mut n_k = f64::INFINITY;
    let mut governs = String::new();
    let mut lambda_max: f64 = 0.0;
    for &(name, i, lk, c) in &axes {
        if i <= 0.0 || lk <= 0.0 {
            continue;
        }
        let lk_i = lk / (i / a).sqrt();
        lambda_max = lambda_max.max(lk_i);
        let lb = lk_i / lambda_e * area_factor;
        let n = chi(lb, c.alpha()) * fy * classed.a_eff / gamma_m1();
        if n < n_k {
            n_k = n;
            governs = format!("λ_K {lk_i:.0} about {name}, curve {}", c.letter());
            if let Some(w) = worked {
                governs.push_str(&format!(
                    " (L {}, from the bracing{})",
                    w.of(name).words(),
                    if name == "v" && (eccentric || crossed) && (single_angle || crossed) {
                        ", × 0.9 (5.4.1.6)"
                    } else {
                        ""
                    }
                ));
            }
        }
    }
    // Torsional and torsional-flexural buckling by elastic theory; of a
    // crossing diagonal not held out of its plane over its whole length.
    let (twist, bend) = if axes.iter().any(|a| a.0 == OUT_OF_PLANE) {
        crate::shared::unheld_lengths(length, m.whole_length(), ratios)
    } else if let Some(w) = worked.filter(|w| w.twist != length) {
        (w.twist, ratios.map(|r| r * length / w.twist))
    } else {
        (length, ratios)
    };
    if let Some(r) = crate::shared::torsional_slenderness(s, twist, bend) {
        match r {
            Ok((l, what)) => {
                let lb = l / lambda_e * area_factor;
                let n = chi(lb, weak_curve.alpha()) * fy * classed.a_eff / gamma_m1();
                if n < n_k {
                    n_k = n;
                    let mode = if what.contains("flexural") {
                        "torsional-flexural"
                    } else {
                        "torsional"
                    };
                    governs = format!("λ {l:.0} {mode} (elastic), curve {}", weak_curve.letter());
                    assumed.push("free to warp".into());
                }
            }
            Err(()) => assumed.push("torsional buckling not checked (general profile)".into()),
        }
    }
    if !n_k.is_finite() {
        n_k = fy * classed.a_eff / gamma_m1();
        governs = "no second moment: squash".into();
    }
    if class4 {
        governs.push_str(&format!(", class 4: A_eff {:.0} mm²", classed.a_eff * 1e6));
    } else {
        governs.push_str(&format!(", class {}", classed.class));
    }
    let (limit, kind) = class_limit(d.class);
    if lambda_max > limit {
        limits.push(format!(
            "λ_K {lambda_max:.0} above {limit:.0} ({kind}, SIA 263 4.5.1.7)"
        ));
    }
    out.kl_r = Some(lambda_max);
    // The connection at each end.
    let angle = match shape {
        Some(ohl_sections::Shape::EqualAngle { h, .. }) => Some((h, h)),
        Some(ohl_sections::Shape::UnequalAngle { h, b, .. }) => Some((h.max(b), h.min(b))),
        _ => None,
    };
    let leg_t = match shape {
        Some(
            ohl_sections::Shape::EqualAngle { t, .. }
            | ohl_sections::Shape::UnequalAngle { t, .. }
            | ohl_sections::Shape::DoubleAngle { t, .. }
            | ohl_sections::Shape::StarAngle { t, .. }
            | ohl_sections::Shape::CrossAngle { t, .. },
        ) => Some(t),
        _ => None,
    };
    let thickness = d.thickness.or(leg_t);
    // The member's typical bolt for an end without bolts or holes in its
    // data: the first end whose connection gives bolts.
    let typical = (0..2).find_map(|end| {
        crate::shared::end_bolts(d, d.ends[end].as_ref(), &mut Vec::new())
            .map(|(b, _, _)| (b.diameter, b.hole))
    });
    let checks = [0, 1].map(|end| {
        let onto = &m.onto[end];
        end_check(
            d,
            d.ends[end].as_ref(),
            s,
            thickness,
            fy,
            a,
            angle,
            onto.as_ref(),
            typical,
        )
    });
    let at = |end: usize| m.joints[end].as_str();
    let alike = (checks[0].shear, checks[0].bearing, &checks[0].tension)
        == (checks[1].shear, checks[1].bearing, &checks[1].tension);
    let name = |what: &str, end: usize| {
        if alike {
            what.to_owned()
        } else {
            format!("{what} at {}", at(end))
        }
    };
    let mut comp = (n_k, governs.clone());
    for (end, c) in checks.iter().enumerate() {
        for (v, what) in [(c.shear, "bolt shear"), (c.bearing, "bearing")] {
            if let Some(v) = v
                && v < comp.0
            {
                comp = (v, name(what, end));
            }
        }
    }
    // Notes and limits, named by their end when the other end has not
    // the same.
    let merge = |pick: fn(&EndCheck) -> &Vec<String>| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (end, c) in checks.iter().enumerate() {
            for n in pick(c) {
                let n = if pick(&checks[1 - end]).contains(n) {
                    n.clone()
                } else {
                    format!("{n} at {}", at(end))
                };
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        out
    };
    let notes = merge(|c| &c.notes);
    limits.extend(merge(|c| &c.limits));
    let mut tension = (f64::INFINITY, String::new());
    for (end, c) in checks.iter().enumerate() {
        if c.tension.0 < tension.0 {
            tension = (c.tension.0, name(&c.tension.1, end));
        }
    }
    if let Some(t) = s.tension {
        tension = (t, "allowable".to_owned());
    }
    // The stability check with bending: the axes' N_cr, M_Rd, the
    // eccentricity of an angle bolted by one leg, the bow.
    // Without a library profile: its given values, bent about y and z (its
    // allowable moments as given); its lateral-torsional buckling is said
    // not checked ([`crate::check`]).
    let own = own_values(s);
    let of = props.as_ref().or(own.as_ref().filter(|_| shape.is_none()));
    let stability = of.map(|q| {
        let pair = if single_angle || crossed {
            [("u", q.iu, q.wel_u), ("v", q.iv, q.wel_v)]
        } else if s.iy >= s.iz {
            [
                (
                    "y",
                    s.iy,
                    if classed.class <= 2 {
                        q.wpl_y.or(s.wy)
                    } else {
                        s.wy
                    },
                ),
                (
                    "z",
                    s.iz,
                    if classed.class <= 2 {
                        q.wpl_z.or(s.wz)
                    } else {
                        s.wz
                    },
                ),
            ]
        } else {
            [
                (
                    "z",
                    s.iz,
                    if classed.class <= 2 {
                        q.wpl_z.or(s.wz)
                    } else {
                        s.wz
                    },
                ),
                (
                    "y",
                    s.iy,
                    if classed.class <= 2 {
                        q.wpl_y.or(s.wy)
                    } else {
                        s.wy
                    },
                ),
            ]
        };
        // Lengths as the flexural check took them.
        let lk_of = |n: &str| axes.iter().find(|a| a.0 == n).map_or(length, |a| a.2);
        let critical = |i: f64, lk: f64| std::f64::consts::PI.powi(2) * e_mod * i / (lk * lk);
        // A diagonal not held out of the plane bends out of it over its
        // whole length: that critical load bounds the one of either axis
        // (the plane's is not known; u and v both bend out of it), and its
        // compressed chord is not held in between (2026-12-24; before, the
        // short lengths). None: held.
        let free = axes.iter().find(|a| a.0 == OUT_OF_PLANE);
        let n_free = free.map_or(f64::INFINITY, |a| critical(a.1, a.2));
        let chord = free.map_or(ratios, |a| ratios.map(|r| r.max(a.2 / length)));
        // The eccentricity of an angle bolted by one leg (5.4.1.2): the
        // force on the back of the bolted leg at its gauge line.
        let mut offsets: Vec<[f64; 2]> = Vec::new();
        let mut ecc_used = false;
        if single_angle && eccentric {
            for (o, said) in angle_offsets(m, q) {
                offsets.push(o);
                assumed.extend(said.filter(|w| !assumed.contains(w)));
            }
            ecc_used = !offsets.is_empty();
            if offsets.is_empty() {
                assumed.push("eccentricity of the connection not known: left out".into());
            }
        }
        if offsets.is_empty() {
            offsets.push([0.0; 2]);
        }
        // Class 4: the effective section's moduli, and its centroid: moved
        // by `shift` towards the heel, the force is that much farther from
        // it (5.3.1.3; 2026-12-24, before: nearer).
        let mut w_factor = classed.rho_min;
        if class4
            && let Some((shift, w)) = crate::memo::effective(
                s.profile.as_ref().map_or("", |p| p.id.as_str()),
                fy,
                q.wel_v.unwrap_or(0.0),
                || effective_angle(s, fy, q),
            )
        {
            for o in &mut offsets {
                *o = [o[0] - shift[0], o[1] - shift[1]];
            }
            w_factor = w;
        }
        // Into the principal axes: about u the offset along v, about v that
        // along u; the larger of the two ends about each.
        let th = q.principal_angle;
        let mut e = [0.0f64; 2];
        for [dy, dz] in offsets {
            let about = [
                -dy * th.sin() + dz * th.cos(),
                dy * th.cos() + dz * th.sin(),
            ];
            for (e, x) in e.iter_mut().zip(about) {
                if x.abs() > e.abs() {
                    *e = x;
                }
            }
        }
        let ltb = lateral_torsional(s, q, pair[1].1, chord, length, single_angle);
        if let Some(w) = ltb.1 {
            assumed.push(w.into());
        }
        let elastic = |name: &str| match name {
            "u" => q.wel_u,
            "v" => q.wel_v,
            "y" => s.wy.or(q.wel_y),
            _ => s.wz.or(q.wel_z),
        };
        let axis = |k: usize, lt: Option<(f64, f64)>| {
            let (name, i, w) = pair[k];
            let w_el = elastic(name).unwrap_or(0.0);
            let w = w.unwrap_or(0.0) * if class4 { w_factor } else { 1.0 };
            let given = match name {
                "y" => s.moment_y,
                "z" => s.moment_z,
                _ => None,
            };
            let lk = lk_of(name);
            let c = if k == 0 { strong_curve } else { weak_curve };
            // The bow out of the plane, as far as it is about this axis: the
            // plane is that of a leg, of u and v a turn of θ away.
            let turned = match name {
                "u" | "v" => th.sin().abs().max(th.cos().abs()),
                _ => 1.0,
            };
            let w_free = free.map_or(0.0, |a| weak_curve.bow() * a.2 * turned);
            Axis {
                name,
                n_cr: if lk > 0.0 {
                    critical(i, lk).min(n_free)
                } else {
                    n_free
                },
                m_rd: given.unwrap_or(fy * w / gamma_m1()),
                w,
                w_el,
                e: e[k],
                w0: (c.bow() * lk.max(0.0)
                    / if name == "v" && (eccentric || crossed) {
                        0.9
                    } else {
                        1.0
                    })
                .max(w_free),
                lt,
            }
        };
        Stability {
            class: classed.class,
            axes: [axis(0, ltb.0), axis(1, None)],
            n_k,
            n_t: tension.0,
            a_eff: classed.a_eff,
            fy,
            eccentric: ecc_used,
        }
    });
    if outside {
        out.refused = Some("a round tube of class 4 (D/t above 90 ε²) is outside SIA 263".into());
    } else {
        out.compression = Some(comp);
    }
    out.tension = Some(tension);
    out.compression_assumed = assumed;
    out.compression_assumed.extend(notes.iter().cloned());
    out.tension_assumed = notes;
    if !limits.is_empty() {
        out.limit = Some(limits.join("; "));
    }
    if ends.connected.contains(&true) {
        for end in 0..2 {
            let c = &ends.eccentric[end];
            let word = match c.value {
                Some(true) => "eccentric",
                Some(false) => "concentric",
                None => "eccentric at one end",
            };
            out.joints.push(match &c.why {
                Some(w) => format!("{} {word} ({}: {w})", at(end), c.source.words()),
                None => format!("{} {word} ({})", at(end), c.source.words()),
            });
        }
    }
    (out, stability.filter(|_| !outside))
}

/// The given values of a section without a library profile, as far as the
/// stability check reads them (its axes y and z; no plastic moduli).
fn own_values(s: &Section) -> Option<ohl_sections::Properties> {
    (s.iy > 0.0 && s.iz > 0.0).then(|| ohl_sections::Properties {
        area: s.area,
        centroid: [0.0; 2],
        width: 0.0,
        depth: 0.0,
        iy: s.iy,
        iz: s.iz,
        iyz: 0.0,
        iu: s.iy.max(s.iz),
        iv: s.i_min,
        principal_angle: 0.0,
        it: Some(s.j),
        shear_centre: None,
        warping: None,
        wel_y: s.wy,
        wel_z: s.wz,
        wel_u: None,
        wel_v: None,
        wpl_y: None,
        wpl_z: None,
        gyration_y: 0.0,
        gyration_z: 0.0,
        gyration_u: 0.0,
        gyration_v: 0.0,
        shear_area_y: None,
        shear_area_z: None,
    })
}

/// The offsets (Δy, Δz) of the bolts' force on an angle bolted by one leg
/// from its centroid, one per end not connected concentrically
/// (2026-12-24; before, the first end's alone), in the profile's axes (heel
/// at the origin, leg h along z, leg b along y), m: on the back of the
/// bolted leg, at its gauge line(s) (their mean), else the farthest gauge
/// Table 17 allows (the leg less the minimum edge distance; on the safe
/// side), else the middle of the leg's flat; with what was assumed.
fn angle_offsets(m: &Member, q: &ohl_sections::Properties) -> Vec<([f64; 2], Option<String>)> {
    let d = &m.design;
    let Some((h, b, t, r)) = m.section.profile.as_ref().and_then(|p| match p.shape {
        ohl_sections::Shape::EqualAngle { h, t, r } => Some((h, h, t, r)),
        ohl_sections::Shape::UnequalAngle { h, b, t, r } => Some((h, b, t, r)),
        _ => None,
    }) else {
        return Vec::new();
    };
    let (cy, cz) = (q.centroid[0], q.centroid[1]);
    let one = |end: Option<&EndDesign>| {
        let leg = end.and_then(|e| e.leg).or(d.connected_leg);
        // The leg along y (width b) or along z (width h).
        let along_y = match leg {
            Some(ConnectedLeg::Long) => b >= h,
            Some(ConnectedLeg::Short) => b < h || h == b,
            _ => b <= h,
        };
        let width = if along_y { b } else { h };
        let gauges = end.map_or(&[][..], |e| &e.gauges);
        let dia = end
            .and_then(|e| e.bolts.and_then(|b| b.diameter))
            .or(d.bolts.map(|b| b.diameter));
        let (g, said) = if !gauges.is_empty() {
            (gauges.iter().sum::<f64>() / gauges.len() as f64, None)
        } else if let Some([_, _, e2]) = dia.and_then(bolt_minimums) {
            (width - e2, Some("gauge the farthest Table 17 allows"))
        } else {
            (
                (t + r + width) / 2.0,
                Some("gauge the middle of the leg's flat"),
            )
        };
        let offset = if along_y {
            [g - cy, -cz]
        } else {
            [-cy, g - cz]
        };
        (offset, said.map(str::to_owned))
    };
    (0..2)
        .filter(|&k| m.conditions.eccentric[k].value != Some(false))
        .map(|k| one(d.ends[k].as_ref()))
        .collect()
}

/// A class 4 angle's effective section (its legs b_eff = ρ b from the
/// heel, 4.5.3): the shift of its centroid (Δy, Δz), m, and its least
/// principal modulus over the gross one's.
fn effective_angle(s: &Section, fy: f64, q: &ohl_sections::Properties) -> Option<([f64; 2], f64)> {
    let (h, b, t, r) = match s.profile.as_ref()?.shape {
        ohl_sections::Shape::EqualAngle { h, t, r } => (h, h, t, r),
        ohl_sections::Shape::UnequalAngle { h, b, t, r } => (h, b, t, r),
        _ => return None,
    };
    let leg = |w: f64| t / 2.0 + rho((w - t / 2.0) / t, K_OUTSTAND, fy) * (w - t / 2.0);
    let (he, be) = (leg(h), leg(b));
    let shape = if (he - be).abs() < 1e-12 {
        ohl_sections::Shape::EqualAngle {
            h: he,
            t,
            r: r.min(he - t),
        }
    } else {
        ohl_sections::Shape::UnequalAngle {
            h: he,
            b: be,
            t,
            r: r.min(he.min(be) - t).max(0.0),
        }
    };
    let mut p = s.profile.clone()?;
    p.shape = shape;
    let e = p.properties();
    let ratio = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) if b > 0.0 => a / b,
        _ => 1.0,
    };
    let w = ratio(e.wel_u, q.wel_u)
        .min(ratio(e.wel_v, q.wel_v))
        .min(1.0);
    Some((
        [e.centroid[0] - q.centroid[0], e.centroid[1] - q.centroid[1]],
        w,
    ))
}

/// Lateral-torsional buckling about the major axis (Annex B; σ_cr,D at η =
/// 1 and α_D): I sections σ_cr,D = √(σ_Dv² + σ_Dw²) (91–93), the
/// compressed chord the flange and a third of the compressed half web;
/// channels, angles and other open sections σ_Dv only (approximate: Annex
/// B is for doubly symmetric sections; said); closed sections and bars
/// none. α_D 0.49 (welded; rolled and welded not told apart, on the safe
/// side).
fn lateral_torsional(
    s: &Section,
    q: &ohl_sections::Properties,
    i_minor: f64,
    ratios: [f64; 3],
    length: f64,
    angle: bool,
) -> (Option<(f64, f64)>, Option<&'static str>) {
    use ohl_sections::Shape as S;
    let Some(shape) = s.profile.as_ref().map(|p| &p.shape) else {
        return (None, None);
    };
    let k = q.it.unwrap_or(s.j);
    let w = if angle { q.wel_u } else { s.wy.or(q.wel_y) };
    let Some(w) = w.filter(|w| *w > 0.0) else {
        return (None, None);
    };
    let ld = if angle { ratios[2] } else { ratios[1] } * length;
    if ld <= 0.0 {
        return (None, None);
    }
    let alpha_d = 0.49;
    let g = s.g;
    let e = s.e;
    let sigma_v = std::f64::consts::PI / (ld * w) * (g * k * e * i_minor).sqrt();
    match *shape {
        S::ISection { h, b, tw, tf, .. } => {
            let hc = (h - 2.0 * tf) / 2.0;
            let af = b * tf + tw * hc / 3.0;
            let i_f = tf * b.powi(3) / 12.0 + (hc / 3.0) * tw.powi(3) / 12.0;
            let i2 = i_f / af;
            let sigma_w = std::f64::consts::PI.powi(2) * e * i2 / (ld * ld);
            (
                Some(((sigma_v * sigma_v + sigma_w * sigma_w).sqrt(), alpha_d)),
                Some("lateral-torsional: α_D 0.49 (as welded)"),
            )
        }
        S::Channel { .. } | S::EqualAngle { .. } | S::UnequalAngle { .. } => (
            Some((sigma_v, alpha_d)),
            Some("lateral-torsional by Annex B (92) alone: approximate for this profile"),
        ),
        _ => (None, None),
    }
}

/// The internal moments of a member about the stability check's two axes
/// (major first), from its end forces in local axes (`[.., M_y,i (4),
/// M_z,i (5), .., M_y,j (10), M_z,j (11)]`) and the loads along it.
/// Principal axes u, v (an angle; 2026-11-18 — before, an angle's moments
/// about its geometric axes were dropped here, not on the safe side): the
/// moment about either is at most |M_y| + |M_z| whatever the axes' angle,
/// taken about each, uniform at the larger end's (on the safe side: the
/// largest size, ψ = 1); the same of the moments along it (2026-12-24;
/// before, an angle's at its ends only).
pub fn frame_moments(st: &Stability, f: &MemberForces) -> Moments {
    let e = &f.end_forces;
    let my = [-e[4], e[10]];
    let mz = [-e[5], e[11]];
    let bound = (my[0].abs() + mz[0].abs()).max(my[1].abs() + mz[1].abs());
    let along = moments_along(f);
    let l2 = f.length * f.length / 8.0;
    let between = [2, 1].map(|k: usize| (f.span_load[k].abs() + f.lumped_load[k].abs()) * l2);
    let pick = |v: [f64; 2]| {
        st.axes.each_ref().map(|a| match a.name {
            "y" => v[0],
            "z" => v[1],
            _ => v[0] + v[1],
        })
    };
    let ends = st.axes.each_ref().map(|a| match a.name {
        "y" => my,
        "z" => mz,
        _ => [bound, bound],
    });
    let mut largest = pick(along);
    for (l, [i, j]) in largest.iter_mut().zip(&ends) {
        *l = l.max(i.abs()).max(j.abs());
    }
    Moments {
        ends,
        largest,
        between: pick(between),
    }
}

/// The class of a section (none: outside the code's tables, or no library
/// profile).
pub fn class_of(s: &Section, fy: f64) -> Option<u8> {
    classify(s, fy).map(|c| c.class)
}
