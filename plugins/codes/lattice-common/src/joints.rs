// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The records of a plate part's checks both codes share (moved from both
//! plugins' `joints`, 2026-12-01): a plate's steel, one check and a part's
//! checks, what acts on a part beside its force, a weld's input; a gusset
//! plate's effective length factor in compression.

use crate::check::usage_order;
use crate::groups::GroupResult;
use crate::{mm, undefined};

/// What is said of a plate in compression.
pub const BUCKLING_NOT_CHECKED: &str = "plate buckling not checked (neither ASCE 10-97 nor SIA \
                                        263 gives a rule for a gusset plate in compression) — \
                                        it can govern; check it by hand";

/// Why a part's check that needs its ultimate strength is left out, and
/// what makes it possible ([`Checked::left_out`]).
pub const NO_ULTIMATE: &str = "no ultimate strength";
/// See [`NO_ULTIMATE`].
pub const GIVE_ULTIMATE: &str = "give the ultimate strength";

/// The same where the plate's edge is not reached.
pub const NO_EDGE: &str = "the plate's edge not reached";
/// The same where its side edge is not reached.
pub const NO_SIDE_EDGE: &str = "the plate's side edge not reached";
/// See [`NO_EDGE`].
pub const GIVE_OUTLINE: &str = "give the plate's outline";

/// A plate's thickness and steel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateSteel {
    /// Thickness, m.
    pub thickness: f64,
    /// Yield strength, Pa.
    pub fy: Option<f64>,
    /// Ultimate strength, Pa.
    pub fu: Option<f64>,
}

/// One check: what (with its clause), the force on it and its
/// resistance, N (a distance check: the distance needed and the one
/// there, m).
#[derive(Debug, Clone, PartialEq)]
pub struct PlateCheck {
    /// What, with the clause.
    pub what: String,
    /// The force (or the distance needed).
    pub demand: f64,
    /// The resistance (or the distance there), before the strength factor.
    pub resistance: f64,
    /// A distance check: the strength factor does not apply.
    pub distance: bool,
}

impl PlateCheck {
    /// The share used, the case's strength factor applied to a resistance.
    pub fn usage(&self, strength: f64) -> f64 {
        let r = if self.distance {
            self.resistance
        } else {
            self.resistance * strength
        };
        // (Without a resistance only no force at all passes: a force that is
        // not a number did too before 2026-12-26.)
        if r > 0.0 {
            self.demand / r
        } else if self.demand == 0.0 && !r.is_nan() {
            0.0
        } else {
            f64::INFINITY
        }
    }
}

/// The checks of one plate part (a member's bolts in it, a weld) and what
/// they assumed or left out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Checked {
    /// The checks.
    pub checks: Vec<PlateCheck>,
    /// What was assumed or not checked, in words.
    pub notes: Vec<String>,
    /// What is not on the safe side, in words (the part's `not-safe`).
    pub not_safe: Vec<String>,
}

impl Checked {
    /// Says not on the safe side (once) that `what` is not checked: `why`
    /// not, and what to do about it (`remedy`).
    pub fn left_out(&mut self, what: &str, why: &str, remedy: &str) {
        note_once(
            &mut self.not_safe,
            format!(
                "{what} not checked ({why}) — it can govern, the usage then higher than shown; \
                 {remedy}"
            ),
        );
    }

    /// Says not on the safe side that nothing of `what` is checked because
    /// a value of it is `undefined`: not a number
    /// ([`crate::undefined`]).
    pub fn not_a_number(&mut self, what: &str, undefined: &str) {
        self.left_out(
            what,
            &format!("{undefined} is not a number"),
            "give it as a number",
        );
    }

    /// The check using most, and its usage (none: nothing checked). A
    /// distance is kept or not: it governs only when not kept (its share
    /// above 1), never as a share of a resistance.
    pub fn governing(&self, strength: f64) -> Option<(f64, &PlateCheck)> {
        let all: Vec<(f64, &PlateCheck)> =
            self.checks.iter().map(|c| (c.usage(strength), c)).collect();
        let order =
            |a: &(f64, &PlateCheck), b: &(f64, &PlateCheck)| crate::check::usage_order(a.0, b.0);
        let counted = all
            .iter()
            .filter(|(u, c)| !c.distance || u.is_nan() || *u > 1.0)
            .copied()
            .max_by(order);
        counted.or_else(|| all.iter().copied().max_by(order))
    }
}

