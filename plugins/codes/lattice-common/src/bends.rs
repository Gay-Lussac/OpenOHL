// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A bent plate's bend as both codes check it: its records (moved from both
//! plugins' `bends`, 2026-12-01) and its stresses on the elastic section
//! with the lap's eccentricity (2026-12-25; the reasons and clauses in each
//! plugin's `bends`).

use crate::check::usage_order;
use crate::joints::note_once;

/// One bend as the interface gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Bend {
    /// The two flats, in words.
    pub part: String,
    /// Thickness, m.
    pub thickness: f64,
    /// Yield strength, Pa.
    pub fy: Option<f64>,
    /// The bend's length (the section's width), m.
    pub width: f64,
    /// Its inside radius, m.
    pub inner_radius: f64,
    /// A weld on either flat.
    pub welded: bool,
}

/// What acts on the section in one case: across (N, tension +), along
/// (N), about the bend line (N m), in the plate's plane (N m).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BendLoad {
    pub axial: f64,
    pub shear: f64,
    pub moment: f64,
    pub moment_in_plane: f64,
}

/// A bend's result: per case its usage and check, what governs, notes,
/// what is not on the safe side.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BendResult {
    pub usages: Vec<Option<(f64, String)>>,
    pub governs: String,
    pub notes: Vec<String>,
    pub not_safe: Vec<String>,
}

/// What a code gives of its own to the check of a bend.
#[derive(Debug, Clone, PartialEq)]
pub struct BendCode {
    /// The force across the bend as the code writes it: "P", "N".
    pub force: &'static str,
    /// The stress the section may reach: "F_y", "f_y/γ_M1".
    pub limit: &'static str,
    /// The resistance factor f_y is divided by (1: none).
    pub gamma: f64,
    /// The bending stresses as the code writes them: "M/S + M_in/S_in".
    pub bending: &'static str,
    /// The plastic moment as the code writes it: "w t² F_y/4".
    pub plastic: &'static str,
    /// Where the code takes the eccentricity in the member's own check.
    pub member: &'static str,
    /// The rule and its clauses.
    pub rule: String,
    /// The same of a bend yielding under the eccentricity.
    pub yielding_rule: String,
    /// What is said (not on the safe side) of a bend that yields.
    pub yields: &'static str,
}

/// The bend `b` in every case (`strengths`: each case's strength factor):
/// the comparison stress √(σ² + 3 τ²), σ the sum of the stresses of the
/// force and the two moments at the extreme fibre of the elastic section,
/// against f_y / γ. `eccentric`: per case the part of the moment about the
/// bend line that is the lap's eccentricity (N m; a case beyond the list:
/// none). `out`: the result with what the code says of the bend before
/// (its radius).
pub fn check_bend(
    code: &BendCode,
    b: &Bend,
    loads: &[BendLoad],
    eccentric: &[f64],
    strengths: &[f64],
    mut out: BendResult,
) -> BendResult {
    let Some(fy) = b.fy else {
        out.not_safe
            .push("the bend's bending not checked (no yield strength)".into());
        out.usages = vec![None; strengths.len()];
        return out;
    };
    let (w, t) = (b.width, b.thickness);
    if w <= 0.0 || t <= 0.0 {
        out.not_safe
            .push("the bend's bending not checked (its section not known)".into());
        out.usages = vec![None; strengths.len()];
        return out;
    }
    let fd = fy / code.gamma;
    let a = w * t;
    let s = w * t * t / 6.0;
    let s_in = t * w * w / 6.0;
    let mut worst: Option<f64> = None;
    for (n, strength) in strengths.iter().enumerate() {
        let Some(l) = loads.get(n) else {
            out.usages.push(None);
            continue;
        };
        let sigma = l.axial.abs() / a + l.moment.abs() / s + l.moment_in_plane.abs() / s_in;
        let tau = l.shear.abs() / a;
        let eq = (sigma * sigma + 3.0 * tau * tau).sqrt();
        let r = fd * strength;
        let u = if r > 0.0 { eq / r } else { f64::INFINITY };
        // The lap's eccentricity (decision 21): within the section's yield
        // it stays on the plate (the row as before); beyond, the bend
        // yields, the member takes the rest, and the equilibrium parts
        // alone decide.
        let m_e = eccentric
            .get(n)
            .map_or(0.0, |m| m.abs().min(l.moment.abs()));
        let BendCode {
            force,
            limit,
            bending,
            ..
        } = code;
        let section = format!(
            "the bend of {} ({:.0} × {:.0} mm): {force} {:.1} kN, M {:.2} kN m",
            b.part,
            w * 1000.0,
            t * 1000.0,
            l.axial / 1000.0,
            l.moment / 1000.0,
        );
        let others = format!(
            "M in its plane {:.2} kN m, V {:.1} kN",
            l.moment_in_plane / 1000.0,
            l.shear / 1000.0
        );
        let (shown, words) = if m_e > 0.0 && u > 1.0 && r > 0.0 {
            let m_eq = l.moment.abs() - m_e;
            let sigma_eq = l.axial.abs() / a + m_eq / s + l.moment_in_plane.abs() / s_in;
            let eq_eq = (sigma_eq * sigma_eq + 3.0 * tau * tau).sqrt();
            let u_eq = eq_eq / r;
            let m_pl = w * t * t * r / 4.0;
            let shown = u_eq.max(1.0);
            note_once(&mut out.not_safe, code.yields.into());
            (
                shown,
                format!(
                    "{section} — of it {:.2} kN m the eccentricity of the angle(s) bolted by one \
                     leg —, {others}: with the whole eccentricity √(σ² + 3τ²) {:.0} MPa, above \
                     {limit} {:.0} MPa — the bend yields under it: the plate takes at most what \
                     its section has left (its plastic moment {} {:.2} kN m; the eccentricity \
                     {:.1} times it), the member the rest ({}). Without it: σ = {force}/A + \
                     {bending} {:.0} MPa, τ = V/A {:.0} MPa, √(σ² + 3τ²) {:.0} MPa, {:.0} % of \
                     {limit} ({}) — shown: {:.0} %{}",
                    m_e / 1000.0,
                    eq / 1e6,
                    fd / 1e6,
                    code.plastic,
                    m_pl / 1000.0,
                    m_e / m_pl,
                    code.member,
                    sigma_eq / 1e6,
                    tau / 1e6,
                    eq_eq / 1e6,
                    u_eq * 100.0,
                    code.yielding_rule,
                    shown * 100.0,
                    if u_eq > 1.0 { "" } else { " (at yield)" }
                ),
            )
        } else {
            (
                u,
                format!(
                    "{section}, {others} — σ = {force}/A + {bending} {:.0} MPa, τ = V/A {:.0} \
                     MPa, √(σ² + 3τ²) {:.0} MPa of {limit} {:.0} MPa ({})",
                    sigma / 1e6,
                    tau / 1e6,
                    eq / 1e6,
                    fd / 1e6,
                    code.rule
                ),
            )
        };
        if worst.is_none_or(|x| usage_order(shown, x).is_gt()) {
            worst = Some(shown);
            out.governs = words.clone();
        }
        out.usages.push(Some((shown, words)));
    }
    out
}
