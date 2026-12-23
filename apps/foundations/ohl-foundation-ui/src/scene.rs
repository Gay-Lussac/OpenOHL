// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the 3D view draws of a foundation: its bodies, the surface of the
//! ground and the water in it, the steel inside it, and the forces of one load
//! case on it.

use ohl_foundation_link::steel::SteelInside;
use ohl_foundation_model::bodies::{Body, Part, Shape};
use ohl_foundation_model::ground::Plane;
use ohl_foundation_model::inside::{Solid, What};
use ohl_foundation_model::loads::FootLoad;
use ohl_render::Scene;

use crate::lie::Lie;

const CONCRETE: [u8; 4] = [178, 172, 160, 255];
const BEAM: [u8; 4] = [160, 154, 146, 255];
const POLE: [u8; 4] = [150, 120, 85, 255];
/// (Seen through: the pole stands in it.)
const FILL: [u8; 4] = [178, 172, 160, 110];
const LOOSE: [u8; 4] = [150, 135, 100, 90];
const PILE: [u8; 4] = [110, 130, 150, 255];
/// The place of the row clicked.
const PICKED: [u8; 4] = [255, 215, 80, 255];
const SURFACE: [u8; 4] = [165, 130, 85, 255];
/// The underside of a layer.
const LAYER: [u8; 4] = [165, 130, 85, 150];
const BOREHOLE: [u8; 4] = [205, 95, 40, 255];
/// Boreholes are drawn up to so many times as far as the ground round the
/// foundation.
const NEAR: f64 = 3.0;
const WATER: [u8; 4] = [80, 150, 235, 255];
const FORCE: [u8; 4] = [255, 120, 90, 255];

/// Bars, links and rings; steel that is no bar; grout.
pub(crate) const BAR: [u8; 4] = [225, 120, 45, 255];
pub(crate) const LINK: [u8; 4] = [240, 185, 60, 255];
pub(crate) const STEEL: [u8; 4] = [70, 125, 190, 255];
pub(crate) const GROUT: [u8; 4] = [200, 200, 205, 130];
/// What runs into something else.
pub(crate) const CLASH: [u8; 4] = [235, 30, 60, 255];
/// What governs the row clicked of how the leg is held.
pub(crate) const GOVERNS: [u8; 4] = [255, 70, 225, 255];
/// How much of the concrete is left to see with the steel in it shown.
const SEEN_THROUGH: u8 = 55;

/// The largest force is drawn this long, m.
const LONGEST: f64 = 3.0;

/// How round a round body is drawn.
const SIDES: usize = 20;

/// What to draw.
pub(crate) struct Drawn<'a> {
    pub bodies: &'a [Body],
    pub feet: &'a [[f64; 3]],
    /// How the ground lies.
    pub lie: &'a Lie<'a>,
    /// The feet of the row clicked.
    pub picked: &'a [usize],
    /// The loads drawn, per foot.
    pub loads: &'a [FootLoad],
    /// The steel inside, the concrete seen through (none: not shown).
    pub inside: Option<&'a SteelInside>,
    /// The pieces of it that govern the row clicked.
    pub governs: &'a [Marked],
}

/// A piece of steel: under which foot (none: of a beam), what, its number.
pub(crate) type Marked = (Option<usize>, What, usize);

/// The colour of `what`, of one that `governs` and of one that `clashes`.
pub(crate) fn steel_colour(what: What, governs: bool, clashes: bool) -> [u8; 4] {
    match what {
        _ if governs => GOVERNS,
        _ if clashes => CLASH,
        What::Grout => GROUT,
        What::Link | What::BeamLink | What::Ring => LINK,
        w if w.is_bar() => BAR,
        _ => STEEL,
    }
}

/// A solid of flat faces: its convex pieces, the edges those of its outlines.
fn prism(
    s: &mut Scene,
    convex: &[Vec<[f64; 3]>],
    outlines: &[Vec<[f64; 3]>],
    through: [f64; 3],
    c: [u8; 4],
    line: f32,
) {
    let Some(along) = unit(through) else { return };
    let over = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + through[i]);
    for ring in convex {
        let Some((first, rest)) = ring.split_first() else {
            continue;
        };
        for w in rest.windows(2) {
            s.triangle([*first, w[0], w[1]], [lit(c, along.map(|v| -v)); 3]);
            s.triangle([over(*first), over(w[0]), over(w[1])], [lit(c, along); 3]);
        }
    }
    // (What is marked is small among the bars: its edges bright and wide.)
    let edge = if line > 1.0 { c } else { lit(c, [0.0; 3]) };
    for ring in outlines {
        for (k, a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let side = [0, 1, 2].map(|i| b[i] - a[i]);
            let normal = unit(cross(side, along)).unwrap_or(along);
            quad(s, [*a, b, over(b), over(*a)], normal, c);
            s.polyline(&[*a, b], edge, line);
            s.polyline(&[over(*a), over(b)], edge, line);
            s.polyline(&[*a, over(*a)], edge, line);
        }
    }
}

