// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Test-only reference: a span's stretch fixed point
//! ([`crate::change_of_state::span_at`]) in double-double arithmetic.
//!
//! A double-double number is the unevaluated sum of two `f64`
//! (`hi + lo`, `|lo| ≤ ulp(hi) / 2`): about 32 significant digits, with
//! error-free sums and products (Knuth's two-sum, the fused multiply-add)
//! as in Bailey's QD library. The catenary of the span, its mean tension
//! and the stretch are computed in it; the fixed point is found in it by
//! halving a bracket to 10⁻¹⁸ of \\( k \\) ([`fixed_point`]).
//!
//! What stays `f64`: the inputs as given (tension, loads, geometry, the
//! thermal factor and the weight strain the callers computed), and a
//! non-linear cable's tension at a strain ([`Mechanics::tension`]). Its
//! inverse, the strain at the mean tension, is found here to adjacent
//! `f64` (about 2·10⁻¹⁹ of strain at 10⁻³), against the mean tension in
//! double-double; the curve's own rounding (a few ulp of the tension)
//! moves that strain by about ulp(T)/EA, 10⁻¹⁹ again. Both enter the
//! stretch as they are, so the reference \\( k \\) is good to about
//! 10⁻¹⁸ relative, far inside what it checks (10⁻¹²).

use ohl_cables::mechanics::{MaterialState, Mechanics};
use ohl_core::units::{Force, Temperature};

use crate::catenary::SpanGeometry;
use crate::change_of_state::LoadState;

/// A double-double number `hi + lo`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dd {
    pub hi: f64,
    pub lo: f64,
}

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bb = s - a;
    (s, (a - (s - bb)) + (b - bb))
}

fn quick_two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    (s, b - (s - a))
}

fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    (p, a.mul_add(b, -p))
}

/// ln 2 to double-double.
const LN2: Dd = Dd {
    hi: std::f64::consts::LN_2,
    lo: 2.319_046_813_846_299_6e-17,
};

impl Dd {
    pub fn new(x: f64) -> Self {
        Self { hi: x, lo: 0.0 }
    }

    pub fn to_f64(self) -> f64 {
        self.hi + self.lo
    }

    pub fn neg(self) -> Self {
        Self {
            hi: -self.hi,
            lo: -self.lo,
        }
    }

    pub fn add(self, o: Self) -> Self {
        let (s1, s2) = two_sum(self.hi, o.hi);
        let (t1, t2) = two_sum(self.lo, o.lo);
        let (s1, s2) = quick_two_sum(s1, s2 + t1);
        let (hi, lo) = quick_two_sum(s1, s2 + t2);
        Self { hi, lo }
    }

    pub fn sub(self, o: Self) -> Self {
        self.add(o.neg())
    }

    pub fn mul(self, o: Self) -> Self {
        let (p1, p2) = two_prod(self.hi, o.hi);
        let (hi, lo) = quick_two_sum(p1, p2 + (self.hi * o.lo + self.lo * o.hi));
        Self { hi, lo }
    }

    /// Times a power of two (exact).
    fn scale(self, two_power: f64) -> Self {
        Self {
            hi: self.hi * two_power,
            lo: self.lo * two_power,
        }
    }

    pub fn div(self, o: Self) -> Self {
        let q1 = self.hi / o.hi;
        let r = self.sub(o.mul(Self::new(q1)));
        let q2 = r.hi / o.hi;
        let r = r.sub(o.mul(Self::new(q2)));
        let q3 = r.hi / o.hi;
        let (hi, lo) = quick_two_sum(q1, q2);
        Self { hi, lo }.add(Self::new(q3))
    }

    pub fn sqrt(self) -> Self {
        if self.hi <= 0.0 {
            return Self::new(0.0);
        }
        // Karp's trick: one Newton step from the f64 root.
        let x = 1.0 / self.hi.sqrt();
        let ax = Self::new(self.hi * x);
        let diff = self.sub(ax.mul(ax));
        let (hi, lo) = two_sum(ax.hi, diff.hi * (x * 0.5));
        Self { hi, lo }
    }

    pub fn hypot(self, o: Self) -> Self {
        self.mul(self).add(o.mul(o)).sqrt()
    }

    /// \\( e^x \\): x = m ln 2 + r, r / 512 by its Taylor series to
    /// e^r − 1, squared up nine times as \\( 2s + s^2 \\), times 2^m.
    pub fn exp(self) -> Self {
        let m = (self.hi / LN2.hi).round();
        let r = self.sub(LN2.mul(Self::new(m))).scale(1.0 / 512.0);
        let (mut s, mut term) = (r, r);
        for n in 2..=14 {
            term = term.mul(r).div(Self::new(n as f64));
            s = s.add(term);
        }
        for _ in 0..9 {
            s = s.scale(2.0).add(s.mul(s));
        }
        s.add(Self::new(1.0)).scale(2f64.powi(m as i32))
    }

