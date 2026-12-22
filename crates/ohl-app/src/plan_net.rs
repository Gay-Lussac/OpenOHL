// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wires and structures of the plan view, found by where they are
//! (2026-12-17). The plan went through every span and jumper of the line
//! in every frame and drew each alone: 0.14 s a frame on a country
//! network. Here they are listed once, by the squares of the plan they
//! are in, again only when the solutions, the routes worked on or the
//! colours change; a frame looks at the squares in view only.
//!
//! From afar, where a span is a few pixels long, the wires of a tower
//! line lie on each other within a pixel: each stretch between two points
//! of half a pixel is then drawn once per colour, a faded one as dark as
//! the wires on each other are ([`PlanNet::coarse`]). Display only: what
//! is clicked is found among all wires ([`crate::selection::pick_set`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use eframe::egui;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;

use crate::model::{Model, UnsolvedDrawn};
use crate::selection::Selection;
use crate::worked_part::Why;

/// The side of the squares, m.
const SQUARE: f64 = 2_000.0;

/// Below this scale (pixels per metre) the wires are drawn from afar: a
/// span of 300 m is 24 px long.
pub const COARSE_BELOW: f64 = 0.08;

/// The width of a solved section's wires, points.
const SOLVED_WIDTH: f32 = 1.5;

/// Where a wire drawn comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    /// Span `span` of shape `shape` of weather case `case`.
    Span { case: u32, shape: u32, span: u32 },
    /// Span `span` of section `section` of those not calculated.
    Faded { section: u32, span: u32 },
    /// Jumper `jumper` of weather case `case`.
    Jumper { case: u32, jumper: u32 },
}

/// A wire drawn.
#[derive(Debug, Clone)]
struct Item {
    what: What,
    lo: [f64; 2],
    hi: [f64; 2],
    /// Its ends.
    ends: [[f64; 2]; 2],
    /// Its place in [`PlanNet::looks`].
    look: u32,
}

/// How a wire is drawn.
#[derive(Debug, Clone, PartialEq)]
struct Look {
    color: egui::Color32,
    width: f32,
    pattern: Vec<f64>,
    arrow: Option<bool>,
    /// Off the routes worked on.
    faded: bool,
    /// Not solved yet ([`crate::view_solves`]): from afar, where only the
    /// spans' ends are seen, drawn as solved.
    yet: bool,
}

/// A square of the plan: its wires' box and the wires in it, in the
/// order they are drawn in.
#[derive(Debug, Default)]
struct Square {
    lo: [f64; 2],
    hi: [f64; 2],
    items: Vec<u32>,
    /// From afar, at octave `.0` of the scale: each stretch once.
    coarse: Option<(i32, Vec<Stretch>)>,
}

/// A stretch between two points drawn once for the wires lying on it.
#[derive(Debug, Clone)]
struct Stretch {
    ends: [[f64; 2]; 2],
    look: u32,
    /// How many wires.
    wires: u32,
}

/// What the lists are made from.
#[derive(Debug, PartialEq)]
struct Key {
    line: u64,
    case: usize,
    solved: Vec<(u64, usize)>,
    routes: BTreeSet<String>,
    hide: bool,
    libraries: u64,
    styles: Option<u64>,
    arrows: bool,
    drawn: Arc<crate::model::SectionsDrawn>,
    shown: Vec<usize>,
}

/// The wires and structures the plan draws ([`PlanNet::update`]).
#[derive(Debug, Default)]
pub struct PlanNet {
    key: Option<Key>,
    /// How often the lists were made: another number, something the plan
    /// draws of the line may be another.
    pub made: u64,
    items: Vec<Item>,
    looks: Vec<Look>,
    squares: Vec<Square>,
    /// The sections not solved in a case they are drawn in
    /// ([`Model::unsolved_shown`]).
    pub unsolved: Vec<(String, usize, UnsolvedDrawn)>,
    not_calculated: Arc<Vec<Arc<crate::worked_part::NotCalculated>>>,
    /// Whether each structure is off the routes worked on.
    pub off: Vec<bool>,
    /// The wires selected, by the selection they were found for.
    selected: (Vec<Selection>, Vec<u32>),
    /// The stretches or wires drawn in the last frame (tests).
    #[cfg(test)]
    pub drawn: usize,
    /// Whether the last frame was drawn from afar (tests).
    #[cfg(test)]
    pub from_afar: bool,
}