/// The steel `f` inside, what clashes in a colour of its own.
fn steel(s: &mut Scene, f: &SteelInside, governs: &[Marked]) {
    for b in &f.inside.bars {
        let clashes = f.clashes(b.foot, b.what, b.nr);
        let governs = governs.contains(&(b.foot, b.what, b.nr));
        // (Lines: a bar is thin, and there are hundreds.)
        let wide = match (governs, clashes) {
            (true, _) => 5.0,
            (_, true) => 3.0,
            _ => 1.5,
        };
        s.polyline(&b.line, steel_colour(b.what, governs, clashes), wide);
    }
    for p in &f.inside.pieces {
        let governs = governs.contains(&(Some(p.foot), p.what, p.nr));
        let c = steel_colour(p.what, governs, f.clashes(Some(p.foot), p.what, p.nr));
        match &p.shape {
            Solid::Prism {
                outlines,
                convex,
                through,
            } => prism(
                s,
                convex,
                outlines,
                *through,
                c,
                if governs { 4.0 } else { 1.0 },
            ),
            Solid::Rod { from, to, diameter } => round(s, *from, *to, *diameter, c),
        }
    }
}

fn colour(part: Part) -> [u8; 4] {
    match part {
        Part::Block | Part::Pad | Part::Slab | Part::Chimney => CONCRETE,
        Part::Beam => BEAM,
        Part::Pole => POLE,
        Part::Fill(true) => FILL,
        Part::Fill(false) => LOOSE,
        Part::Pile => PILE,
    }
}

/// A face lit from above, in front on the right.
fn lit([r, g, b, a]: [u8; 4], normal: [f64; 3]) -> [u8; 4] {
    const LIGHT: [f64; 3] = [0.43, -0.59, 0.68];
    let k = 0.55 + 0.45 * (0..3).map(|i| normal[i] * LIGHT[i]).sum::<f64>().max(0.0);
    let c = |v: u8| (f64::from(v) * k) as u8;
    [c(r), c(g), c(b), a]
}

fn quad(s: &mut Scene, p: [[f64; 3]; 4], normal: [f64; 3], colour: [u8; 4]) {
    let c = lit(colour, normal);
    s.triangle([p[0], p[1], p[2]], [c; 3]);
    s.triangle([p[0], p[2], p[3]], [c; 3]);
}

fn boxed(s: &mut Scene, min: [f64; 3], max: [f64; 3], colour: [u8; 4]) {
    let at = |k: [usize; 3]| [0, 1, 2].map(|i| if k[i] == 0 { min[i] } else { max[i] });
    for i in 0..3 {
        let (u, v) = ((i + 1) % 3, (i + 2) % 3);
        for side in [0, 1] {
            let corner = |a: usize, b: usize| {
                let mut k = [0; 3];
                (k[i], k[u], k[v]) = (side, a, b);
                at(k)
            };
            let mut normal = [0.0; 3];
            normal[i] = if side == 0 { -1.0 } else { 1.0 };
            let face = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
            quad(s, face, normal, colour);
        }
    }
    // Its edges, so that bodies of one colour stand apart.
    let edge = lit(colour, [0.0; 3]);
    for i in 0..3 {
        let (u, v) = ((i + 1) % 3, (i + 2) % 3);
        for (a, b) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let end = |e: usize| {
                let mut k = [0; 3];
                (k[i], k[u], k[v]) = (e, a, b);
                at(k)
            };
            s.polyline(&[end(0), end(1)], edge, 1.2);
        }
    }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    (n > 1e-12).then(|| v.map(|x| x / n))
}

/// Two directions across `along`.
fn across(along: [f64; 3]) -> [[f64; 3]; 2] {
    let off = if along[2].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = unit(cross(along, off)).unwrap_or([1.0, 0.0, 0.0]);
    [u, cross(along, u)]
}