    /// \\( \ln x \\) by Newton's method on [`Self::exp`] from the `f64`
    /// logarithm (each step doubles the digits).
    pub fn ln(self) -> Self {
        let mut y = Self::new(self.hi.ln());
        for _ in 0..2 {
            y = y.add(self.mul(y.neg().exp())).sub(Self::new(1.0));
        }
        y
    }

    pub fn sinh(self) -> Self {
        let e = self.exp();
        e.sub(Self::new(1.0).div(e)).scale(0.5)
    }

    pub fn cosh(self) -> Self {
        let e = self.exp();
        e.add(Self::new(1.0).div(e)).scale(0.5)
    }

    pub fn asinh(self) -> Self {
        if self.hi < 0.0 {
            return self.neg().asinh().neg();
        }
        self.add(self.mul(self).add(Self::new(1.0)).sqrt()).ln()
    }
}

/// How the span's stretch follows from its mean tension: the closure the
/// caller gives [`crate::change_of_state::span_at`].
#[derive(Debug, Clone)]
pub(crate) enum Model<'a> {
    /// Linear elastic: \\( k = e^{\alpha \Delta t} (1 + \bar T / EA) \\),
    /// the thermal factor as the caller computed it.
    Linear { thermal: f64, axial_stiffness: f64 },
    /// Non-linear: \\( k = (1 + \varepsilon(\bar T)) / (1 + \varepsilon_w) \\)
    /// ([`crate::nonlinear::NonlinearSection`]).
    Nonlinear {
        mechanics: &'a Mechanics,
        temperature: Temperature,
        material: &'a MaterialState,
        weight_strain: f64,
    },
}

/// The span at the reference fixed point.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reference {
    /// The stretch \\( k \\).
    pub stretch: Dd,
    /// The largest sag below the chord, m.
    pub sag: Dd,
    /// The larger of the two clamps' tensions, N.
    pub max_tension: Dd,
}

/// The span's catenary at tension `h` carrying `state`'s load at stretch
/// `k`: its parameter, low point and mean tension (over its length).
struct Shape {
    c: Dd,
    low_point_x: Dd,
    mean_tension: Dd,
}

fn shape(h: f64, state: &LoadState, g: SpanGeometry, k: Dd) -> Shape {
    let (q, w, wind) = (state.load.si(), state.weight.si(), state.wind.si());
    let load = if w == 0.0 {
        Dd::new(q)
    } else {
        let vertical = if wind == 0.0 {
            Dd::new(q)
        } else {
            Dd::new(q)
                .sub(Dd::new(wind))
                .mul(Dd::new(q).add(Dd::new(wind)))
                .sqrt()
        };
        let ice = vertical.sub(Dd::new(w));
        let ice = if ice.hi > 0.0 { ice } else { Dd::new(0.0) };
        ice.add(Dd::new(w).div(k)).hypot(Dd::new(wind))
    };
    let (hh, s, rise) = (Dd::new(h), Dd::new(g.span.si()), Dd::new(g.rise.si()));
    let c = hh.div(load);
    let a = s.div(c.scale(2.0));
    let chord_part = c.scale(2.0).mul(a.sinh());
    let turn = rise.div(chord_part).asinh();
    let low_point_x = s.scale(0.5).sub(c.mul(turn));
    let length = rise.hypot(chord_part);
    // s − 2 x_m = 2 c asinh(…): no cancellation.
    let integral = hh.mul(
        s.scale(0.5).add(
            c.scale(0.5)
                .mul(s.div(c).sinh())
                .mul(turn.scale(2.0).cosh()),
        ),
    );
    Shape {
        c,
        low_point_x,
        mean_tension: integral.div(length),
    }
}