/// Where the plan is looked at ([`PlanNet::paint`]).
#[derive(Debug, Clone, Copy)]
pub struct Window {
    /// The plan in view, lowest and highest corner, m.
    pub lo: [f64; 2],
    /// See [`Window::lo`].
    pub hi: [f64; 2],
    /// Pixels per metre.
    pub scale: f64,
}

impl Window {
    fn sees(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        lo[0] <= self.hi[0] && hi[0] >= self.lo[0] && lo[1] <= self.hi[1] && hi[1] >= self.lo[1]
    }
}

impl PlanNet {
    /// The lists for `model` with weather case `case` shown, made again
    /// when what they are made from changed (tens of milliseconds for
    /// 100 000 wires).
    pub fn update(
        &mut self,
        model: &Model,
        case: usize,
        styles: &crate::wire_style::Styles,
        styles_key: Option<u64>,
    ) {
        let arrows = model.section_display.direction[crate::annotations::View::Plan as usize];
        let key = Key {
            line: model.line_version,
            case,
            solved: model
                .cases
                .iter()
                .chain([&model.own.solved])
                .map(|c| (c.serial, c.shapes.len()))
                .collect(),
            routes: model.work_routes.clone(),
            hide: model.hide_other_routes,
            libraries: model.revisions.libraries,
            styles: styles_key,
            arrows,
            drawn: model.sections_drawn(case),
            shown: model.shown_cases.clone(),
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        let _t = crate::perf::span("plan wires listed");
        self.make(model, case, styles, arrows);
        self.made += 1;
        self.key = Some(key);
        self.selected = Default::default();
    }

    fn make(
        &mut self,
        model: &Model,
        case: usize,
        styles: &crate::wire_style::Styles,
        arrows: bool,
    ) {
        let scope = model.scope_kept();
        let directions = arrows.then(|| styles.directions(&model.line));
        let mut looks = Looks::default();
        // (The order: the sections', those not calculated, the jumpers.)
        let mut from: Vec<(What, u32)> = Vec::new();
        let mut by_case: HashMap<usize, HashMap<&str, u32>> = HashMap::new();
        for s in &model.line.sections {
            for k in model.section_cases(&s.id, case) {
                let Some(c) = model.solved(k) else {
                    continue;
                };
                let shapes = by_case.entry(k).or_insert_with(|| {
                    // (The first of a section's.)
                    c.shapes
                        .iter()
                        .enumerate()
                        .rev()
                        .map(|(n, x)| (x.section.as_str(), n as u32))
                        .collect()
                });
                let Some(&shape) = shapes.get(s.id.as_str()) else {
                    continue;
                };
                let off = scope.as_ref().is_some_and(|x| !x.sections.contains(&s.id));
                let style = styles.section(&s.id);
                let look = looks.of(
                    off,
                    SOLVED_WIDTH,
                    style.color,
                    &style.pattern,
                    directions.and_then(|d| d.sections.get(&s.id).copied()),
                );
                for span in 0..c.shapes[shape as usize].spans.len() {
                    from.push((
                        What::Span {
                            case: k as u32,
                            shape,
                            span: span as u32,
                        },
                        look,
                    ));
                }
            }
        }
        self.not_calculated = model.not_calculated_shown(case);
        let off = looks.of(true, 1.0, [0; 3], &[], None);
        for (n, drawn) in self.not_calculated.iter().enumerate() {
            let off = match drawn.why {
                Why::NotWorkedOn => off,
                Why::NotYet => looks.not_yet(styles.section(&drawn.section).color),
            };
            for span in 0..drawn.spans.len() {
                from.push((
                    What::Faded {
                        section: n as u32,
                        span: span as u32,
                    },
                    off,
                ));
            }
        }
        if let Some(c) = model.cases.get(case) {
            for (n, j) in c.jumpers.iter().enumerate() {
                let off = scope
                    .as_ref()
                    .is_some_and(|x| !x.jumpers.contains(&j.jumper));
                let style = styles.jumper(&j.jumper);
                let arrow = directions.and_then(|d| d.jumpers.get(&j.jumper).copied());
                from.push((
                    What::Jumper {
                        case: case as u32,
                        jumper: n as u32,
                    },
                    looks.of(off, 1.0, style.color, &style.pattern, arrow),
                ));
            }
        }
        self.looks = looks.all;
        let shapes = Shapes::of(model, &self.not_calculated);
        let item = |&(what, look): &(What, u32)| {
            let points = shapes.points(what)?;
            let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for p in points {
                for k in 0..2 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            let (a, b) = (points.first()?, points.last()?);
            Some(Item {
                what,
                lo,
                hi,
                ends: [[a[0], a[1]], [b[0], b[1]]],
                look,
            })
        };
        // (Side by side: every point of every wire is read.)
        self.items = std::thread::scope(|s| {
            let parts: Vec<_> = from
                .chunks(from.len().div_ceil(threads()).max(2_000))
                .map(|part| s.spawn(move || part.iter().filter_map(item).collect::<Vec<_>>()))
                .collect();
            parts
                .into_iter()
                .flat_map(|p| p.join().expect("no panic"))
                .collect()
        });
        let mut squares: BTreeMap<[i64; 2], Square> = BTreeMap::new();
        for (n, i) in self.items.iter().enumerate() {
            let at = [0, 1].map(|k| (0.5 * (i.lo[k] + i.hi[k]) / SQUARE).floor() as i64);
            let s = squares.entry(at).or_insert(Square {
                lo: [f64::INFINITY; 2],
                hi: [f64::NEG_INFINITY; 2],
                ..Square::default()
            });
            for k in 0..2 {
                s.lo[k] = s.lo[k].min(i.lo[k]);
                s.hi[k] = s.hi[k].max(i.hi[k]);
            }
            s.items.push(n as u32);
        }
        self.squares = squares.into_values().collect();
        self.unsolved = model.unsolved_shown(case);
        self.off = model
            .line
            .structures
            .iter()
            .map(|s| {
                scope
                    .as_ref()
                    .is_some_and(|x| !x.structures.contains(&s.id))
            })
            .collect();
    }

    /// Draws the wires in view; those of `chosen` in white on the others.
    /// `hidden`: the routes not worked on are not drawn (but what is
    /// chosen).
    pub fn paint(
        &mut self,
        painter: &egui::Painter,
        model: &Model,
        chosen: &[Selection],
        window: Window,
        to_screen: impl Fn([f64; 3]) -> egui::Pos2 + Copy,
    ) {
        let hidden = model.hide_other_routes;
        let mut out: Vec<egui::Shape> = Vec::new();
        let mut drawn = 0;
        let from_afar = window.scale < COARSE_BELOW;
        if from_afar {
            let octave = window.scale.log2().floor() as i32;
            self.coarse(octave, window);
            // As one mesh: some 40 000 pieces for a whole country, each a
            // shape of its own took longer to cut into triangles and to
            // send to the graphics card than all else (2026-12-17).
            let mut lines = Lines::new(painter.ctx().pixels_per_point());
            // The wires in their colours, then the faded ones, as near.
            for faded in [false, true] {
                for s in self.squares.iter().filter(|s| window.sees(s.lo, s.hi)) {
                    let Some((_, list)) = &s.coarse else {
                        continue;
                    };
                    for x in list {
                        let look = &self.looks[x.look as usize];
                        let off = look.faded;
                        if off != faded || off && hidden {
                            continue;
                        }
                        let [a, b] = x.ends.map(|p| to_screen([p[0], p[1], 0.0]));
                        let (color, width) = if look.yet {
                            let [r, g, b, _] = look.color.to_srgba_unmultiplied();
                            (egui::Color32::from_rgb(r, g, b), SOLVED_WIDTH)
                        } else {
                            (look.color, look.width)
                        };
                        lines.add(a, b, width, on_each_other(color, x.wires));
                        drawn += 1;
                    }
                }
            }
            out.push(egui::Shape::mesh(lines.mesh));
        } else {
            let shapes = Shapes::of(model, &self.not_calculated);
            for n in self.in_view(window) {
                let i = &self.items[n as usize];
                let look = &self.looks[i.look as usize];
                if look.faded && hidden {
                    continue;
                }
                let Some(points) = shapes.points(i.what) else {
                    continue;
                };
                crate::plan::styled_wire_shapes(
                    &mut out,
                    &crate::plan::on_screen(points, to_screen),
                    &look.pattern,
                    look.arrow,
                    egui::Stroke::new(look.width, look.color),
                );
                drawn += 1;
            }
        }
        let chosen = self.chosen(model, chosen);
        let shapes = Shapes::of(model, &self.not_calculated);
        for n in chosen {
            let i = &self.items[n as usize];
            if !window.sees(i.lo, i.hi) {
                continue;
            }
            let Some(points) = shapes.points(i.what) else {
                continue;
            };
            let look = &self.looks[i.look as usize];
            crate::plan::styled_wire_shapes(
                &mut out,
                &crate::plan::on_screen(points, to_screen),
                &look.pattern,
                look.arrow,
                egui::Stroke::new(4.0, egui::Color32::WHITE),
            );
        }
        #[cfg(test)]
        {
            self.drawn = drawn;
            self.from_afar = from_afar;
        }
        let _ = drawn;
        painter.extend(out);
    }

    /// The wires in view, in the order they are drawn in.
    fn in_view(&self, window: Window) -> Vec<u32> {
        let mut near: Vec<u32> = self
            .squares
            .iter()
            .filter(|s| window.sees(s.lo, s.hi))
            .flat_map(|s| &s.items)
            .copied()
            .filter(|&n| {
                let i = &self.items[n as usize];
                window.sees(i.lo, i.hi)
            })
            .collect();
        near.sort_unstable();
        near
    }

    /// The stretches of the squares in view for `octave` of the scale
    /// (2^octave to twice that, px/m): the wires whose ends lie within
    /// half a pixel of each other's are one, drawn between the ends of
    /// the last of them. A jumper, a pixel long at most, is not drawn.
    fn coarse(&mut self, octave: i32, window: Window) {
        let cell = 0.5 / f64::from(octave + 1).exp2();
        let items = &self.items;
        let make = |s: &mut Square| {
            let mut by: HashMap<([i64; 4], u32), usize> = HashMap::new();
            let mut list: Vec<Option<Stretch>> = Vec::new();
            for &n in &s.items {
                let i = &items[n as usize];
                if matches!(i.what, What::Jumper { .. }) {
                    continue;
                }
                let at = |p: [f64; 2]| p.map(|v| (v / cell).round() as i64);
                let (mut a, mut b) = (at(i.ends[0]), at(i.ends[1]));
                if a > b {
                    std::mem::swap(&mut a, &mut b);
                }
                let wires = match by.insert(([a[0], a[1], b[0], b[1]], i.look), list.len()) {
                    // (In the place of the last: what is drawn over what
                    // stays.)
                    Some(was) => list[was].take().map_or(0, |x| x.wires),
                    None => 0,
                };
                list.push(Some(Stretch {
                    ends: i.ends,
                    look: i.look,
                    wires: wires + 1,
                }));
            }
            s.coarse = Some((octave, list.into_iter().flatten().collect()));
        };
        let mut missing: Vec<&mut Square> = self
            .squares
            .iter_mut()
            .filter(|s| window.sees(s.lo, s.hi) && s.coarse.as_ref().is_none_or(|c| c.0 != octave))
            .collect();
        if missing.len() < 64 {
            missing.into_iter().for_each(make);
            return;
        }
        std::thread::scope(|s| {
            let each = missing.len().div_ceil(threads());
            for part in missing.chunks_mut(each) {
                s.spawn(|| part.iter_mut().for_each(|x| make(x)));
            }
        });
    }

    /// Every wire drawn near in `window` (jumpers left out) is drawn from
    /// afar too: in its colour, between its ends within half a pixel; and
    /// nothing else is (tests). How many wires and how many stretches.
    #[cfg(test)]
    pub fn the_same_from_afar(&mut self, window: Window) -> (usize, usize) {
        let octave = window.scale.log2().floor() as i32;
        self.coarse(octave, window);
        let cell = 0.5 / f64::from(octave + 1).exp2();
        let (mut wires, mut stretches) = (0, 0);
        for s in self.squares.iter().filter(|s| window.sees(s.lo, s.hi)) {
            let (_, list) = s.coarse.as_ref().expect("made above");
            let near = |a: [f64; 2], b: [f64; 2]| {
                (a[0] - b[0]).abs() <= cell && (a[1] - b[1]).abs() <= cell
            };
            let same = |x: &Stretch, i: &Item| {
                let ([a, b], [p, q]) = (x.ends, i.ends);
                x.look == i.look && (near(a, p) && near(b, q) || near(a, q) && near(b, p))
            };
            let here: Vec<&Item> = s
                .items
                .iter()
                .map(|n| &self.items[*n as usize])
                .filter(|i| !matches!(i.what, What::Jumper { .. }))
                .collect();
            for i in &here {
                assert!(
                    list.iter().any(|x| same(x, i)),
                    "a wire drawn near is not drawn from afar: {i:?}"
                );
            }
            for x in list {
                assert!(
                    here.iter().any(|i| same(x, i)),
                    "drawn from afar only: {x:?}"
                );
            }
            // (Each wire counted once: how dark a faded one is drawn.)
            let counted: u32 = list.iter().map(|x| x.wires).sum();
            assert_eq!(counted as usize, here.len());
            wires += here.len();
            stretches += list.len();
        }
        (wires, stretches)
    }

    /// The wires of `chosen`, found again when it changed.
    fn chosen(&mut self, model: &Model, chosen: &[Selection]) -> Vec<u32> {
        if self.selected.0 != chosen {
            let wires: Vec<&Selection> = chosen
                .iter()
                .filter(|x| matches!(x, Selection::Span { .. } | Selection::Jumper(_)))
                .collect();
            let is = |i: &Item| match i.what {
                What::Span { case, shape, span } => model
                    .solved(case as usize)
                    .and_then(|c| c.shapes.get(shape as usize))
                    .is_some_and(|x| is_span(&wires, &x.section, span)),
                What::Faded { section, span } => self
                    .not_calculated
                    .get(section as usize)
                    .is_some_and(|x| is_span(&wires, &x.section, span)),
                What::Jumper { case, jumper } => model
                    .cases
                    .get(case as usize)
                    .and_then(|c| c.jumpers.get(jumper as usize))
                    .is_some_and(|j| {
                        wires
                            .iter()
                            .any(|w| matches!(w, Selection::Jumper(id) if *id == j.jumper))
                    }),
            };
            let found = if wires.is_empty() {
                Vec::new()
            } else {
                (0..self.items.len() as u32)
                    .filter(|&n| is(&self.items[n as usize]))
                    .collect()
            };
            self.selected = (chosen.to_vec(), found);
        }
        self.selected.1.clone()
    }

    /// The first section not calculated a wire of which passes within
    /// `reach` pixels of `at` (a tooltip says why it is faded).
    pub fn faded_at(
        &self,
        model: &Model,
        at: egui::Pos2,
        on_plan: [f64; 2],
        scale: f64,
        reach: f64,
        to_screen: impl Fn([f64; 3]) -> egui::Pos2 + Copy,
    ) -> Option<Arc<crate::worked_part::NotCalculated>> {
        if self.not_calculated.is_empty() {
            return None;
        }
        let by = (reach + 2.0) / scale;
        let window = Window {
            lo: on_plan.map(|v| v - by),
            hi: on_plan.map(|v| v + by),
            scale,
        };
        self.in_view(window).into_iter().find_map(|n| {
            let What::Faded { section, span } = self.items[n as usize].what else {
                return None;
            };
            let drawn = self.not_calculated.get(section as usize)?;
            if model.hide_other_routes && drawn.why == Why::NotWorkedOn {
                return None;
            }
            let pts = crate::plan::on_screen(drawn.spans.get(span as usize)?, to_screen);
            near(&pts, at, reach).then(|| drawn.clone())
        })
    }
}

/// How many threads a list is made with.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get().min(8))
}

/// Whether polyline `pts` passes within `reach` pixels of `at`.
pub fn near(pts: &[egui::Pos2], at: egui::Pos2, reach: f64) -> bool {
    pts.windows(2).any(|w| {
        ohl_core::geometry::distance_to_segment(
            [f64::from(at.x), f64::from(at.y)],
            [f64::from(w[0].x), f64::from(w[0].y)],
            [f64::from(w[1].x), f64::from(w[1].y)],
        ) <= reach
    })
}

fn is_span(chosen: &[&Selection], section: &str, span: u32) -> bool {
    chosen.iter().any(|x| {
        matches!(x, Selection::Span { section: s, span: n }
            if s == section && *n == span as usize)
    })
}

/// The colour of `wires` wires of colour `c` lying on each other: a
/// colour one sees through, as dark as they are together.
fn on_each_other(c: egui::Color32, wires: u32) -> egui::Color32 {
    let a = f32::from(c.a()) / 255.0;
    if wires < 2 || c.a() == 255 || c.a() == 0 {
        return c;
    }
    #[allow(clippy::cast_possible_wrap)]
    let all = 1.0 - (1.0 - a).powi(wires as i32);
    c.gamma_multiply(all / a)
}

/// The solved shapes of every weather case, as the wires are found in them
/// (borrowed: read by several threads at once).
struct Shapes<'a> {
    /// The sections' by case (`None`: not solved).
    sections: Vec<Option<&'a [SectionShape]>>,
    jumpers: Vec<&'a [JumperShape]>,
    not_calculated: &'a [Arc<crate::worked_part::NotCalculated>],
}

