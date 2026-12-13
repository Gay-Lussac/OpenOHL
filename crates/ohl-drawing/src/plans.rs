// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plans beside the plan-and-profile sheets (decided 2026-10-23/24,
//! roadmap O14). The **phase plan** (redrawn after a utility's, decided
//! 2026-10-25): every wire a track along the page at its place across the
//! line, in its phase's colour and its circuit's dashes; each run of
//! structures with the same arrangement one column with the structure
//! seen from above; tracks crossing where the phases change places,
//! turning away where a circuit leaves or joins; the circuits' table.
//! Taken from the line as it is drawn (its wires' circuits and phases at
//! the structures): nothing typed twice.

use crate::Page;
use crate::furniture;
use crate::layout::{PlanParts, framed_page, plan_path, plan_text};
use crate::model::{Anchor, Item, Layer};
use crate::{Options, RouteDrawing, Sheet};

/// A wire's position at a structure.
#[derive(Debug, Clone, PartialEq)]
pub struct WirePosition {
    /// Across the line from the structure's axis, m (positive to the
    /// right looking ahead).
    pub offset: f64,
    /// Above the structure's base, m.
    pub height: f64,
    /// The circuit.
    pub circuit: String,
    /// The phase label (empty: none given).
    pub phase: String,
    /// The wire's colour.
    pub color: String,
    /// An earth wire (no voltage).
    pub earth: bool,
}

/// What hangs on one structure, seen along the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrangement {
    /// The structure.
    pub structure: String,
    /// Its station.
    pub station: f64,
    /// Its stick figure (or members): polylines of (offset, height), m.
    pub figure: Vec<Vec<[f64; 2]>>,
    /// The wire positions, highest first, then left to right.
    pub wires: Vec<WirePosition>,
}

impl Arrangement {
    /// What the arrangement is, regardless of the structure's size: for
    /// each wire its level (from the top, heights within 1 m one level),
    /// its place on the level from the left, its circuit and phase.
    pub fn signature(&self) -> Vec<(usize, usize, String, String)> {
        let mut levels: Vec<f64> = Vec::new();
        for w in &self.wires {
            if !levels.iter().any(|z| (z - w.height).abs() < 1.0) {
                levels.push(w.height);
            }
        }
        levels.sort_by(|a, b| b.total_cmp(a));
        let level = |h: f64| levels.iter().position(|z| (z - h).abs() < 1.0).unwrap_or(0);
        let mut out = Vec::new();
        for (k, _) in levels.iter().enumerate() {
            let mut on: Vec<&WirePosition> =
                self.wires.iter().filter(|w| level(w.height) == k).collect();
            on.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            for (p, w) in on.into_iter().enumerate() {
                out.push((k, p, w.circuit.clone(), w.phase.clone()));
            }
        }
        out
    }
}