/// A part's checks of every load case together (`checked`, with each case's
/// strength factor): per case what governs it, the one using most over the
/// cases (the first of equals), each note once.
pub fn cases_together(
    checked: &[Checked],
    strengths: impl IntoIterator<Item = f64>,
) -> GroupResult {
    let mut out = GroupResult::default();
    let mut worst: Option<f64> = None;
    for (c, strength) in checked.iter().zip(strengths) {
        for note in &c.notes {
            note_once(&mut out.notes, note.clone());
        }
        for w in &c.not_safe {
            note_once(&mut out.not_safe, w.clone());
        }
        let governing = c.governing(strength).map(|(u, c)| (u, c.what.clone()));
        if let Some((u, what)) = &governing
            && worst.is_none_or(|w| usage_order(*u, w).is_gt())
        {
            worst = Some(*u);
            out.governs = what.clone();
        }
        out.usages.push(governing);
    }
    out
}

/// What acts on a part beside its force in one load case (sizes, N and
/// N·m; the interface's `part-moments`, 2026-11-18).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Extra {
    /// A bolt group: the member's end shear in the plate's plane.
    pub shear: f64,
    /// A bolt group: the member's moment about the plate's normal at the
    /// bolts' centroid. A weld: the moment of its force about the weld's
    /// middle, bending it along its length.
    pub in_plane: f64,
    /// A bolt group: the moment bending the plate out of its plane. A
    /// weld: the moment about the seam's own line.
    pub out_of_plane: f64,
    /// A bolt group: the force square to the plate.
    pub normal: f64,
}

impl Extra {
    /// Their sizes: a moment or a shear the other way round loads the part
    /// as much (2026-12-26; before, a negative one was left out).
    pub fn sizes(&self) -> Self {
        Self {
            shear: self.shear.abs(),
            in_plane: self.in_plane.abs(),
            out_of_plane: self.out_of_plane.abs(),
            normal: self.normal.abs(),
        }
    }
}

/// The effective length factor of a gusset plate taken as a strut in
/// compression (2026-11-18; neither ASCE 10-97 nor SIA 263 gives a rule):
/// 2, the column fixed at one end and free to sway at the other — the
/// largest of the classic cases (Timoshenko & Gere, *Theory of Elastic
/// Stability*, 2nd ed., 1961, §2.1); a plate held at both ends buckles
/// over less. An assumption on the safe side.
pub const PLATE_K: f64 = 2.0;

/// A fillet or a full penetration weld.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeldKind {
    /// A fillet weld.
    Fillet,
    /// A full penetration weld.
    FullPenetration,
}

/// A weld between two plates as its check takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct WeldInput {
    /// Fillet or full penetration.
    pub kind: WeldKind,
    /// The fillet's throat a, m (none: not given — not checked).
    pub size: Option<f64>,
    /// Its length, m (given, else the seam's).
    pub length: f64,
    /// The length given (false: the seam's, one side).
    pub length_given: bool,
    /// The angle between the two plates at the seam, degrees (0 to 180).
    pub angle: f64,
    /// The lower yield strength of the two plates, Pa.
    pub fy: Option<f64>,
    /// The two plates' thicknesses, m.
    pub thickness: [f64; 2],
}

/// A member's bolt group in a plate, as the plate checks take it (SI).
#[derive(Debug, Clone, PartialEq)]
pub struct BoltGroup {
    /// How many bolts.
    pub count: u32,
    /// Their diameter, m.
    pub diameter: f64,
    /// Their hole, m (none: the code's standard hole).
    pub hole: Option<f64>,
    /// The bolts' ultimate strength, Pa (none: not given; read by ASCE
    /// 10-97's bearing, 4.4).
    pub bolt_ultimate: Option<f64>,
    /// Gauge lines: the bolts across the force (in one cross-section).
    pub lines: u32,
    /// Bolts along each line (the most on one).
    pub per_line: u32,
    /// Between bolts along a line, m (none: not known; one bolt a line:
    /// none needed).
    pub pitch: Option<f64>,
    /// Between the outer gauge lines, m (0: one line).
    pub span: f64,
    /// From the bolts farthest in the force's direction to the plate's
    /// edge in that direction, m: the member in tension (pulling away from
    /// the joint) and in compression (pushing towards it). None: the edge
    /// not reached (a bolt outside the plate, or no outline).
    pub end: [Option<f64>; 2],
    /// From the outer gauge lines to the plate's edge across the force, m
    /// (the nearer side).
    pub edge: Option<f64>,
    /// The plate's width the net section crosses, m (the bolt group's
    /// width plus the code's minimum edge distance each side, or the
    /// plate's own width there when narrower).
    pub width: f64,
    /// How that width was taken, in words.
    pub width_words: String,
}