fn round(s: &mut Scene, from: [f64; 3], to: [f64; 3], diameter: f64, colour: [u8; 4]) {
    let Some(along) = unit([0, 1, 2].map(|i| to[i] - from[i])) else {
        return;
    };
    let [u, v] = across(along);
    let out = |k: usize| {
        let (sin, cos) = (k as f64 / SIDES as f64 * std::f64::consts::TAU).sin_cos();
        [0, 1, 2].map(|i| cos * u[i] + sin * v[i])
    };
    let on = |end: [f64; 3], n: [f64; 3]| [0, 1, 2].map(|i| end[i] + diameter / 2.0 * n[i]);
    for k in 0..SIDES {
        let (a, b, middle) = (out(k), out(k + 1), out(k));
        let side = [on(from, a), on(from, b), on(to, b), on(to, a)];
        quad(s, side, middle, colour);
        for (end, normal) in [(from, along.map(|x| -x)), (to, along)] {
            s.triangle([end, on(end, a), on(end, b)], [lit(colour, normal); 3]);
        }
    }
    let edge = lit(colour, [0.0; 3]);
    for end in [from, to] {
        let ring: Vec<_> = (0..=SIDES).map(|k| on(end, out(k))).collect();
        s.polyline(&ring, edge, 1.2);
    }
}

/// An arrow for `v` at `p`: one that pushes down or level ends there, one
/// that pulls up starts there, so that it stands clear of the foundation.
fn arrow(s: &mut Scene, p: [f64; 3], v: [f64; 3]) {
    let Some(d) = unit(v) else {
        return;
    };
    let (tail, tip) = if v[2] > 0.0 {
        (p, [0, 1, 2].map(|i| p[i] + v[i]))
    } else {
        ([0, 1, 2].map(|i| p[i] - v[i]), p)
    };
    s.polyline(&[tail, tip], FORCE, 3.0);
    let long = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let head = (0.2 * long).min(0.3);
    for side in across(d) {
        for sign in [-1.0, 1.0] {
            let back = [0, 1, 2].map(|i| tip[i] - head * d[i] + sign * 0.4 * head * side[i]);
            s.polyline(&[tip, back], FORCE, 3.0);
        }
    }
}

/// The rectangle round every body and foot in plan, `more` m wider.
fn round_all(d: &Drawn, more: f64) -> Option<[[f64; 2]; 5]> {
    let mut points: Vec<[f64; 3]> = d.feet.to_vec();
    for b in d.bodies {
        match b.shape {
            Shape::Box { min, max } => points.extend([min, max]),
            Shape::Round { from, to, .. } => points.extend([from, to]),
        }
    }
    let of = |i: usize, f: fn(f64, f64) -> f64| (points.iter().map(|p| p[i])).reduce(f);
    let (x0, x1) = (of(0, f64::min)? - more, of(0, f64::max)? + more);
    let (y0, y1) = (of(1, f64::min)? - more, of(1, f64::max)? + more);
    Some([[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]])
}

/// The surface, the water and the undersides of the layers round the
/// foundation, down to twice its depth; an underside only where its layer is.
fn ground(s: &mut Scene, d: &Drawn) {
    /// Parts of an edge: an underside can end on it.
    const PARTS: usize = 24;
    let Some(round) = round_all(d, 1.0) else {
        return;
    };
    let mut edges = Vec::with_capacity(4 * PARTS + 1);
    for w in round.windows(2) {
        #[allow(clippy::cast_precision_loss)]
        edges.extend((0..PARTS).map(|k| {
            let t = k as f64 / PARTS as f64;
            [0, 1].map(|i| w[0][i] + t * (w[1][i] - w[0][i]))
        }));
    }
    edges.push(round[0]);
    let plane = |p: Plane| -> Option<Vec<[f64; 3]>> {
        (round.iter())
            .map(|[x, y]| Some([*x, *y, d.lie.height_of(p, [*x, *y])?]))
            .collect()
    };
    for (p, colour) in [(Plane::Water, WATER), (Plane::Surface, SURFACE)] {
        if let Some(line) = plane(p) {
            s.polyline(&line, colour, 2.0);
        }
    }
    let base = |b: &Body| match b.shape {
        Shape::Box { min, .. } => min[2],
        Shape::Round { from, to, .. } => from[2].min(to[2]),
    };
    let deepest = d.bodies.iter().map(base).fold(f64::INFINITY, f64::min);
    let columns: Vec<_> = (edges.iter())
        .filter_map(|at| Some((*at, d.lie.surface(*at), d.lie.under(*at)?)))
        .collect();
    let count = (columns.iter().map(|c| c.2.layers.len()).max()).unwrap_or(0);
    for k in 0..count {
        let mut line = Vec::new();
        for ([x, y], surface, g) in &columns {
            let to = |k: usize| g.layers.get(k)?.to.map(|t| t.si());
            let above = k.checked_sub(1).map_or(Some(0.0), to).unwrap_or(0.0);
            let there =
                to(k).filter(|t| *t > above + 1e-9 && surface - t > 2.0 * deepest - surface);
            if let Some(t) = there {
                line.push([*x, *y, surface - t]);
            } else {
                s.polyline(&std::mem::take(&mut line), LAYER, 1.2);
            }
        }
        s.polyline(&line, LAYER, 1.2);
    }
    // The boreholes near by, each a line down to its end with a cross at
    // every underside.
    let half = (round.iter()).fold(0.0_f64, |m, [x, y]| m.max(x.hypot(*y)));
    for (at, b) in d.lie.boreholes() {
        if at[0].hypot(at[1]) > NEAR * half {
            continue;
        }
        let surface = d.lie.surface(at);
        let ends: Vec<f64> = b.layers.iter().map(|l| surface - l.to.si()).collect();
        let down = |z: f64| [at[0], at[1], z];
        if let Some(end) = ends.last() {
            s.polyline(&[down(surface), down(*end)], BOREHOLE, 2.5);
        }
        for z in ends {
            for (x, y) in [(0.15, 0.0), (0.0, 0.15)] {
                let ends = [[at[0] - x, at[1] - y, z], [at[0] + x, at[1] + y, z]];
                s.polyline(&ends, BOREHOLE, 2.0);
            }
        }
    }
}