impl<'a> Shapes<'a> {
    fn of(model: &'a Model, not_calculated: &'a [Arc<crate::worked_part::NotCalculated>]) -> Self {
        Self {
            sections: (0..model.cases.len())
                .map(|k| model.solved(k).map(|c| c.shapes.as_slice()))
                .collect(),
            jumpers: model.cases.iter().map(|c| c.jumpers.as_slice()).collect(),
            not_calculated,
        }
    }

    /// The points a wire is drawn through.
    fn points(&self, what: What) -> Option<&'a [[f64; 3]]> {
        let points: &'a Vec<[f64; 3]> = match what {
            What::Span { case, shape, span } => {
                &self
                    .sections
                    .get(case as usize)
                    .copied()
                    .flatten()?
                    .get(shape as usize)?
                    .spans
                    .get(span as usize)?
                    .points
            }
            What::Faded { section, span } => self
                .not_calculated
                .get(section as usize)?
                .spans
                .get(span as usize)?,
            What::Jumper { case, jumper } => {
                &self
                    .jumpers
                    .get(case as usize)?
                    .get(jumper as usize)?
                    .points
            }
        };
        (!points.is_empty()).then_some(points)
    }
}

/// What tells a look from the others: its colour, width, dashes, arrow,
/// and whether it is of a wire off the routes worked on.
type LookKey = ([u8; 4], u32, Vec<u64>, Option<bool>, bool);