/// Where the wire clamped at `clamp` hangs on structure `m`: the top of
/// its chain of strings — the string ending nearest the clamp (within
/// 3 m), up through the strings each hangs from, to the structure's
/// points (a V: the middle of its legs' tops); without a string there:
/// the clamp itself.
fn attach_of(m: &crate::Mark, clamp: [f64; 3]) -> [f64; 3] {
    let d = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let Some(first) = m
        .strings
        .iter()
        .min_by(|a, b| d(a.bottom, clamp).total_cmp(&d(b.bottom, clamp)))
        .filter(|s| d(s.bottom, clamp) <= 3.0)
    else {
        return clamp;
    };
    let mut frontier = vec![first.bottom];
    let mut tops: Vec<[f64; 3]> = Vec::new();
    for _ in 0..10 {
        let mut next = Vec::new();
        for q in &frontier {
            for s in m.strings.iter().filter(|s| d(s.bottom, *q) < 0.01) {
                // Hanging from another string's wire point: up again.
                if m.strings.iter().any(|x| d(x.bottom, s.top) < 0.01) {
                    if !next.iter().any(|n| d(*n, s.top) < 0.01) {
                        next.push(s.top);
                    }
                } else if !tops.iter().any(|t| d(*t, s.top) < 0.01) {
                    tops.push(s.top);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    if tops.is_empty() {
        return clamp;
    }
    let n = tops.len() as f64;
    [0, 1, 2].map(|k| tops.iter().map(|t| t[k]).sum::<f64>() / n)
}

/// The arrangement at every structure on the line (not those beside it),
/// in station order: the wires drawn solid (the case shown) leaving it
/// ahead along the route (the last structure: those arriving), their
/// clamps' positions relative to its axis and base.
pub fn arrangements(d: &RouteDrawing) -> Vec<Arrangement> {
    let mut marks: Vec<&crate::Mark> = d.structures.iter().filter(|m| !m.away).collect();
    marks.sort_by(|a, b| a.station.total_cmp(&b.station));
    let n = marks.len();
    marks
        .into_iter()
        .enumerate()
        .map(|(idx, m)| {
            let ahead = idx + 1 < n;
            let rel = |p: &[f64; 3]| [p[1] - m.offset, p[2] - m.base];
            let mut wires: Vec<WirePosition> = Vec::new();
            for t in d.wires.iter().filter(|t| t.dash.is_none()) {
                let (Some(first), Some(last)) = (t.points.first(), t.points.last()) else {
                    continue;
                };
                // A span: not a jumper (at a dead end with long strings
                // a jumper reaches metres along the line).
                if t.label.starts_with("jumper") || (last[0] - first[0]).abs() < 1.0 {
                    continue;
                }
                for (end, other) in [(first, last), (last, first)] {
                    // Its clamp: at a dead end a few metres along the line
                    // from the structure (its tension string).
                    if (end[0] - m.station).abs() > NEAR {
                        continue;
                    }
                    // The span ahead (the last structure: behind).
                    if (other[0] > end[0]) != ahead {
                        continue;
                    }
                    // Placed by where its strings hang on the structure,
                    // not by its clamp (a V with a short string below: one
                    // arm, not another).
                    let [offset, height] = rel(&attach_of(m, *end));
                    // One wire once (a strain structure's two clamps of a
                    // phase a few decimetres apart: one).
                    let same = wires.iter().any(|w| {
                        (w.offset - offset).abs() < 0.5
                            && (w.height - height).abs() < 1.0
                            && w.circuit == t.circuit
                            && w.phase == t.phase
                    });
                    if !same {
                        wires.push(WirePosition {
                            offset,
                            height,
                            circuit: t.circuit.clone(),
                            phase: t.phase.clone(),
                            color: t.color.clone(),
                            earth: t.voltage_kv.is_none_or(|v| v <= 0.0),
                        });
                    }
                }
            }
            wires.sort_by(|a, b| {
                b.height
                    .total_cmp(&a.height)
                    .then(a.offset.total_cmp(&b.offset))
            });
            let body = if m.members.is_empty() {
                &m.sticks
            } else {
                &m.members
            };
            let figure = body.iter().map(|l| l.iter().map(rel).collect()).collect();
            Arrangement {
                structure: m.id.clone(),
                station: m.station,
                figure,
                wires,
            }
        })
        .collect()
}

/// One column of the phase plan: a run of structures in a row with the
/// same arrangement (one structure, or "first–last"), drawn as its first.
#[derive(Debug, Clone, PartialEq)]
pub struct PhaseColumn {
    /// The first structure (index in the arrangements).
    pub first: usize,
    /// The last.
    pub last: usize,
}

/// The columns of the phase plan of `a`: each run of structures in a row
/// whose arrangements are the same ([`Arrangement::signature`]) one
/// column; a change (a transposition, a circuit leaving or joining,
/// another arm) starts the next.
pub fn phase_columns(a: &[Arrangement]) -> Vec<PhaseColumn> {
    let mut out: Vec<PhaseColumn> = Vec::new();
    for (k, x) in a.iter().enumerate() {
        match out.last_mut() {
            Some(c) if a[c.first].signature() == x.signature() => c.last = k,
            _ => out.push(PhaseColumn { first: k, last: k }),
        }
    }
    out
}

/// How far along the line a wire's end may be from its structure, m (a
/// dead end's clamp at the end of its tension string; spans are longer).
const NEAR: f64 = 15.0;

/// A column's width on paper (the structure's figure), mm.
const COLUMN: f64 = 14.0;

/// The space between two columns (the spans, where tracks cross), mm.
const GAP: f64 = 24.0;

/// The room at each end of a page (the tracks' ends, their labels), mm.
const END: f64 = 40.0;

/// The least distance between two tracks, mm.
const LANE: f64 = 2.4;

/// The dash patterns of the circuits' tracks, by the circuit's place in
/// the table (repeating), mm.
const CIRCUIT_DASHES: [&[f64]; 6] = [
    &[],
    &[3.0, 1.2],
    &[4.0, 1.0, 1.0, 1.0],
    &[1.0, 0.8],
    &[6.0, 1.5],
    &[4.0, 1.0, 1.0, 1.0, 1.0, 1.0],
];

/// The y of each wire of `x` on paper, mm from the axis (positive: to the
/// right looking ahead, down the page): its offset at `k` mm per m; wires
/// above one another (offsets within 0.75 m) spread about their mean,
/// the highest first, and every two tracks at least [`LANE`] apart.
fn lanes(x: &Arrangement, k: f64) -> Vec<f64> {
    let n = x.wires.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| {
        x.wires[i]
            .offset
            .total_cmp(&x.wires[j].offset)
            .then(x.wires[j].height.total_cmp(&x.wires[i].height))
    });
    let mut y = vec![0.0; n];
    let mut g = 0;
    while g < n {
        let mut e = g + 1;
        while e < n && x.wires[order[e]].offset - x.wires[order[e - 1]].offset < 0.75 {
            e += 1;
        }
        let mut group: Vec<usize> = order[g..e].to_vec();
        // The highest first: on the side the group leans to, outward.
        group.sort_by(|&i, &j| x.wires[j].height.total_cmp(&x.wires[i].height));
        let mean = group.iter().map(|&i| x.wires[i].offset).sum::<f64>() / group.len() as f64;
        let m = group.len() as f64;
        for (r, &i) in group.iter().enumerate() {
            y[i] = mean * k + (r as f64 - (m - 1.0) / 2.0) * LANE;
        }
        g = e;
    }
    // At least a lane apart, pushed outward from the middle.
    let mut by: Vec<usize> = (0..n).collect();
    by.sort_by(|&i, &j| y[i].total_cmp(&y[j]));
    for w in 1..n {
        let (a, b) = (by[w - 1], by[w]);
        if y[b] - y[a] < LANE {
            y[b] = y[a] + LANE;
        }
    }
    y
}

/// Each wire's track key at a structure: its circuit, phase and which of
/// the wires of that circuit and phase it is (from the left).
fn track_keys(x: &Arrangement) -> Vec<(String, String, usize)> {
    let mut order: Vec<usize> = (0..x.wires.len()).collect();
    order.sort_by(|&i, &j| x.wires[i].offset.total_cmp(&x.wires[j].offset));
    let mut keys = vec![(String::new(), String::new(), 0); x.wires.len()];
    let mut seen: Vec<(String, String)> = Vec::new();
    for i in order {
        let w = &x.wires[i];
        let id = (w.circuit.clone(), w.phase.clone());
        let n = seen.iter().filter(|s| **s == id).count();
        seen.push(id.clone());
        keys[i] = (id.0, id.1, n);
    }
    keys
}

/// A track's pen: the wire's colour, its circuit's dashes.
fn track_pen(color: &str, dash: &[f64], width: f64) -> crate::model::Pen {
    crate::model::Pen {
        color: crate::model::Color::hex_or_black(color),
        width,
        dash: (!dash.is_empty()).then(|| dash.to_vec()),
    }
}

fn track(items: &mut Vec<Item>, points: Vec<[f64; 2]>, pen: crate::model::Pen) {
    items.push(Item::Path(crate::model::Path {
        layer: Layer::Wires,
        points,
        closed: false,
        pen,
        title: None,
    }));
}

/// An open arrowhead at `tip`, pointing away from `from`.
fn arrow(
    t: &crate::template::SheetTemplate,
    items: &mut Vec<Item>,
    from: [f64; 2],
    tip: [f64; 2],
    color: &str,
) {
    let (dx, dy) = (tip[0] - from[0], tip[1] - from[1]);
    let l = dx.hypot(dy).max(1e-9);
    let (ux, uy) = (dx / l, dy / l);
    let (a, w) = (1.6, 0.8);
    for s in [-1.0, 1.0] {
        items.push(plan_path(
            t,
            Layer::Wires,
            vec![
                [tip[0] - ux * a - uy * w * s, tip[1] - uy * a + ux * w * s],
                tip,
            ],
            color,
            0.25,
        ));
    }
}

/// The phase plan of route `d` on pages of `page` (the template's frame
/// and title block), after a utility's phase plan (decided 2026-10-25):
/// every wire a track along the page in its phase's colour and its
/// circuit's dashes, at its place across the line; each run of
/// structures with the same arrangement one column (its id, or
/// "first–last") with the structure seen from above — an arm per level
/// across the tracks, a dot where each wire hangs, the earth at its foot;
/// tracks crossing between columns where the phases change places; a
/// circuit leaving or joining the line a track turning away with an
/// arrow and its name; at the line's ends each track's phase and its
/// circuit's name. The table of the circuits (owner, line type, name,
/// number; the owner and number when given) under the tracks. A
/// schematic: drawn in the case shown.
pub fn phase_plan(d: &RouteDrawing, o: &Options, page: &Page) -> Vec<Sheet> {
    phase_plan_of(&[d], o, page)
}

/// The phase plan of several routes' drawings in one (decided
/// 2026-11-03: "choose which routes and alignments are part of 1 plan"):
/// their structures one after the other in the order given (a structure
/// ending one and starting the next drawn once), framed and titled as the
/// first. Each wire in its own colour (decided 2026-11-03: the phases
/// "should also follow the colours of the circuits instead of having
/// their own"), its circuit's dashes.
pub fn phase_plan_of(ds: &[&RouteDrawing], o: &Options, page: &Page) -> Vec<Sheet> {
    let Some(&d) = ds.first() else {
        return Vec::new();
    };
    let mut a: Vec<Arrangement> = Vec::new();
    for x in ds {
        for arr in arrangements(x) {
            if a.last().is_some_and(|l| l.structure == arr.structure) {
                // The structure ending the last drawing: its wires ahead
                // are the next drawing's.
                a.pop();
            }
            a.push(arr);
        }
    }
    let columns = phase_columns(&a);
    if columns.is_empty() {
        return Vec::new();
    }
    let t = &o.template;
    let size = 1.8;
    // The circuits drawn, in the line's order (then as they appear).
    let mut circuits: Vec<crate::CircuitInfo> = Vec::new();
    for c in ds.iter().flat_map(|x| &x.circuits) {
        if !circuits.iter().any(|k| k.name == c.name)
            && a.iter().flat_map(|x| &x.wires).any(|w| w.circuit == c.name)
        {
            circuits.push(c.clone());
        }
    }
    for w in a.iter().flat_map(|x| &x.wires) {
        if !w.circuit.is_empty() && !circuits.iter().any(|c| c.name == w.circuit) {
            circuits.push(crate::CircuitInfo {
                name: w.circuit.clone(),
                ..Default::default()
            });
        }
    }
    let dash_of = |c: &str| -> &'static [f64] {
        circuits
            .iter()
            .position(|x| x.name == c)
            .map_or(&[], |k| CIRCUIT_DASHES[k % CIRCUIT_DASHES.len()])
    };
    // The table of the circuits: its columns (the owner's and the
    // number's when any is given) and height.
    let owners = circuits.iter().any(|c| !c.owner.is_empty());
    let numbers = circuits.iter().any(|c| !c.number.is_empty());
    let conductors = circuits.iter().any(|c| !c.conductor.is_empty());
    let row_h = 5.0;
    let table_h = if circuits.is_empty() {
        0.0
    } else {
        7.0 + row_h * (circuits.len() + 1) as f64
    };
    let (_, room, _, _) = framed_page(
        d,
        o,
        page,
        (1, 1),
        (0.0, d.length),
        (String::new(), String::new()),
        ("–", "plan_phase"),
    );
    // The band of the tracks: under the structures' ids, over the table.
    let band = [room[1] + 12.0, room[1] + room[3] - table_h - 8.0];
    let middle = (band[0] + band[1]) / 2.0;
    let widest = a
        .iter()
        .flat_map(|x| &x.wires)
        .map(|w| w.offset.abs())
        .fold(1.0f64, f64::max);
    let k = ((band[1] - band[0]) / 2.0 - 6.0).max(5.0) / widest;
    let k = k.min(6.0);
    let ys: Vec<Vec<f64>> = a.iter().map(|x| lanes(x, k)).collect();
    let keys: Vec<Vec<(String, String, usize)>> = a.iter().map(track_keys).collect();
    // Columns per page.
    let per_page = (((room[2] - 2.0 * END + GAP) / (COLUMN + GAP)).floor() as usize).max(1);
    let pages = columns.len().div_ceil(per_page);
    let label_of = |c: &PhaseColumn| {
        if c.first == c.last {
            a[c.first].structure.clone()
        } else {
            format!("{}–{}", a[c.first].structure, a[c.last].structure)
        }
    };
    let mut out = Vec::new();
    for page_no in 0..pages {
        let on = &columns[page_no * per_page..((page_no + 1) * per_page).min(columns.len())];
        let first = &a[on[0].first];
        let last = &a[on[on.len() - 1].last];
        let (mut drawing, _, values, rest) = framed_page(
            d,
            o,
            page,
            (page_no + 1, pages),
            (first.station, last.station),
            (first.structure.clone(), last.structure.clone()),
            ("–", "plan_phase"),
        );
        let items = &mut drawing.items;
        let x_of = |j: usize| room[0] + END + j as f64 * (COLUMN + GAP) + COLUMN / 2.0;
        let line_start = page_no == 0;
        let line_end = page_no + 1 == pages;
        for (j, c) in on.iter().enumerate() {
            let xc = x_of(j);
            let (xl, xr) = (xc - COLUMN / 2.0, xc + COLUMN / 2.0);
            let x = &a[c.first];
            let y = |i: usize| middle + ys[c.first][i];
            // The tracks through the column.
            for (i, w) in x.wires.iter().enumerate() {
                track(
                    items,
                    vec![[xl, y(i)], [xr, y(i)]],
                    track_pen(&w.color, dash_of(&w.circuit), 0.3),
                );
            }
            // To the next column: matched by track key; the others turn
            // away (leaving) or come in (joining).
            let next = on.get(j + 1).map(|n| (n, x_of(j + 1)));
            let ahead = columns.get(page_no * per_page + j + 1);
            let mut turned: Vec<(String, [f64; 2], bool)> = Vec::new();
            for (i, w) in x.wires.iter().enumerate() {
                let key = &keys[c.first][i];
                let to = ahead.and_then(|n| keys[n.first].iter().position(|q| q == key));
                let pen = track_pen(&w.color, dash_of(&w.circuit), 0.3);
                match (to, next) {
                    (Some(q), Some((n, xn))) => track(
                        items,
                        vec![[xr, y(i)], [xn - COLUMN / 2.0, middle + ys[n.first][q]]],
                        pen,
                    ),
                    // On the next page: to the page's edge.
                    (Some(_), None) => track(
                        items,
                        vec![[xr, y(i)], [room[0] + room[2] - 4.0, y(i)]],
                        pen,
                    ),
                    (None, _) if ahead.is_none() => {}
                    (None, _) => {
                        let s = if w.offset < 0.0 { -1.0 } else { 1.0 };
                        let tip = [xr + GAP * 0.4, y(i) + s * GAP * 0.45];
                        track(items, vec![[xr, y(i)], tip], pen);
                        arrow(t, items, [xr, y(i)], tip, &w.color);
                        turned.push((w.circuit.clone(), tip, true));
                    }
                }
            }
            // Wires joining here: coming in from beside the line.
            let before = (page_no * per_page + j).checked_sub(1).map(|p| &columns[p]);
            if let Some(b) = before {
                for (i, w) in x.wires.iter().enumerate() {
                    if keys[b.first].contains(&keys[c.first][i]) {
                        continue;
                    }
                    let s = if w.offset < 0.0 { -1.0 } else { 1.0 };
                    let tip = [xl - GAP * 0.4, y(i) + s * GAP * 0.45];
                    track(
                        items,
                        vec![tip, [xl, y(i)]],
                        track_pen(&w.color, dash_of(&w.circuit), 0.3),
                    );
                    arrow(t, items, [xl, y(i)], tip, &w.color);
                    turned.push((w.circuit.clone(), tip, false));
                }
                // From the previous page: from the page's edge at the
                // previous column's place, crossing here if they change.
                if j == 0 {
                    for (i, w) in x.wires.iter().enumerate() {
                        if let Some(q) = keys[b.first].iter().position(|k| *k == keys[c.first][i]) {
                            let from = middle + ys[b.first][q];
                            track(
                                items,
                                vec![[room[0] + 4.0, from], [xl - GAP, from], [xl, y(i)]],
                                track_pen(&w.color, dash_of(&w.circuit), 0.3),
                            );
                        }
                    }
                }
            }
            // The names of the circuits turning away, once each, beyond
            // their arrows.
            // (A circuit leaving: its name ending at its arrows; one
            // joining: starting at them — apart where one ends and the
            // next begins.)
            let mut named: Vec<(String, bool)> = Vec::new();
            for (circuit, _, leaving) in &turned {
                let id = (circuit.clone(), *leaving);
                if named.contains(&id) || circuit.is_empty() {
                    continue;
                }
                named.push(id);
                let tips: Vec<[f64; 2]> = turned
                    .iter()
                    .filter(|(c, _, l)| c == circuit && l == leaving)
                    .map(|(_, p, _)| *p)
                    .collect();
                let cx = tips.iter().map(|p| p[0]).sum::<f64>() / tips.len() as f64;
                let below = tips.iter().map(|p| p[1]).sum::<f64>() / tips.len() as f64 > middle;
                let cy = if below {
                    tips.iter().map(|p| p[1]).fold(f64::MIN, f64::max) + size * 1.6
                } else {
                    tips.iter().map(|p| p[1]).fold(f64::MAX, f64::min) - size * 0.8
                };
                let (x, anchor) = if *leaving {
                    (cx + 1.0, Anchor::End)
                } else {
                    (cx - 1.0, Anchor::Start)
                };
                items.push(plan_text(
                    Layer::Labels,
                    [x, cy],
                    size,
                    anchor,
                    circuit.clone(),
                    false,
                ));
            }
            draw_column(t, items, x, &ys[c.first], [xl, middle]);
            // The column's structures, above the tracks.
            let label = label_of(c);
            for (n, line) in furniture::wrap(&label, size * 1.15, true, COLUMN + GAP - 4.0)
                .iter()
                .enumerate()
            {
                items.push(plan_text(
                    Layer::Structures,
                    [xc, room[1] + 5.0 + n as f64 * size * 1.5],
                    size * 1.15,
                    Anchor::Middle,
                    line.clone(),
                    true,
                ));
            }
        }
        // The line's ends (arrows, each track's phase, the circuits'
        // names) and the pages' joins (the phase only).
        let ends = [
            (true, &a[on[0].first], x_of(0) - COLUMN / 2.0, line_start),
            (
                false,
                &a[on[on.len() - 1].first],
                x_of(on.len() - 1) + COLUMN / 2.0,
                line_end,
            ),
        ];
        for (left, x, edge, at_line_end) in ends {
            let i0 = if left {
                on[0].first
            } else {
                on[on.len() - 1].first
            };
            let s = if left { -1.0 } else { 1.0 };
            let tip = edge + s * 8.0;
            // A page's start: the tracks enter at the previous column's
            // place.
            let before = (left && !at_line_end && page_no * per_page > 0)
                .then(|| &columns[page_no * per_page - 1]);
            for (i, w) in x.wires.iter().enumerate() {
                let yy = before
                    .and_then(|b| {
                        let q = keys[b.first].iter().position(|k| *k == keys[i0][i])?;
                        Some(middle + ys[b.first][q])
                    })
                    .unwrap_or(middle + ys[i0][i]);
                if at_line_end {
                    track(
                        items,
                        vec![[edge, yy], [tip, yy]],
                        track_pen(&w.color, dash_of(&w.circuit), 0.3),
                    );
                    arrow(t, items, [edge, yy], [tip, yy], &w.color);
                }
                let at = if at_line_end {
                    tip + s * 1.2
                } else {
                    edge + s * 1.2
                };
                let at = if !at_line_end && !left {
                    room[0] + room[2] - 3.0
                } else if !at_line_end {
                    room[0] + 3.0
                } else {
                    at
                };
                if !w.phase.is_empty() {
                    items.push(plan_text(
                        Layer::Labels,
                        [at, yy + 0.35 * size],
                        size * 0.9,
                        if left { Anchor::End } else { Anchor::Start },
                        w.phase.clone(),
                        false,
                    ));
                }
            }
            if !at_line_end {
                continue;
            }
            // The circuits' names beyond their phases, at their tracks'
            // middle.
            let mut named: Vec<&str> = Vec::new();
            for w in &x.wires {
                if w.circuit.is_empty() || named.contains(&w.circuit.as_str()) {
                    continue;
                }
                named.push(&w.circuit);
                let mine: Vec<f64> = x
                    .wires
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| v.circuit == w.circuit)
                    .map(|(i, _)| middle + ys[i0][i])
                    .collect();
                let cy = mine.iter().sum::<f64>() / mine.len() as f64;
                let mut lines = furniture::wrap(&w.circuit, size, false, END - 14.0);
                // Its conductors where they fit (always in the table).
                if let Some(c) = circuits.iter().find(|c| c.name == w.circuit)
                    && !c.conductor.is_empty()
                    && crate::pdf::text_width(&c.conductor, size, false) <= END - 9.0
                {
                    lines.push(c.conductor.clone());
                }
                for (n, line) in lines.iter().enumerate() {
                    items.push(plan_text(
                        Layer::Labels,
                        [
                            tip + s * 7.0,
                            cy + 0.35 * size
                                + (n as f64 - (lines.len() as f64 - 1.0) / 2.0) * size * 1.3,
                        ],
                        size,
                        if left { Anchor::End } else { Anchor::Start },
                        line.clone(),
                        false,
                    ));
                }
            }
        }
        // The table of the circuits on this sheet.
        let here: Vec<&crate::CircuitInfo> = circuits
            .iter()
            .filter(|c| {
                on.iter()
                    .any(|col| a[col.first].wires.iter().any(|w| w.circuit == c.name))
            })
            .collect();
        if !here.is_empty() {
            let mut cols: Vec<(&str, f64)> = Vec::new();
            if owners {
                cols.push(("phase_owner", 34.0));
            }
            cols.push(("phase_line_type", 22.0));
            cols.push(("phase_circuit", 62.0));
            if conductors {
                cols.push(("phase_conductor", 62.0));
            }
            if numbers {
                cols.push(("phase_number", 22.0));
            }
            let width: f64 = cols.iter().map(|c| c.1).sum();
            let x0 = room[0] + 2.0;
            let y0 = room[1] + room[3] - (7.0 + row_h * (here.len() + 1) as f64);
            items.push(plan_text(
                Layer::Labels,
                [x0, y0 + 4.5],
                size * 1.2,
                Anchor::Start,
                t.legend.label("phase_circuits", &[]),
                true,
            ));
            let top = y0 + 7.0;
            let rows = here.len() + 1;
            for r in 0..=rows {
                let yy = top + r as f64 * row_h;
                items.push(plan_path(
                    t,
                    Layer::Labels,
                    vec![[x0, yy], [x0 + width, yy]],
                    "#000",
                    if r <= 1 || r == rows { 0.3 } else { 0.15 },
                ));
            }
            let mut cx = x0;
            for (n, (key, w)) in cols.iter().enumerate() {
                items.push(plan_path(
                    t,
                    Layer::Labels,
                    vec![[cx, top], [cx, top + rows as f64 * row_h]],
                    "#000",
                    if n == 0 { 0.3 } else { 0.15 },
                ));
                items.push(plan_text(
                    Layer::Labels,
                    [cx + 1.2, top + row_h - 1.5],
                    size,
                    Anchor::Start,
                    t.legend.label(key, &[]),
                    true,
                ));
                for (r, c) in here.iter().enumerate() {
                    let yy = top + (r + 1) as f64 * row_h;
                    let text = match *key {
                        "phase_owner" => c.owner.clone(),
                        "phase_circuit" => c.name.clone(),
                        "phase_conductor" => c.conductor.clone(),
                        "phase_number" => c.number.clone(),
                        _ => {
                            // A sample of its tracks: each phase's colour.
                            let mut colors: Vec<&str> = Vec::new();
                            for w in a.iter().flat_map(|x| &x.wires) {
                                if w.circuit == c.name && !colors.contains(&w.color.as_str()) {
                                    colors.push(&w.color);
                                }
                            }
                            let m = colors.len().max(1) as f64;
                            for (q, color) in colors.iter().enumerate() {
                                let ly = yy + row_h / 2.0 + (q as f64 - (m - 1.0) / 2.0) * 0.9;
                                track(
                                    items,
                                    vec![[cx + 2.0, ly], [cx + w - 2.0, ly]],
                                    track_pen(color, dash_of(&c.name), 0.3),
                                );
                            }
                            String::new()
                        }
                    };
                    if !text.is_empty() {
                        items.push(plan_text(
                            Layer::Labels,
                            [cx + 1.2, yy + row_h - 1.5],
                            size,
                            Anchor::Start,
                            text,
                            false,
                        ));
                    }
                }
                cx += w;
            }
            items.push(plan_path(
                t,
                Layer::Labels,
                vec![[cx, top], [cx, top + rows as f64 * row_h]],
                "#000",
                0.3,
            ));
        }
        // The template's furniture (not to scale: no scale bar or north).
        let warnings = rest.finish(
            &mut drawing.items,
            d,
            o,
            &values,
            &PlanParts {
                legend: &crate::style::Legend::default(),
                scale: None,
                north: false,
            },
        );
        out.push(Sheet {
            number: page_no + 1,
            from: first.station,
            to: last.station,
            structures: (first.structure.clone(), last.structure.clone()),
            page: page.clone(),
            drawing,
            warnings,
            place: None,
            range: 0,
        });
    }
    out
}

/// A column's structure seen from above, its left edge and the axis at
/// `at`: the earth at its foot (left), the body along the axis, an arm
/// per level (from the lowest, left, to the highest) across the tracks
/// of its wires, a dot where each wire hangs (`ys`: their tracks).
fn draw_column(
    t: &crate::template::SheetTemplate,
    items: &mut Vec<Item>,
    x: &Arrangement,
    ys: &[f64],
    at: [f64; 2],
) {
    let mut levels: Vec<f64> = Vec::new();
    for w in &x.wires {
        if !levels.iter().any(|z| (z - w.height).abs() < 1.0) {
            levels.push(w.height);
        }
    }
    levels.sort_by(f64::total_cmp);
    let n = levels.len().max(1);
    let step = if n > 1 {
        ((COLUMN - 5.0) / (n - 1) as f64).min(2.5)
    } else {
        0.0
    };
    let foot = at[0] + 1.0;
    let x_of = |l: usize| at[0] + 3.5 + l as f64 * step;
    let level = |h: f64| levels.iter().position(|z| (z - h).abs() < 1.0).unwrap_or(0);
    // The earth: a bar across, hatched on its outer side.
    items.push(plan_path(
        t,
        Layer::Structures,
        vec![[foot, at[1] - 2.5], [foot, at[1] + 2.5]],
        "#000",
        0.35,
    ));
    for q in 0..4 {
        let yy = at[1] - 2.0 + q as f64 * 1.4;
        items.push(plan_path(
            t,
            Layer::Structures,
            vec![[foot, yy], [foot - 1.0, yy + 1.0]],
            "#000",
            0.2,
        ));
    }
    // The body, to the highest arm.
    items.push(plan_path(
        t,
        Layer::Structures,
        vec![[foot, at[1]], [x_of(n - 1), at[1]]],
        "#000",
        0.5,
    ));
    for l in 0..levels.len() {
        let on: Vec<f64> = x
            .wires
            .iter()
            .enumerate()
            .filter(|(_, w)| level(w.height) == l)
            .map(|(i, _)| at[1] + ys[i])
            .collect();
        let lo = on.iter().copied().fold(at[1], f64::min);
        let hi = on.iter().copied().fold(at[1], f64::max);
        items.push(plan_path(
            t,
            Layer::Structures,
            vec![[x_of(l), lo - 0.6], [x_of(l), hi + 0.6]],
            "#000",
            0.45,
        ));
    }
    for (i, w) in x.wires.iter().enumerate() {
        items.push(Item::Circle(crate::model::Circle {
            layer: Layer::Wires,
            centre: [x_of(level(w.height)), at[1] + ys[i]],
            radius: 0.65,
            stroke: None,
            fill: Some(crate::model::Color::hex_or_black(&w.color)),
            title: None,
        }));
    }
}

/// Which plan of the route on a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapKind {
    /// The route plan: the whole route at a small scale (1:5000 to
    /// 1:25 000), on as few sheets as it needs.
    Route,
    /// Situation plans: the route in parts at a large scale (1:500 to
    /// 1:2000), with the parcels around the line.
    Situation,
}