/// Whitmore's width of a bolt group (Whitmore, R. E., 1952, *Experimental
/// investigation of stresses in gusset plates*, University of Tennessee
/// Engineering Experiment Station Bulletin No. 16): lines spread at 30°
/// from the outer bolts of the first row to the last row — the span
/// between the outer gauge lines plus 2 L tan 30°, L the bolts' length
/// along the force ((n − 1) p). None: no pitch known for several bolts a
/// line, or one row (L = 0) of one gauge line (no width).
pub fn whitmore_width(g: &BoltGroup) -> Option<f64> {
    let l = if g.per_line > 1 {
        f64::from(g.per_line - 1) * g.pitch?
    } else {
        0.0
    };
    let w = g.span + 2.0 * l * 30f64.to_radians().tan();
    (w > 0.0).then_some(w)
}

/// What a code gives of its own to the checks of a plate where a member
/// bolts onto it.
#[derive(Debug, Clone, Copy)]
pub struct PlateCode {
    /// Its name, in the words of a check: "ASCE 10-97".
    pub name: &'static str,
    /// The other lattice code's (neither gives a rule for a gusset plate's
    /// buckling).
    pub other: &'static str,
    /// The code's checks of the bolt group in the plate under the axial
    /// force (N, tension positive).
    pub bolts: fn(&BoltGroup, &PlateSteel, f64, &mut Checked),
    /// The code's column resistance of a strut of yield strength f_y (Pa)
    /// and slenderness λ, its section b × t (m): N, and its words.
    pub strut: fn(f64, f64, [f64; 2]) -> (f64, String),
}

/// The checks of a plate where a member bolts onto it: its bolt group `g`
/// in plate `s`, the member's axial force `n` at the joint (N, tension
/// positive).
pub fn bolted(code: &PlateCode, g: &BoltGroup, s: &PlateSteel, n: f64) -> Checked {
    let mut out = Checked::default();
    if g.count == 0 {
        out.notes.push("no bolts: not checked".into());
        return out;
    }
    if n < 0.0 {
        out.not_safe.push(BUCKLING_NOT_CHECKED.into());
    }
    (code.bolts)(g, s, n, &mut out);
    out
}

