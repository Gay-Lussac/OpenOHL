// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A structure drawn in 3D, in its own axes: the ground at its feet with a
//! compass, its members, joints, strings and points
//! ([`ohl_structure_edit::Geometry`]) and, where they are handed over, the
//! steel of its members, plates and bolts. OHL-Structure draws it to edit
//! it, OHL-Foundations to look at: one drawing for both. No window, no
//! mouse and no calculation here.

use eframe::egui;
use ohl_render::Scene;
use ohl_structure_edit::{Geometry, Handle, compass_radius};

/// Steel that does not fit at a joint as given.
pub const MISFIT: [u8; 4] = [215, 60, 50, 255];
/// A splice's cover.
pub const COVER: [u8; 4] = [80, 165, 110, 255];

/// A member with a cross-section, a joint.
pub const STEEL: [u8; 4] = [215, 215, 220, 255];
const BARE: [u8; 4] = [200, 170, 110, 255];
const STICK: [u8; 4] = [150, 150, 160, 255];
const STRING: [u8; 4] = [120, 180, 255, 255];
/// An attachment point.
pub const POINT: [u8; 4] = [255, 150, 60, 255];
/// A wire point.
pub const WIRE: [u8; 4] = [90, 200, 255, 255];
/// What is picked.
pub const PICKED: [u8; 4] = [255, 235, 60, 255];
/// A support joint.
pub const SUPPORT: [u8; 4] = [110, 220, 120, 255];
/// What a generator would build (before Apply).
const PREVIEW: [u8; 4] = [80, 230, 200, 255];
/// The pole's outline.
const POLE: [u8; 4] = [190, 190, 120, 255];
/// The members of the extension shown.
const EXTENSION: [u8; 4] = [170, 140, 230, 255];
/// An attach joint's ring.
pub const ATTACH: [u8; 4] = [255, 170, 40, 255];
/// A rigid link: from a joint to an attachment point at an offset.
pub const RIGID: [u8; 4] = [230, 80, 220, 255];

/// The equipment fixed to it: its box.
pub const EQUIPMENT: [u8; 4] = [95, 175, 165, 255];

/// The equipment of `g`: each piece a box in the structure's axes, with its
/// edges, and a rod to what it is fixed to where that is not in its middle;
/// one without a size its edges alone.
fn draw_equipment(s: &mut Scene, g: &Geometry) {
    for e in &g.equipment {
        let c = e.corners();
        // Corner n: bit k says which end along axis k.
        let at = |n: usize| [0, 1, 2].map(|k| c[(n >> k) & 1][k]);
        let edge = shade(EQUIPMENT, if e.size.is_some() { 0.5 } else { 1.0 });
        for n in 0..8 {
            for k in 0..3 {
                if (n >> k) & 1 == 0 {
                    s.polyline(&[at(n), at(n | 1 << k)], edge, 1.5);
                }
            }
        }
        if e.size.is_some() {
            for k in 0..3 {
                let (u, v) = (1 << ((k + 1) % 3), 1 << ((k + 2) % 3));
                let light = shade(EQUIPMENT, [0.8, 0.65, 1.0][k]);
                for n in [0, 1 << k] {
                    let q = [at(n), at(n | u), at(n | u | v), at(n | v)];
                    s.triangle([q[0], q[1], q[2]], [light; 3]);
                    s.triangle([q[0], q[2], q[3]], [light; 3]);
                }
            }
        }
        if let Some(from) = e.held_at {
            s.polyline(&[from, e.at], EQUIPMENT, 3.0);
        }
    }
}