/// Straight lines as one mesh, their edges soft over a pixel as the
/// application draws a line by itself.
struct Lines {
    /// A pixel, points.
    soft: f32,
    mesh: egui::epaint::Mesh,
}

impl Lines {
    fn new(pixels_per_point: f32) -> Self {
        Self {
            soft: 1.0 / pixels_per_point.max(0.1),
            mesh: egui::epaint::Mesh::default(),
        }
    }

    /// A line from `a` to `b`, `width` points wide; one shorter than a
    /// tenth of a pixel a pixel long, so that it is still seen.
    fn add(&mut self, mut a: egui::Pos2, mut b: egui::Pos2, width: f32, color: egui::Color32) {
        if a.distance(b) < 0.1 * self.soft {
            a.x -= 0.5 * self.soft;
            b = a + egui::vec2(self.soft, 0.0);
        }
        let d = b - a;
        let across = egui::vec2(-d.y, d.x) / d.length();
        let clear = egui::Color32::TRANSPARENT;
        // (Offset, colour) of the rows from one edge to the other; a line
        // thinner than a pixel is fainter instead.
        let rows: &[(f32, egui::Color32)] = if width <= self.soft {
            let c = color.gamma_multiply(width / self.soft);
            &[(-self.soft, clear), (0.0, c), (self.soft, clear)]
        } else {
            let (inner, outer) = (0.5 * (width - self.soft), 0.5 * (width + self.soft));
            &[
                (-outer, clear),
                (-inner, color),
                (inner, color),
                (outer, clear),
            ]
        };
        let first = self.mesh.vertices.len() as u32;
        for (o, c) in rows {
            self.mesh.colored_vertex(a + across * *o, *c);
            self.mesh.colored_vertex(b + across * *o, *c);
        }
        for k in 0..rows.len() as u32 - 1 {
            let n = first + 2 * k;
            self.mesh.add_triangle(n, n + 1, n + 2);
            self.mesh.add_triangle(n + 1, n + 2, n + 3);
        }
    }
}