/// The scene.
pub(crate) fn scene(d: &Drawn) -> Scene {
    let mut s = Scene::new([0.0; 3]);
    for b in d.bodies {
        let picked = b.foot.is_some_and(|k| d.picked.contains(&k))
            || (b.foot.is_none() && !d.feet.is_empty() && d.picked.len() == d.feet.len());
        let c = match (picked, b.part) {
            (true, Part::Fill(_)) => [PICKED[0], PICKED[1], PICKED[2], 110],
            (true, _) => PICKED,
            (false, p) => colour(p),
        };
        let mut c = c;
        if d.inside.is_some() && b.part != Part::Pole {
            c[3] = c[3].min(SEEN_THROUGH);
        }
        match b.shape {
            Shape::Box { min, max } => boxed(&mut s, min, max, c),
            Shape::Round { from, to, diameter } => round(&mut s, from, to, diameter, c),
        }
    }
    if let Some(f) = d.inside {
        steel(&mut s, f, d.governs);
    }
    if !d.feet.is_empty() && !d.bodies.is_empty() {
        ground(&mut s, d);
    }
    let size = |f: &FootLoad| f.force.iter().map(|v| v * v).sum::<f64>().sqrt();
    let largest = d.loads.iter().map(size).fold(0.0, f64::max);
    if largest > 0.0 {
        for (p, f) in d.feet.iter().zip(d.loads) {
            arrow(&mut s, *p, f.force.map(|v| v / largest * LONGEST));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_and_a_pile_stay_within_their_measures() {
        let mut s = Scene::new([0.0; 3]);
        boxed(&mut s, [-1.0, -2.0, -3.0], [1.0, 2.0, 0.0], CONCRETE);
        let b = s.bounds().unwrap();
        assert_eq!((b.min, b.max), ([-1.0, -2.0, -3.0], [1.0, 2.0, 0.0]));
        assert_eq!(s.counts(), (12, 0, 12));
        let mut s = Scene::new([0.0; 3]);
        round(&mut s, [0.0, 0.0, -1.0], [0.0, 0.0, -5.0], 0.4, PILE);
        let b = s.bounds().unwrap();
        assert!((b.max[0] - 0.2).abs() < 1e-12 && (b.min[2] + 5.0).abs() < 1e-12);
    }

    /// A push ends on the foot, a pull starts there; the largest is 3 m.
    #[test]
    fn arrows_stand_above_the_foundation() {
        let feet = [[0.0; 3], [4.0, 0.0, 0.0]];
        let load = |z| FootLoad {
            force: [0.0, 0.0, z],
            moment: [0.0; 3],
        };
        let s = scene(&Drawn {
            bodies: &[],
            feet: &feet,
            lie: &Lie::new(None, None, &feet, 0),
            picked: &[],
            loads: &[load(-200.0), load(100.0)],
            inside: None,
            governs: &[],
        });
        let b = s.bounds().unwrap();
        assert!((b.max[2] - 3.0).abs() < 1e-12, "{:?}", b.max);
        assert!(b.min[2] >= 0.0, "{:?}", b.min);
    }
}