/// The checks of a plate where a member bolts onto it ([`bolted`]) with
/// what else acts on it (`x`: a frame member's end shear and moments at
/// its bolts) and the plate's free length in compression (`free`, m;
/// 2026-11-18): in compression the plate's buckling as a strut
/// ([`plate_buckling`]).
///
/// With a shear or moments (on the safe side, the sizes added): the
/// bolts' bearing under the force of the most loaded bolt times their
/// number, |N| + V + M k ([`moment_factor`]: the bolt group elastic about
/// its centroid), its end distance the smaller of the end and edge
/// distances (the force's direction then not along the member); every
/// other check under |N| + V + 6 M / w + 6 M_out / t (the plate's section
/// of width w, as `g.width`, bent in its plane and out of it), in tension
/// and in compression both (the moment puts one edge in each). The force
/// square to the plate and the moment bending it out of its plane pull on
/// the bolts: bolts in tension not checked, said not on the safe side.
///
/// A value that is not a number: nothing checked, said.
pub fn bolted_with(
    code: &PlateCode,
    g: &BoltGroup,
    s: &PlateSteel,
    n: f64,
    x: &Extra,
    free: Option<f64>,
) -> Checked {
    if let Some(what) = undefined::of_plate(g, s, n, x, free) {
        let mut out = Checked::default();
        out.not_a_number("the plate at these bolts", what);
        return out;
    }
    let x = x.sizes();
    let more = x.shear > 0.0 || x.in_plane > 0.0 || x.out_of_plane > 0.0 || x.normal > 0.0;
    if !more || g.count == 0 {
        let mut out = bolted(code, g, s, n);
        if n < 0.0 && g.count > 0 {
            plate_buckling(code, g, s, n, free, &mut out);
        }
        return out;
    }
    let t = s.thickness;
    let bend = |m: f64, w: f64| {
        if m > 0.0 {
            if w > 0.0 { 6.0 * m / w } else { f64::INFINITY }
        } else {
            0.0
        }
    };
    let ns = n.abs() + x.shear + bend(x.in_plane, g.width) + bend(x.out_of_plane, t);
    let k = moment_factor(g);
    // Said when it adds 1 % or more to |N| + V (as members' moments are).
    let base = n.abs() + x.shear;
    let matters = |add: f64| add > 0.0 && add >= 0.01 * base;
    // One bolt is a pin: the moment does not pass through it (its bearing
    // under |N| + V); said when the moment matters.
    let nb = base
        + if x.in_plane > 0.0 && k.is_finite() {
            x.in_plane * k
        } else {
            0.0
        };
    let words = format!(
        " with its end shear {:.1} kN and moments {:.2} kN m in the plate's plane, {:.2} kN m \
         out of it",
        x.shear / 1000.0,
        x.in_plane / 1000.0,
        x.out_of_plane / 1000.0
    );
    // Both signs when a moment bends the plate (an edge in each) by 1 %
    // or more of |N| + V.
    let signs: Vec<f64> = if matters(bend(x.in_plane, g.width) + bend(x.out_of_plane, t)) {
        vec![1.0, -1.0]
    } else if n < 0.0 {
        vec![-1.0]
    } else {
        vec![1.0]
    };
    let mut out = Checked::default();
    for sign in signs {
        let mut c = bolted(code, g, s, sign * ns);
        if sign < 0.0 {
            plate_buckling(code, g, s, sign * ns, free, &mut c);
        }
        // Bearing: the most loaded bolt's force, the nearer edge.
        let near = |e: Option<f64>| match (e, g.edge) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, None) => a,
            (None, b) => b,
        };
        let gb = BoltGroup {
            end: [near(g.end[0]), near(g.end[1])],
            ..g.clone()
        };
        let cb = bolted(code, &gb, s, sign * nb);
        c.checks.retain(|p| !p.what.starts_with("bearing"));
        c.checks.extend(
            cb.checks
                .into_iter()
                .filter(|p| p.what.starts_with("bearing")),
        );
        for p in &mut c.checks {
            if !p.distance {
                p.what.push_str(&words);
            }
        }
        for w in c.notes {
            note_once(&mut out.notes, w);
        }
        for w in c.not_safe {
            note_once(&mut out.not_safe, w);
        }
        out.checks.extend(c.checks);
    }
    out.notes.push(
        "a frame member's end shear and moments: sizes added to its axial force, on the safe \
         side (the bearing by the most loaded bolt, elastic, at the nearer of the end and edge \
         distances)"
            .into(),
    );
    if !k.is_finite() && matters(bend(x.in_plane, g.width)) {
        out.not_safe.push(format!(
            "one bolt cannot carry the member's end moment in the plate's plane ({:.2} kN m): \
             a pin there, the frame end of the analysis not what the joint does",
            x.in_plane / 1000.0
        ));
    }
    if matters(x.normal + bend(x.out_of_plane, t)) {
        out.not_safe.push(format!(
            "its force square to the plate ({:.1} kN) and the moment bending the plate out of \
             its plane ({:.2} kN m) pull on its bolts: bolts in tension not checked",
            x.normal / 1000.0,
            x.out_of_plane / 1000.0
        ));
    }
    out
}

/// How much a moment M about the plate's normal adds to the force of the
/// bolt group's most loaded bolt times their number: M k with k = n r_max
/// / Σ r² — the group elastic about its centroid, the bolts on a regular
/// grid of its gauge lines (`span` apart at the outer ones) and rows
/// (`pitch` apart), m⁻¹. A group not filling that grid: Σ r² taken as
/// r_max² alone (on the safe side); one bolt: no lever, infinite.
pub fn moment_factor(g: &BoltGroup) -> f64 {
    let lines = g.lines.max(1);
    let rows = g.per_line.max(1);
    let gauge = if lines > 1 {
        g.span / f64::from(lines - 1)
    } else {
        0.0
    };
    let pitch = g.pitch.unwrap_or(0.0);
    let mut sum = 0.0;
    let mut rmax: f64 = 0.0;
    for i in 0..lines {
        for k in 0..rows {
            let y = (f64::from(i) - f64::from(lines - 1) / 2.0) * gauge;
            let x = (f64::from(k) - f64::from(rows - 1) / 2.0) * pitch;
            sum += x * x + y * y;
            rmax = rmax.max((x * x + y * y).sqrt());
        }
    }
    if g.count != lines * rows {
        sum = rmax * rmax;
    }
    if sum <= 0.0 {
        return f64::INFINITY;
    }
    f64::from(g.count) * rmax / sum
}