/// The looks met, each once.
#[derive(Debug, Default)]
struct Looks {
    all: Vec<Look>,
    by: HashMap<LookKey, u32>,
}

impl Looks {
    /// The place of a wire's look: `off` the routes worked on, faded and
    /// 1 px wide (its code and direction kept).
    fn of(
        &mut self,
        off: bool,
        width: f32,
        c: [u8; 3],
        pattern: &[f64],
        arrow: Option<bool>,
    ) -> u32 {
        let (color, width) = if off {
            (faded(), 1.0)
        } else {
            (egui::Color32::from_rgb(c[0], c[1], c[2]), width)
        };
        let key = (
            color.to_array(),
            width.to_bits(),
            pattern.iter().map(|v| v.to_bits()).collect(),
            arrow,
            off,
        );
        *self.by.entry(key).or_insert_with(|| {
            self.all.push(Look {
                color,
                width,
                pattern: pattern.to_vec(),
                arrow,
                faded: off,
                yet: false,
            });
            self.all.len() as u32 - 1
        })
    }

    /// The place of the look of a wire of colour `c` not solved yet: thin
    /// and seen through.
    fn not_yet(&mut self, c: [u8; 3]) -> u32 {
        let color =
            egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], crate::scene::NOT_YET_ALPHA);
        let key = (color.to_array(), 1.0f32.to_bits(), Vec::new(), None, false);
        *self.by.entry(key).or_insert_with(|| {
            self.all.push(Look {
                color,
                width: 1.0,
                pattern: Vec::new(),
                arrow: None,
                faded: false,
                yet: true,
            });
            self.all.len() as u32 - 1
        })
    }
}