impl MapKind {
    /// Its name in files: `route-plan` or `situation-plan`.
    pub fn file_name(self) -> &'static str {
        match self {
            MapKind::Route => "route-plan",
            MapKind::Situation => "situation-plan",
        }
    }

    /// Its legend label (the field `{plan_kind}`).
    pub fn label_key(self) -> &'static str {
        match self {
            MapKind::Route => "plan_route",
            MapKind::Situation => "plan_situation",
        }
    }

    /// The scales it is drawn at (1:…).
    pub fn scales(self) -> std::ops::RangeInclusive<f64> {
        match self {
            MapKind::Route => 5000.0..=25_000.0,
            MapKind::Situation => 500.0..=2000.0,
        }
    }
}

/// How a route or situation plan is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPlan {
    /// Which plan.
    pub kind: MapKind,
    /// Its scale (1:…).
    pub scale: f64,
    /// The corridor's half width drawn along the line, m (none: not).
    pub corridor: Option<f64>,
    /// The project's drawings under it (`map_background`) and its
    /// orthophotos (the route's photo).
    pub drawings: bool,
    /// The orthophotos under it, under a white veil (0 to 1).
    pub photo: Option<f64>,
    /// Each sheet overlaps the one before by this much of its width.
    pub overlap: f64,
}