/// A plate in compression as a strut (2026-11-18): neither ASCE 10-97 nor
/// SIA 263 gives a rule for a gusset plate's buckling — an assumption on
/// the safe side, said: a strut of Whitmore's width ([`whitmore_width`];
/// at most the width the plate's sections take, `g.width`), the plate's
/// thickness, over its free length `free` with K = [`PLATE_K`], by the
/// code's own column curve ([`PlateCode::strut`]; λ = K L / i, i = t /
/// √12). Without its free length or width: not checked, said not on the
/// safe side.
fn plate_buckling(
    code: &PlateCode,
    g: &BoltGroup,
    s: &PlateSteel,
    n: f64,
    free: Option<f64>,
    out: &mut Checked,
) {
    out.not_safe.retain(|x| x != BUCKLING_NOT_CHECKED);
    let t = s.thickness;
    // One bolt (one row of one line) has no Whitmore width: Whitmore's
    // spread is from a first row to a last one — not checked, said.
    let (Some(l), Some(w), Some(fy)) = (free, whitmore_width(g), s.fy) else {
        out.not_safe.push(format!(
            "plate buckling not checked ({}; neither {} nor {} gives a rule)",
            match (free, whitmore_width(g), s.fy) {
                (None, _, _) => "its free length not known",
                (_, None, _) => "no Whitmore width: one bolt, or no pitch",
                _ => "no yield strength",
            },
            code.name,
            code.other
        ));
        return;
    };
    let b = w.min(g.width);
    let i = t / 12f64.sqrt();
    let (resistance, words) = (code.strut)(fy, PLATE_K * l / i, [b, t]);
    out.checks.push(PlateCheck {
        what: format!(
            "plate buckling as a strut (an assumption, on the safe side — no rule in {} or {}): \
             Whitmore width {:.0} mm{}, t {:.0} mm, free length {:.0} mm, K {:.0}, {words}",
            code.name,
            code.other,
            mm(b),
            if b < w { " (the sections' width)" } else { "" },
            mm(t),
            mm(l),
            PLATE_K,
        ),
        demand: n.abs(),
        resistance,
        distance: false,
    });
}

/// The end distance in the force's direction.
pub fn end_of(g: &BoltGroup, n: f64) -> Option<f64> {
    g.end[if n >= 0.0 { 0 } else { 1 }]
}

/// The check of a distance `have` (m) against the code's least one
/// `least` (m): `what` it is, `clause` where the least one is from.
pub fn distance_check(what: &str, have: f64, least: f64, clause: &str) -> PlateCheck {
    PlateCheck {
        what: format!(
            "{what} {:.0} mm, ≥ {:.0} mm ({clause})",
            mm(have),
            mm(least)
        ),
        demand: least,
        resistance: have,
        distance: true,
    }
}

/// The end and edge distances of a bolt group in a plate (`end`: in the
/// force's direction, none: the plate's edge not reached; `edge`: across
/// it) against the code's `least` ones, m, of the `clauses`.
pub fn plate_distances(
    end: Option<f64>,
    edge: Option<f64>,
    least: [f64; 2],
    clauses: [&str; 2],
    out: &mut Checked,
) {
    match end {
        Some(e) => out.checks.push(distance_check(
            "end distance in the plate",
            e,
            least[0],
            clauses[0],
        )),
        None => out.left_out("end distance in the plate", NO_EDGE, GIVE_OUTLINE),
    }
    match edge {
        Some(e) => out.checks.push(distance_check(
            "edge distance in the plate",
            e,
            least[1],
            clauses[1],
        )),
        None => out.left_out("edge distance in the plate", NO_SIDE_EDGE, GIVE_OUTLINE),
    }
}

/// Adds `w` to the notes `out` when it is not among them.
pub fn note_once(out: &mut Vec<String>, w: String) {
    if !out.contains(&w) {
        out.push(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two cases (invented): the notes of both once, the case of the larger
    /// usage governs, a case without a check has none.
    #[test]
    fn the_cases_of_a_part_together() {
        let of = |demand: f64| Checked {
            checks: vec![PlateCheck {
                what: format!("bearing under {demand}"),
                demand,
                resistance: 100.0,
                distance: false,
            }],
            notes: vec!["the hole assumed".into()],
            not_safe: Vec::new(),
        };
        let none = Checked {
            not_safe: vec!["not checked".into()],
            ..Checked::default()
        };
        let r = cases_together(&[of(40.0), none, of(60.0)], [0.5, 1.0, 1.0]);
        assert_eq!(r.usages[0], Some((0.8, "bearing under 40".into())));
        assert_eq!(r.usages[1], None);
        assert_eq!(r.usages[2], Some((0.6, "bearing under 60".into())));
        assert_eq!(r.governs, "bearing under 40");
        assert_eq!(r.notes, ["the hole assumed"]);
        assert_eq!(r.not_safe, ["not checked"]);
    }
}