/// The scene: the ground at the feet (a 1 m grid), the axes, the compass,
/// the sticks, members, strings, joints, points and wire points, and a
/// generator's preview.
#[allow(clippy::too_many_arguments)]
pub fn scene(
    g: &Geometry,
    foot: f64,
    selected: &[Handle],
    ahead: f64,
    preview: &[[[f64; 3]; 2]],
    volumes: &[ohl_structure_link::VolumeMesh],
    members: &Members<'_>,
    joint_colors: &[(String, [u8; 4])],
) -> (Scene, Levels) {
    let mut s = Scene::new([0.0; 3]);
    let mut levels = Levels {
        near: Scene::new([0.0; 3]),
        far: Scene::new([0.0; 3]),
        size: 0.0,
    };
    let mut sizes: Vec<f64> = Vec::new();
    let extent = g
        .all()
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(5.0_f64, f64::max)
        .ceil()
        + 2.0;
    let n = extent as i64;
    for k in -n..=n {
        let v = k as f64;
        let c = if k % 5 == 0 {
            [70, 74, 82, 255]
        } else {
            [45, 48, 54, 255]
        };
        s.polyline(&[[v, -extent, foot], [v, extent, foot]], c, 1.0);
        s.polyline(&[[-extent, v, foot], [extent, v, foot]], c, 1.0);
    }
    s.polyline(&[[0.0; 3], [3.0, 0.0, 0.0]], [230, 80, 70, 255], 2.5);
    s.polyline(&[[0.0; 3], [0.0, 3.0, 0.0]], [90, 200, 90, 255], 2.5);
    s.polyline(&[[0.0; 3], [0.0, 0.0, 3.0]], [90, 140, 240, 255], 2.5);
    draw_compass(&mut s, compass_radius(g), ahead, foot);
    for l in &g.sticks {
        s.polyline(l, STICK, 1.5);
    }
    for l in &g.pole {
        s.polyline(l, POLE, 1.3);
    }
    let picked = |h: Handle| selected.contains(&h);
    let solids = members.by_member();
    let usage: std::collections::HashMap<&str, [u8; 4]> = members
        .usage
        .iter()
        .map(|(m, c)| (m.as_str(), *c))
        .collect();
    for (id, a, b, section) in &g.members {
        let c = if picked(Handle::Member(id.clone())) {
            PICKED
        } else if let Some(u) = usage.get(id.as_str()) {
            *u
        } else if g.extension.contains(id) {
            EXTENSION
        } else if *section {
            STEEL
        } else {
            BARE
        };
        let fitting = solids.get(id.as_str()).filter(|m| fits(m, *a, *b));
        // The solid's steel: the close-up's colour unless picked or
        // coloured; red where it does not fit as given.
        let c = match fitting {
            Some(m) if c == STEEL && m.misfit => MISFIT,
            Some(_) if c == STEEL => SOLID_STEEL,
            _ => c,
        };
        match fitting {
            // Its steel as placed; near, its edges and its work line thin
            // through it; far, its work line as a stick.
            Some(m) => {
                solid(&mut s, &mut levels.near, m, c);
                levels.near.polyline(&[*a, *b], shade(c, 0.55), 1.0);
                levels.far.polyline(&[*a, *b], c, 1.8);
                sizes.push(m.size());
            }
            None => s.polyline(&[*a, *b], c, 1.8),
        }
    }
    // The plates and covers, drawn near with the members' solids (a
    // plate is thinner than the profiles it joins).
    for p in members.plates {
        let c = if p.misfit {
            MISFIT
        } else if p.cover {
            COVER
        } else {
            PLATE
        };
        plate_solid(&mut levels.near, p, c);
    }
    for (_, a, b) in &g.strings {
        s.polyline(&[*a, *b], STRING, 2.5);
    }
    // Post insulators over their strings: thick, their base marked.
    for (line, width) in post_lines(g) {
        s.polyline(&line, STRING, width);
    }
    // The volumes on the strings, filled, in the line's colours.
    for m in volumes {
        let c = match m.state {
            ohl_structures::ElectricalState::Grounded => [150, 150, 155, 255],
            ohl_structures::ElectricalState::Electrified => [240, 150, 60, 255],
            ohl_structures::ElectricalState::Insulated => [225, 220, 180, 255],
        };
        for t in &m.triangles {
            s.triangle(*t, [c; 3]);
        }
    }
    draw_equipment(&mut s, g);
    // The rigid links: solid rods from the joint to the point.
    for l in &g.links {
        let c = if picked(Handle::Point(l.label.clone())) {
            PICKED
        } else {
            RIGID
        };
        s.polyline(&[l.from, l.to], c, 4.0);
    }
    for l in preview {
        s.polyline(l, PREVIEW, 2.2);
    }
    for (id, p, support) in &g.joints {
        let by_details = joint_colors.iter().find(|(j, _)| j == id).map(|(_, c)| *c);
        let (c, size) = match (picked(Handle::Joint(id.clone())), support) {
            (true, _) => (PICKED, 11.0),
            // Coloured by how complete their details are, larger.
            _ if by_details.is_some() => (by_details.expect("matched"), 9.0),
            _ if g.attach.contains(id) => (ATTACH, 8.0),
            (false, true) => (SUPPORT, 9.0),
            (false, false) => (STEEL, 6.0),
        };
        s.point(*p, c, size);
    }
    for (l, p) in &g.points {
        let c = if picked(Handle::Point(l.clone())) {
            PICKED
        } else {
            POINT
        };
        s.point(*p, c, 10.0);
    }
    for (l, p, _) in &g.wires {
        let c = if picked(Handle::Wire(l.clone())) {
            PICKED
        } else {
            WIRE
        };
        s.point(*p, c, 10.0);
    }
    // The typical profile: the median of the solids' sizes.
    sizes.sort_by(f64::total_cmp);
    levels.size = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
    (s, levels)
}