impl MapPlan {
    /// The plan of `kind` at its usual scale (route 1:10 000, situation
    /// 1:1000), drawings and photo on, the corridor at `corridor` m.
    pub fn new(kind: MapKind, corridor: Option<f64>) -> Self {
        Self {
            kind,
            scale: match kind {
                MapKind::Route => 10_000.0,
                MapKind::Situation => 1000.0,
            },
            corridor,
            drawings: true,
            photo: Some(0.4),
            overlap: 0.1,
        }
    }
}

/// The centreline with no piece longer than `step`, m.
fn densified(c: &[[f64; 3]], step: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for w in c.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (len / step).ceil().max(1.0) as usize;
        for k in 0..n {
            let t = k as f64 / n as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    if let Some(l) = c.last() {
        out.push([l[0], l[1]]);
    }
    out
}

/// Where the sheets of a map go: their middles (x, y), m. The route is
/// walked and each sheet takes as much of it as fits within its room
/// (`w` × `h` m less a margin), the next starting `overlap` of its length
/// back.
fn map_frames(line: &[[f64; 2]], w: f64, h: f64, overlap: f64) -> Vec<[f64; 2]> {
    let (mw, mh) = (w * 0.9, h * 0.9);
    let mut out = Vec::new();
    let mut start = 0usize;
    while start + 1 < line.len() {
        let (mut lo, mut hi) = (line[start], line[start]);
        let mut end = start;
        while end + 1 < line.len() {
            let p = line[end + 1];
            let (nlo, nhi) = (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            );
            if nhi[0] - nlo[0] > mw || nhi[1] - nlo[1] > mh {
                break;
            }
            (lo, hi) = (nlo, nhi);
            end += 1;
        }
        out.push([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
        if end + 1 >= line.len() {
            break;
        }
        let back = (((end - start) as f64) * overlap).round() as usize;
        start = (end - back).max(start + 1);
    }
    out
}

/// How many sheets the map plan `m` of route `d` takes on `page`, without
/// drawing them (the frames [`map_plan`] places).
pub fn map_sheet_count(d: &RouteDrawing, o: &Options, page: &Page, m: &MapPlan) -> usize {
    if d.centreline.len() < 2 {
        return 0;
    }
    let k = 1000.0 / m.scale;
    let scale_text = format!("1:{}", crate::template::format_number(m.scale, ""));
    let (_, room, _, _) = framed_page(
        d,
        o,
        page,
        (1, 1),
        (0.0, d.length),
        (String::new(), String::new()),
        (&scale_text, m.kind.label_key()),
    );
    let (w, h) = (room[2] / k, room[3] / k);
    let line = densified(&d.centreline, w.min(h) / 8.0);
    map_frames(&line, w, h, m.overlap.clamp(0.0, 0.5)).len()
}

/// The papers the automatic choice tries, smallest first.
pub const AUTOMATIC_PAPERS: [&str; 5] = ["A4", "A3", "A2", "A1", "A0"];

/// The paper for the map plan `m` of route `d` (the automatic choice):
/// the smallest of [`AUTOMATIC_PAPERS`], landscape or portrait (landscape
/// first), that holds the whole route on one sheet at the plan's scale;
/// when not even A0 does, the A0 orientation with the fewest sheets.
/// Returns the paper and its number of sheets; none for a route without
/// a centreline (no sheet on any paper).
pub fn map_paper(d: &RouteDrawing, o: &Options, m: &MapPlan) -> Option<(Page, usize)> {
    if d.centreline.len() < 2 {
        return None;
    }
    let mut best: Option<(Page, usize)> = None;
    for name in AUTOMATIC_PAPERS {
        let landscape = crate::page_format(name)?;
        for page in [landscape.clone(), landscape.portrait()] {
            let n = map_sheet_count(d, o, &page, m);
            if n == 1 {
                return Some((page, 1));
            }
            if name == "A0" && best.as_ref().is_none_or(|(_, b)| n < *b) {
                best = Some((page, n));
            }
        }
    }
    best
}

/// The route or situation plan of route `d` on pages of `page`: north
/// up at `m.scale`, the sheets along the route (overlapping), each with
/// the project's drawings and orthophotos as asked, the corridor, the
/// line's axis, its wires, its structures numbered, a north arrow, a
/// scale bar and a legend, in the template's frame and title block.
pub fn map_plan(d: &RouteDrawing, o: &Options, page: &Page, m: &MapPlan) -> Vec<Sheet> {
    if d.centreline.len() < 2 {
        return Vec::new();
    }
    let k = 1000.0 / m.scale; // mm per m
    let scale_text = format!("1:{}", crate::template::format_number(m.scale, ""));
    let (_, room, _, _) = framed_page(
        d,
        o,
        page,
        (1, 1),
        (0.0, d.length),
        (String::new(), String::new()),
        (&scale_text, m.kind.label_key()),
    );
    let (w, h) = (room[2] / k, room[3] / k);
    let line = densified(&d.centreline, w.min(h) / 8.0);
    let frames = map_frames(&line, w, h, m.overlap.clamp(0.0, 0.5));
    let n = frames.len();
    let t = &o.template;
    let size = 1.8;
    let mut out = Vec::new();
    for (q, c) in frames.iter().enumerate() {
        let mid = [room[0] + room[2] / 2.0, room[1] + room[3] / 2.0];
        let to = |p: [f64; 2]| [mid[0] + (p[0] - c[0]) * k, mid[1] - (p[1] - c[1]) * k];
        // The stations the sheet shows (for its title block).
        let inside = |p: [f64; 2]| crate::model::inside(to(p), room);
        let on: Vec<&crate::Mark> = d
            .structures
            .iter()
            .filter(|s| !s.away && inside(s.xy))
            .collect();
        let s0 = on.iter().map(|s| s.station).fold(f64::INFINITY, f64::min);
        let s1 = on
            .iter()
            .map(|s| s.station)
            .fold(f64::NEG_INFINITY, f64::max);
        let first = on.iter().min_by(|a, b| a.station.total_cmp(&b.station));
        let last = on.iter().max_by(|a, b| a.station.total_cmp(&b.station));
        let (mut drawing, _, values, rest) = framed_page(
            d,
            o,
            page,
            (q + 1, n),
            (
                if s0.is_finite() { s0 } else { 0.0 },
                if s1.is_finite() { s1 } else { d.length },
            ),
            (
                first.map_or(String::new(), |s| s.id.clone()),
                last.map_or(String::new(), |s| s.id.clone()),
            ),
            (&scale_text, m.kind.label_key()),
        );
        let items = &mut drawing.items;
        let mut legend = crate::style::Legend::default();
        let line_entry = |color: &str| {
            crate::style::Sample::Line(crate::model::Pen::new(
                crate::model::Color::parse(color).unwrap_or(crate::model::Color::BLACK),
                0.5,
            ))
        };
        if let (Some(veil), Some(photo)) = (m.photo, &d.photo)
            && let Some(img) = crate::background::north_up_photo(
                photo,
                o,
                room,
                (c[0], c[1], k),
                veil,
                Layer::BackgroundPhoto,
            )
        {
            items.push(img);
            legend.add(line_entry("#bbb"), photo.name.clone());
        }
        let clip = |pts: Vec<[f64; 2]>| crate::model::clip_polyline(&pts, room);
        if m.drawings {
            for dr in d.map_background.iter() {
                for (l, color) in &dr.lines {
                    for run in clip(l.iter().map(|p| to(*p)).collect()) {
                        items.push(Item::Path(crate::model::Path {
                            layer: Layer::BackgroundDrawings,
                            points: run,
                            closed: false,
                            pen: crate::model::Pen::new(*color, 0.13),
                            title: None,
                        }));
                    }
                }
                for (at, height, text, color) in &dr.texts {
                    let p = to(*at);
                    if crate::model::inside(p, room) {
                        items.push(Item::Text(crate::model::Text {
                            layer: Layer::BackgroundDrawings,
                            at: p,
                            text: text.clone(),
                            size: (height * k).clamp(1.2, 3.0),
                            anchor: Anchor::Start,
                            bold: false,
                            color: *color,
                        }));
                    }
                }
                legend.add(line_entry("#8c8c8c"), dr.name.clone());
            }
        }
        // The corridor's edges either side of the axis.
        // The template's corridor (`[corridor] width`) when it gives one,
        // else the plan's (the drawings' line width), in its pen.
        let corridor_pen = t.pen(
            Layer::Corridor,
            t.corridor.pen.over(crate::model::Pen::new(
                crate::model::Color::parse("#2a7").unwrap_or(crate::model::Color::BLACK),
                0.25,
            )),
        );
        if let Some(half) = o.corridor.or(m.corridor).filter(|x| *x > 0.0) {
            for side in [-1.0, 1.0] {
                // Both ends of each piece, or the last piece is lost.
                let edge: Vec<[f64; 2]> = line
                    .windows(2)
                    .flat_map(|p| {
                        let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
                        let l = dx.hypot(dy).max(1e-9);
                        let (ox, oy) = (side * half * dy / l, -side * half * dx / l);
                        [p[0], p[1]].map(|q| to([q[0] + ox, q[1] + oy]))
                    })
                    .collect();
                for run in clip(edge) {
                    items.push(Item::Path(crate::model::Path {
                        layer: Layer::Corridor,
                        points: run,
                        closed: false,
                        pen: corridor_pen.clone(),
                        title: None,
                    }));
                }
            }
            legend.add(
                crate::style::Sample::Line(corridor_pen.clone()),
                t.legend.label(
                    "corridor_near",
                    &[
                        ("side", "±"),
                        ("width", &crate::template::format_number(half, "")),
                    ],
                ),
            );
        }
        for run in clip(line.iter().map(|p| to(*p)).collect()) {
            items.push(plan_path(t, Layer::Centreline, run, "#000", 0.25));
        }
        legend.add(line_entry("#000"), t.legend.label("axis", &[]));
        for tr in d.wires.iter().filter(|x| x.dash.is_none()) {
            for run in clip(tr.xy.iter().map(|p| to(*p)).collect()) {
                items.push(plan_path(t, Layer::Wires, run, &tr.color, 0.18));
            }
        }
        for s in &d.structures {
            let p = to(s.xy);
            if !crate::model::inside(p, room) {
                continue;
            }
            let r = 0.9;
            items.push(plan_path(
                t,
                Layer::Structures,
                vec![
                    [p[0] - r, p[1] - r],
                    [p[0] + r, p[1] - r],
                    [p[0] + r, p[1] + r],
                    [p[0] - r, p[1] + r],
                    [p[0] - r, p[1] - r],
                ],
                "#000",
                0.3,
            ));
            items.push(plan_text(
                Layer::Labels,
                [p[0] + 1.6, p[1] - 1.4],
                size,
                Anchor::Start,
                s.id.clone(),
                true,
            ));
        }
        // The template's furniture: revisions, key map, notes, legend,
        // the scale bar and the north arrow.
        let warnings = rest.finish(
            items,
            d,
            o,
            &values,
            &PlanParts {
                legend: &legend,
                scale: Some((k, scale_text.clone())),
                north: true,
            },
        );
        out.push(Sheet {
            number: q + 1,
            from: if s0.is_finite() { s0 } else { 0.0 },
            to: if s1.is_finite() { s1 } else { d.length },
            structures: (
                first.map_or(String::new(), |s| s.id.clone()),
                last.map_or(String::new(), |s| s.id.clone()),
            ),
            page: page.clone(),
            drawing,
            warnings,
            place: None,
            range: 0,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::main_route;

    /// A plan's heading says what it is (the template's words), not "plan
    /// and profile".
    #[test]
    fn a_plans_heading_says_what_it_is() {
        let o = Options::default();
        let d = main_route(&o);
        let svg = phase_plan(&d, &o, &crate::page_format("A3").unwrap())[0].svg();
        let kind = o.template.legend.label("plan_phase", &[]);
        assert!(svg.contains(&format!(": {kind}<")), "{kind}");
        assert!(!svg.contains("plan and profile"));
    }

    /// The example line's phase plan: every structure on the line has its
    /// wires; each run with the same arrangement one column, every
    /// structure in one; a transposition starts a column; the sheets
    /// carry the structures' ids and the circuits' table.
    #[test]
    fn the_phase_plan_draws_runs_and_changes() {
        let d = main_route(&Options::default());
        let a = arrangements(&d);
        assert!(a.len() >= 3, "{}", a.len());
        assert!(a.iter().all(|x| !x.wires.is_empty()), "{a:?}");
        let cols = phase_columns(&a);
        assert_eq!(cols[0].first, 0);
        assert_eq!(cols.last().unwrap().last, a.len() - 1);
        for w in cols.windows(2) {
            assert_eq!(w[0].last + 1, w[1].first);
        }
        // The same arrangements throughout: one column.
        let same: Vec<Arrangement> = (0..4)
            .map(|k| Arrangement {
                structure: format!("T{k}"),
                ..a[0].clone()
            })
            .collect();
        assert_eq!(
            phase_columns(&same),
            vec![PhaseColumn { first: 0, last: 3 }]
        );
        // Two wires swapped at T2 (a transposition): T0–T1, T2, T3.
        let mut swapped = same.clone();
        let w = &mut swapped[2].wires;
        if w.len() >= 2 {
            let (p0, p1) = (w[0].phase.clone(), w[1].phase.clone());
            w[0].phase = p1;
            w[1].phase = p0;
            if w[0].phase != w[1].phase {
                assert_eq!(
                    phase_columns(&swapped),
                    vec![
                        PhaseColumn { first: 0, last: 1 },
                        PhaseColumn { first: 2, last: 2 },
                        PhaseColumn { first: 3, last: 3 },
                    ]
                );
            }
        }
        // Every track at least a lane apart.
        for x in &a {
            let mut y = lanes(x, 4.0);
            y.sort_by(f64::total_cmp);
            assert!(y.windows(2).all(|p| p[1] - p[0] >= LANE - 1e-9), "{y:?}");
        }
        let sheets = phase_plan(&d, &Options::default(), &crate::page_format("A3").unwrap());
        assert!(!sheets.is_empty());
        let svg: String = sheets.iter().map(Sheet::svg).collect();
        assert!(svg.contains(&a[0].structure), "the first's id");
        if !d.circuits.is_empty() {
            assert!(svg.contains(">Circuits<"), "the table");
            assert!(svg.contains(&d.circuits[0].name), "a circuit's name");
        }
        // Each wire in its own (its circuit's) colour, as the line draws it.
        let colours: std::collections::BTreeSet<String> = a
            .iter()
            .flat_map(|x| &x.wires)
            .map(|w| w.color.to_lowercase())
            .collect();
        for c in &colours {
            assert!(svg.to_lowercase().contains(c.as_str()), "colour {c}");
        }
        // Two drawings in one plan: their structures one after the other.
        let mut second = d.clone();
        for m in &mut second.structures {
            m.id = format!("{}'", m.id);
        }
        let both = phase_plan_of(
            &[&d, &second],
            &Options::default(),
            &crate::page_format("A3").unwrap(),
        );
        let svg2: String = both.iter().map(Sheet::svg).collect();
        assert!(svg2.contains(&a[0].structure));
        assert!(svg2.contains(&format!("{}'", a[a.len() - 1].structure)));
    }

    /// A wire under a V with a short string below hangs, for the phase
    /// plan, at the middle of the V's tops on the arm (decided 2026-10-25),
    /// not at its clamp; a wire with no string near: at its clamp.
    #[test]
    fn a_wire_is_placed_where_its_strings_hang() {
        let s = |label: &str, top: [f64; 3], bottom: [f64; 3]| crate::StringMark {
            label: label.into(),
            top,
            bottom,
            length: 1.0,
            suspension: true,
        };
        let m = crate::Mark {
            strings: vec![
                s("Va", [0.0, -2.0, 50.0], [0.0, 0.0, 46.0]),
                s("Vb", [0.0, 2.0, 50.0], [0.0, 0.0, 46.0]),
                s("I", [0.0, 0.0, 46.0], [0.0, 0.0, 45.5]),
            ],
            ..crate::Mark::default()
        };
        assert_eq!(attach_of(&m, [0.1, 0.0, 45.4]), [0.0, 0.0, 50.0]);
        assert_eq!(attach_of(&m, [0.0, 9.0, 30.0]), [0.0, 9.0, 30.0]);
    }

    /// The route and situation plans of the example line: every structure
    /// on a sheet, north up; the situation plan at 1:1000 needs more
    /// sheets than the route plan at 1:10 000; the sheets overlap; a
    /// drawing near the line is drawn, its text too.
    /// The corridor's edges go on to the line's end: each piece of the
    /// centreline gives both its ends (the last one used to be lost, half
    /// a short route at a small scale).
    #[test]
    fn the_corridor_reaches_the_end_of_the_line() {
        let d = main_route(&Options::default());
        let page = crate::page_format("A3").unwrap();
        let half = 50.0;
        let m = MapPlan::new(MapKind::Route, Some(half));
        let plan = map_plan(&d, &Options::default(), &page, &m);
        let along = |layer: crate::model::Layer| {
            let xs = plan[0].drawing.items.iter().filter_map(|i| match i {
                crate::model::Item::Path(p) if p.layer == layer => Some(&p.points),
                _ => None,
            });
            xs.flatten()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p[0]), hi.max(p[0]))
                })
        };
        let axis = along(crate::model::Layer::Centreline);
        let edges = along(crate::model::Layer::Corridor);
        let on_paper = half * 1000.0 / m.scale;
        assert!(axis.1 > axis.0, "{axis:?}");
        assert!(edges.0 <= axis.0 + on_paper, "{edges:?} {axis:?}");
        assert!(edges.1 >= axis.1 - on_paper, "{edges:?} {axis:?}");
    }

    /// The automatic paper (decided 2026-11-13: "an optimal selection of
    /// paper" for the route plan): the counted sheets are the drawn ones;
    /// the paper chosen holds the route on one sheet and no smaller paper
    /// does; at a scale where not even A0 holds it, A0 with the fewest
    /// sheets.
    #[test]
    fn the_automatic_paper_is_the_smallest_on_one_sheet() {
        let d = main_route(&Options::default());
        let o = Options::default();
        let m = MapPlan::new(MapKind::Route, Some(50.0));
        for name in AUTOMATIC_PAPERS {
            let page = crate::page_format(name).unwrap();
            assert_eq!(
                map_sheet_count(&d, &o, &page, &m),
                map_plan(&d, &o, &page, &m).len(),
                "{name}"
            );
        }
        let (page, n) = map_paper(&d, &o, &m).unwrap();
        assert_eq!(n, 1, "{}", page.name);
        assert_eq!(map_plan(&d, &o, &page, &m).len(), 1);
        let chosen = AUTOMATIC_PAPERS
            .iter()
            .position(|p| page.name.starts_with(p))
            .unwrap();
        for smaller in &AUTOMATIC_PAPERS[..chosen] {
            let l = crate::page_format(smaller).unwrap();
            for p in [l.clone(), l.portrait()] {
                assert!(map_sheet_count(&d, &o, &p, &m) > 1, "{}", p.name);
            }
        }
        // At 1:500 (below the route plan's range, only to make it long)
        // not even A0 holds it: A0, the fewer sheets of its two ways.
        let big = MapPlan { scale: 500.0, ..m };
        let (page, n) = map_paper(&d, &o, &big).unwrap();
        assert!(page.name.starts_with("A0"), "{}", page.name);
        assert!(n > 1);
        let a0 = crate::page_format("A0").unwrap();
        let fewest =
            map_sheet_count(&d, &o, &a0, &big).min(map_sheet_count(&d, &o, &a0.portrait(), &big));
        assert_eq!(n, fewest);
    }

    #[test]
    fn the_route_and_situation_plans_cover_the_line() {
        let mut d = main_route(&Options::default());
        let mut survey = ohl_background::Drawing::default();
        let p0 = d.structures[0].xy;
        survey.lines.push(ohl_background::dxf::Polyline {
            layer: 0,
            color: [10, 20, 30],
            points: vec![
                [p0[0] - 20.0, p0[1] - 20.0, 0.0],
                [p0[0] + 20.0, p0[1] + 20.0, 0.0],
            ],
            closed: false,
        });
        survey.texts.push(ohl_background::dxf::Label {
            layer: 0,
            color: [10, 20, 30],
            at: [p0[0] + 5.0, p0[1] + 5.0, 0.0],
            height: 2.0,
            angle_deg: 0.0,
            text: "Parcel 4711".into(),
        });
        d.add_map_drawing("survey", &survey, 60.0, 0.05);
        assert_eq!(d.map_background.len(), 1);
        let page = crate::page_format("A3").unwrap();
        let o = Options::default();
        let route = map_plan(&d, &o, &page, &MapPlan::new(MapKind::Route, Some(50.0)));
        let situation = map_plan(&d, &o, &page, &MapPlan::new(MapKind::Situation, Some(50.0)));
        assert!(!route.is_empty());
        assert!(
            situation.len() > route.len(),
            "{} {}",
            situation.len(),
            route.len()
        );
        for plan in [&route, &situation] {
            let svg: String = plan.iter().map(Sheet::svg).collect();
            for m in d.structures.iter().filter(|m| !m.away) {
                assert!(svg.contains(&format!(">{}<", m.id)), "{} missing", m.id);
            }
        }
        let first: String = situation[0].svg();
        assert!(first.contains(">Parcel 4711<"), "the drawing's text");
        // Its own scale in the title block, not the sheets'.
        assert!(first.contains(">1:1000<"), "the plan's scale");
    }
}