/// The stretch the model gives at mean tension `t`.
fn stretch(model: &Model<'_>, t: Dd) -> Dd {
    match model {
        Model::Linear {
            thermal,
            axial_stiffness,
        } => Dd::new(*thermal).mul(Dd::new(1.0).add(t.div(Dd::new(*axial_stiffness)))),
        Model::Nonlinear {
            mechanics,
            temperature,
            material,
            weight_strain,
        } => {
            let above = |e: f64| {
                Dd::new(mechanics.tension(e, *temperature, material).si())
                    .sub(t)
                    .hi
                    > 0.0
            };
            // Bracket from the f64 inverse, then halve to adjacent floats.
            let guess = mechanics
                .strain(Force::from_si(t.to_f64()), *temperature, material)
                .expect("strain at the mean tension");
            let (mut lo, mut hi) = (guess - 1e-12, guess + 1e-12);
            while above(lo) {
                lo -= 1e-12;
            }
            while !above(hi) {
                hi += 1e-12;
            }
            loop {
                let mid = 0.5 * (lo + hi);
                if mid <= lo || mid >= hi {
                    break;
                }
                if above(mid) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let strain = Dd::new(lo).add(Dd::new(hi)).scale(0.5);
            Dd::new(1.0)
                .add(strain)
                .div(Dd::new(1.0).add(Dd::new(*weight_strain)))
        }
    }
}

/// The reference fixed point of span `g` at tension `h` in `state`
/// near stretch `start` (e.g. the value `span_at` took): the root of
/// \( F(k) - k \), \( F \) the stretch of the span carrying its load at
/// \( k \), bracketed around `start` (widened tenfold until the sign
/// changes) and halved in double-double until the bracket is within
/// 10⁻¹⁸ of \( k \). Halving, not the fixed-point passes themselves:
/// on very slack spans \( F \) turns \( k \) back by more than half of
/// a change, and the passes would take hundreds of steps there.
pub(crate) fn fixed_point(
    h: f64,
    state: &LoadState,
    g: SpanGeometry,
    model: &Model<'_>,
    start: f64,
) -> Reference {
    let excess = |k: Dd| stretch(model, shape(h, state, g, k).mean_tension).sub(k);
    let mut width = 1e-12 * start;
    let (mut lo, mut hi) = loop {
        let (lo, hi) = (Dd::new(start - width), Dd::new(start + width));
        if (excess(lo).hi > 0.0) != (excess(hi).hi > 0.0) {
            break (lo, hi);
        }
        width *= 10.0;
        assert!(
            width < 0.5 * start,
            "no reference stretch near {start} at H = {h} N"
        );
    };
    let rising = excess(hi).hi > 0.0;
    while hi.sub(lo).to_f64() > 1e-18 * start {
        let mid = lo.add(hi).scale(0.5);
        if (excess(mid).hi > 0.0) == rising {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let k = lo.add(hi).scale(0.5);
    let sh = shape(h, state, g, k);
    let (s, rise) = (Dd::new(g.span.si()), Dd::new(g.rise.si()));
    // Largest sag where the wire runs parallel to the chord.
    let x = sh.low_point_x.add(sh.c.mul(rise.div(s).asinh()));
    let two_c = sh.c.scale(2.0);
    let y = two_c
        .mul(x.sub(sh.low_point_x.scale(2.0)).div(two_c).sinh())
        .mul(x.div(two_c).sinh());
    let sag = rise.mul(x).div(s).sub(y);
    let at = |x: Dd| Dd::new(h).mul(x.sub(sh.low_point_x).div(sh.c).cosh());
    let (left, right) = (at(Dd::new(0.0)), at(s));
    Reference {
        stretch: k,
        sag,
        max_tension: if left.sub(right).hi > 0.0 {
            left
        } else {
            right
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Dd, b: f64, tol: f64) {
        assert!(
            (a.to_f64() - b).abs() <= tol * b.abs().max(1e-300),
            "{a:?} vs {b}"
        );
    }

    /// The double-double functions against known values: products and
    /// quotients exact past `f64`, e and ln 2 to 32 digits, sinh/cosh/
    /// asinh against `f64` and each other.
    #[test]
    fn double_double_is_exact_past_f64() {
        // (1 + 2⁻⁶⁰)² keeps the 2⁻⁶⁰ terms f64 drops.
        let x = Dd::new(1.0).add(Dd::new(2f64.powi(-60)));
        let sq = x.mul(x);
        assert_eq!(sq.hi, 1.0);
        assert_eq!(sq.lo, 2f64.powi(-59));
        // 1/3 · 3 = 1 to 32 digits.
        let third = Dd::new(1.0).div(Dd::new(3.0));
        assert!(third.mul(Dd::new(3.0)).sub(Dd::new(1.0)).to_f64().abs() < 1e-31);
        // e = 2.71828182845904523536028747135266…
        let e = Dd::new(1.0).exp();
        assert_eq!(e.hi, std::f64::consts::E);
        assert!((e.lo - 1.445_646_891_729_250_2e-16).abs() < 1e-31);
        // ln 2 back.
        let ln2 = Dd::new(2.0).ln();
        assert!(ln2.sub(LN2).to_f64().abs() < 1e-31);
        // √2 squared.
        let r2 = Dd::new(2.0).sqrt();
        assert!(r2.mul(r2).sub(Dd::new(2.0)).to_f64().abs() < 1e-31);
        for v in [-3.0, -0.3, 1e-4, 0.5, 2.0] {
            close(Dd::new(v).sinh(), v.sinh(), 1e-15);
            close(Dd::new(v).cosh(), v.cosh(), 1e-15);
            close(Dd::new(v).asinh(), v.asinh(), 1e-15);
            // cosh² − sinh² = 1, asinh(sinh v) = v, to ~30 digits.
            let (s, c) = (Dd::new(v).sinh(), Dd::new(v).cosh());
            assert!(c.mul(c).sub(s.mul(s)).sub(Dd::new(1.0)).to_f64().abs() < 1e-29);
            assert!(s.asinh().sub(Dd::new(v)).to_f64().abs() < 1e-29 * v.abs().max(1.0));
        }
    }
}