/// The width of a post insulator's line, points (a string's: 2.5).
pub const POST_WIDTH: f32 = 5.0;

/// The lines drawing the post insulators of `g` (2026-11-15), each with
/// its width, in the strings' colour: the post from its base to its wire
/// point, thick ([`POST_WIDTH`]); at its base a **fixed** post's base plate
/// (a square across its axis) or a **hinged** post's hinge (a circle about
/// its base, in a plane through its axis — its brace is the other string
/// to its wire point, drawn as a string); where a direction in plan is
/// given, its clamp's exit direction from its top (thin). Sized by the
/// post's length.
pub fn post_lines(g: &Geometry) -> Vec<(Vec<[f64; 3]>, f32)> {
    let mut out = Vec::new();
    for p in &g.posts {
        let l = p.length();
        if l < 1e-6 {
            continue;
        }
        let axis = [0, 1, 2].map(|k| (p.top[k] - p.base[k]) / l);
        // Two directions across the axis: a level one where it can be.
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let unit = |v: [f64; 3]| {
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            v.map(|x| x / n)
        };
        let level = cross(axis, [0.0, 0.0, 1.0]);
        let u = if (level[0] * level[0] + level[1] * level[1]).sqrt() > 1e-6 {
            unit(level)
        } else {
            [1.0, 0.0, 0.0]
        };
        let v = unit(cross(axis, u));
        let r = (0.12 * l).max(0.05);
        let at = |a: f64, b: f64, c: [f64; 3], d: [f64; 3]| {
            [0, 1, 2].map(|k| p.base[k] + a * c[k] + b * d[k])
        };
        out.push((vec![p.base, p.top], POST_WIDTH));
        if p.hinged {
            // The hinge: a circle about the base in the plane of the axis.
            let ring = (0..=24)
                .map(|k| {
                    let t = std::f64::consts::TAU * f64::from(k) / 24.0;
                    at(r * t.cos(), r * t.sin(), u, axis)
                })
                .collect();
            out.push((ring, 2.0));
        } else {
            // The base plate: a square across the axis.
            let plate = [
                (1.0, 1.0),
                (-1.0, 1.0),
                (-1.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
            ]
            .iter()
            .map(|&(a, b)| at(r * a, r * b, u, v))
            .collect();
            out.push((plate, 2.0));
        }
        if let Some(e) = p.exit {
            let tip = [0, 1, 2].map(|k| p.top[k] + 0.35 * l * e[k]);
            out.push((vec![p.top, tip], 1.5));
        }
    }
    out
}

/// The solids' levels of detail ([`scene`]): what is drawn near (their
/// edges, thin work lines), what far (their work lines as sticks), and
/// the typical profile's size, m.
pub struct Levels {
    /// Drawn near.
    pub near: Scene,
    /// Drawn far.
    pub far: Scene,
    /// The typical profile's size, m.
    pub size: f64,
}

/// A profile this many pixels wide or more: the solids drawn with their
/// edges (else their work lines as sticks over them).
pub const NEAR_PIXELS: f64 = 4.0;

/// The members' steel for the scene: the solids and the colours by
/// usage.
pub struct Members<'a> {
    /// The solids ([`ohl_structure_link::member_solids`]).
    pub solids: &'a [ohl_structure_link::MemberSolid],
    /// The plates and covers ([`ohl_structure_link::plate_solids`]).
    pub plates: &'a [ohl_structure_link::PlateSolid],
    /// The colours by usage (empty: none).
    pub usage: &'a [(String, [u8; 4])],
}