/// The colour of what is off the routes worked on.
pub fn faded() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(130, 134, 140, 70)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two faded wires on each other are darker than one.
    #[test]
    fn faded_wires_on_each_other_add_up() {
        let [one, two, many] = [1, 2, 40].map(|n| on_each_other(faded(), n).a());
        assert!(
            one == 70 && two > 110 && two < 130 && many > 250,
            "{one} {two} {many}"
        );
        assert_eq!(on_each_other(egui::Color32::RED, 9), egui::Color32::RED);
    }
}

#[cfg(test)]
mod lines_tests {
    use super::*;

    /// A line of the mesh: its colour over its width, clear half a pixel
    /// beside it; one thinner than a pixel fainter; a point still drawn.
    #[test]
    fn a_line_of_the_mesh_is_as_wide_as_asked() {
        let mut l = Lines::new(2.0);
        let c = egui::Color32::from_rgb(200, 100, 50);
        let (a, b) = (egui::pos2(0.0, 0.0), egui::pos2(10.0, 0.0));
        l.add(a, b, 2.0, c);
        let rows: Vec<(f32, egui::Color32)> = l
            .mesh
            .vertices
            .iter()
            .step_by(2)
            .map(|v| (v.pos.y, v.color))
            .collect();
        let clear = egui::Color32::TRANSPARENT;
        assert_eq!(rows, [(-1.25, clear), (-0.75, c), (0.75, c), (1.25, clear)]);
        assert_eq!(l.mesh.indices.len(), 18);
        let mut l = Lines::new(1.0);
        l.add(a, b, 0.5, c);
        assert_eq!(l.mesh.vertices.len(), 6);
        assert_eq!(l.mesh.vertices[2].color, c.gamma_multiply(0.5));
        let mut l = Lines::new(1.0);
        l.add(a, a, 1.0, c);
        assert!((l.mesh.calc_bounds().width() - 1.0).abs() < 1e-6);
        assert!(l.mesh.is_valid());
    }
}