impl Members<'_> {
    fn by_member(&self) -> std::collections::HashMap<&str, &ohl_structure_link::MemberSolid> {
        self.solids.iter().map(|m| (m.member.as_str(), m)).collect()
    }
}

/// The solid `m` still fits the member drawn from `a` to `b`: its work
/// points where the member's ends are (within 1 mm; else the file has
/// moved them since, an extension is shown, or a leg is lowered by a leg
/// extension chosen in the line).
pub fn fits(m: &ohl_structure_link::MemberSolid, a: [f64; 3], b: [f64; 3]) -> bool {
    let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|k| (p[k] - q[k]).abs() <= 1e-3);
    near(m.work[0], a) && near(m.work[1], b)
}

/// The lights on the solids, structure axes, and their shares: the main
/// one from above, front right; a fill from behind left.
const LIGHTS: [([f64; 3], f64); 2] = [([0.40, -0.55, 0.73], 0.42), ([-0.65, 0.55, 0.15], 0.18)];

/// A solid's steel (its colour as the close-up's, when not picked or
/// coloured by usage).
const SOLID_STEEL: [u8; 4] = [170, 182, 200, 255];

/// A bolt this many pixels wide or more: the bolts drawn.
pub const BOLT_PIXELS: f64 = 3.0;

/// The bolts' scene, shaded as the solids, and the typical bolt's
/// diameter (the median), m.
pub fn bolt_scene(bolts: &[ohl_structure_link::BoltSolid]) -> (Scene, f64) {
    let mut s = Scene::new([0.0; 3]);
    for b in bolts {
        let c = if b.clash {
            MISFIT
        } else if b.assumed {
            BOLT_ASSUMED
        } else {
            BOLT
        };
        for f in &b.faces {
            let mut k = 0.48;
            for (l, share) in LIGHTS {
                let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
                let lit: f64 = (0..3).map(|i| f.normal[i] * l[i] / n).sum();
                k += share * lit.max(0.0) * 1.25;
            }
            let col = shade(c, k.min(1.0));
            for (t, _) in &f.triangles {
                s.triangle(*t, [col; 3]);
            }
        }
    }
    let mut d: Vec<f64> = bolts.iter().map(|b| b.diameter).collect();
    d.sort_by(f64::total_cmp);
    (s, d.get(d.len() / 2).copied().unwrap_or(0.0))
}

/// A bolt (the close-up's grey).
const BOLT: [u8; 4] = [200, 202, 196, 255];

/// A bolt of a layout partly assumed (the close-up's orange).
const BOLT_ASSUMED: [u8; 4] = [235, 170, 60, 255];

/// A gusset plate's solid (the close-up's blue).
const PLATE: [u8; 4] = [70, 140, 210, 255];

/// The plate or cover `p` in the scene `s`: its faces shaded by the
/// lights from `c`, the outlines of its two faces as its edges.
fn plate_solid(s: &mut Scene, p: &ohl_structure_link::PlateSolid, c: [u8; 4]) {
    for f in &p.faces {
        let mut k = 0.48;
        for (l, share) in LIGHTS {
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            let lit: f64 = (0..3).map(|i| f.normal[i] * l[i] / n).sum();
            k += share * lit.max(0.0) * 1.25;
        }
        let col = shade(c, k.min(1.0));
        for (t, _) in &f.triangles {
            s.triangle(*t, [col; 3]);
        }
    }
    for ring in &p.ends {
        if let Some(first) = ring.first() {
            let mut l = ring.clone();
            l.push(*first);
            s.polyline(&l, shade(c, 0.3), 1.0);
        }
    }
}

/// `c` darkened to `k` of it.
fn shade(c: [u8; 4], k: f64) -> [u8; 4] {
    let f = |v: u8| (f64::from(v) * k).round().clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

/// The solid `m` in the scene, its faces shaded by the lights from `c`,
/// its edges drawn as the close-up draws them: the ends' outlines and
/// the corners along it (not between the flat sides of a round tube).
fn solid(s: &mut Scene, edges: &mut Scene, m: &ohl_structure_link::MemberSolid, c: [u8; 4]) {
    for f in &m.faces {
        let mut k = 0.48;
        for (l, share) in LIGHTS {
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            let lit: f64 = (0..3).map(|i| f.normal[i] * l[i] / n).sum();
            k += share * lit.max(0.0) * 1.25;
        }
        let col = shade(c, k.min(1.0));
        for (t, _) in &f.triangles {
            s.triangle(*t, [col; 3]);
        }
    }
    let edge = shade(c, 0.3);
    // Each piece of its steel (a built-up section's parts, else its one
    // outline).
    for [near, far] in m.rings() {
        let n = near.len();
        if n < 3 || far.len() != n {
            continue;
        }
        // Its ends' outlines (none where it runs on into the next member
        // as one part: no seam there).
        for (ring, on) in [(near, m.runs_on[0]), (far, m.runs_on[1])] {
            if on {
                continue;
            }
            let mut l = ring.to_vec();
            l.push(ring[0]);
            edges.polyline(&l, edge, 1.0);
        }
        for i in 0..n {
            let (a, b, c2) = (near[(i + n - 1) % n], near[i], near[(i + 1) % n]);
            let u = [0, 1, 2].map(|k| b[k] - a[k]);
            let v = [0, 1, 2].map(|k| c2[k] - b[k]);
            let (lu, lv) = (
                (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt(),
                (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(),
            );
            if lu < 1e-12 || lv < 1e-12 {
                continue;
            }
            let cos = (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]) / (lu * lv);
            // A corner of 30° or more.
            if cos < 0.866 {
                edges.polyline(&[near[i], far[i]], edge, 1.0);
            }
        }
    }
}

/// Where a plan angle as counted (clockwise, `ahead` meaning +y) points.
pub fn compass_direction(angle: f64, ahead: f64) -> [f64; 2] {
    let phi = (angle - ahead).to_radians();
    [phi.sin(), phi.cos()]
}

/// The compass on the ground (radius `r`, at height `z`): a ring with
/// ticks every 15°, ahead (green) and right (red) from the centre.
fn draw_compass(s: &mut Scene, r: f64, ahead: f64, z: f64) {
    let ring: Vec<[f64; 3]> = (0..=72)
        .map(|k| {
            let t = f64::from(k) * std::f64::consts::TAU / 72.0;
            [r * t.cos(), r * t.sin(), z]
        })
        .collect();
    s.polyline(&ring, [110, 115, 125, 255], 1.5);
    for k in 0..24 {
        let d = compass_direction(f64::from(k) * 15.0, ahead);
        let inner = if k % 6 == 0 {
            0.82
        } else if k % 2 == 0 {
            0.9
        } else {
            0.95
        };
        s.polyline(
            &[
                [d[0] * r * inner, d[1] * r * inner, z],
                [d[0] * r, d[1] * r, z],
            ],
            [150, 155, 165, 255],
            1.5,
        );
    }
    s.polyline(
        &[[0.0, 0.0, z], [0.0, r * 0.75, z]],
        [90, 200, 90, 255],
        3.0,
    );
    s.polyline(
        &[[0.0, 0.0, z], [r * 0.75, 0.0, z]],
        [230, 80, 70, 255],
        3.0,
    );
}

/// The compass's angles written round it, on the ground at `foot`.
pub fn compass_labels(
    painter: &egui::Painter,
    rect: egui::Rect,
    projector: &impl Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    g: &Geometry,
    foot: f64,
    ahead: f64,
) {
    let r = compass_radius(g) * 1.12;
    for a in [0.0, 90.0, 180.0, 270.0] {
        let d = compass_direction(a, ahead);
        let word = match ((a - ahead).rem_euclid(360.0)).round() as i64 {
            0 => " ahead",
            90 => " right",
            180 => " back",
            270 => " left",
            _ => "",
        };
        if let Some((q, _)) = projector([d[0] * r, d[1] * r, foot]) {
            painter.text(
                rect.min + egui::vec2(q[0] as f32, q[1] as f32),
                egui::Align2::CENTER_CENTER,
                format!("{a:.0}°{word}"),
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(200, 200, 200),
            );
        }
    }
}
