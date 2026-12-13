// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Plan detail insets** on the profile sheets (roadmap O26 item 5's
//! second half): a sheet annotation of shape [`Shape::Detail`] — two
//! opposite corners on the paper (its box) and the place it shows in the
//! sheet's plan (its third point, by station and offset), its text
//! [`Detail`] (what it shows, at what scale, how turned, its label) —
//! drawn here on the sheet holding its place:
//!
//! - **A window of the true plan** around the place, at the inset's own
//!   scale (1:100 to 1:2000; 1:500 unless chosen), through the same
//!   mapping as the sheets' true plan ([`crate::true_plan::Turn`]): the
//!   place at the window's middle, **turned as the sheet's true plan**
//!   (the sheet's chord along the paper; whether the sheet's own plan is
//!   straightened or true) **or north up**, as chosen. The project's
//!   drawings and orthophotos under it, then what the plan holds (the axis
//!   with its station ticks, the corridor's edges, isoclearance lines,
//!   wires, structures with their names, markers, LiDAR points); what
//!   leaves the window is **cut at its frame** (an inset is a window).
//! - **Its frame, title, scale and north arrow**: a title row over the
//!   window (its label and what it shows, the scale at the right), a
//!   north arrow at the window's top right (always), a graphic scale at
//!   its bottom left, all on a white ground as large as its box (the
//!   sheet under it does not show through; DXF R12 cannot fill and says
//!   so).
//! - **Its mark on the sheet's plan**: the window's outline where it lies
//!   in the sheet's plan (straightened or true), dashed, with the inset's
//!   label, cut at the plan panel.
//! - **What it shows**: a structure, by its id — the inset follows it (its
//!   current position; on the sheet holding it now) — or a point picked
//!   in the plan (by station and offset; a crossing, too: the line holds
//!   no crossing objects yet). It is drawn **from the current data**, never
//!   from a copy: a place that no longer exists (a structure deleted or
//!   renamed, a text that does not read) shows **NOT AVAILABLE** and why
//!   in the box and in the sheet's warnings, never an empty window; a
//!   point the route no longer reaches is on no sheet, said as every
//!   annotation no sheet shows.

use std::sync::Arc;

use ohl_line::route::point_at;

use crate::annotation::{Shape, SheetAnnotation, SheetPlace, SheetPoint};
use crate::model::{Anchor, Clip, Color, Fill, Item, Layer, Path, Pen, Text};
use crate::true_plan::{PlanTurn, Turn};
use crate::{Options, RouteDrawing};

/// The scale of a detail inset when none is given (1:500).
pub const DEFAULT_SCALE: f64 = 500.0;

/// The scales offered (the denominators); any from
/// [`SCALES_ALLOWED`] may be given.
pub const SCALES: [f64; 6] = [100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0];

/// The scales a detail inset may take (the denominators).
pub const SCALES_ALLOWED: std::ops::RangeInclusive<f64> = 10.0..=10_000.0;

/// The colour of what an inset says about itself (not available).
pub const WARN_COLOR: Color = crate::inset::WARN_COLOR;

/// The smallest window an inset draws into, mm (each way).
pub const MIN_WINDOW_MM: f64 = 10.0;

/// What a detail inset shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A structure of the route, by its id: the inset follows it.
    Structure(String),
    /// The point picked in the plan (the inset's third point).
    Point,
}

/// How a detail inset is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Turned {
    /// As the sheet's true plan: the sheet's chord along the paper.
    #[default]
    Sheet,
    /// North up.
    North,
}

/// A detail inset's text as kept, read: `at=structure:<id>` or
/// `at=point`, `scale=<denominator>`, `label=<text>`, `turn=sheet` or
/// `turn=north`, separated by `;` (`at` needed; the others: 1:500, no
/// label, as the sheet).
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    /// What it shows.
    pub target: Target,
    /// Its scale's denominator (500: 1:500).
    pub scale: f64,
    /// Its label (written in its title and at its mark; may be empty).
    pub label: String,
    /// How it is turned.
    pub turned: Turned,
}

impl Detail {
    /// A detail of `target` at 1:500, turned as the sheet, no label.
    pub fn new(target: Target) -> Self {
        Self {
            target,
            scale: DEFAULT_SCALE,
            label: String::new(),
            turned: Turned::Sheet,
        }
    }

    /// Read from its text (why not: in words).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut target = None;
        let mut d = Self::new(Target::Point);
        for part in text.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let Some((key, value)) = part.split_once('=') else {
                return Err(format!("\"{part}\" is not key=value"));
            };
            let value = value.trim();
            match key.trim() {
                "at" => {
                    target = Some(match value {
                        "point" => Target::Point,
                        v => match v.strip_prefix("structure:").map(str::trim) {
                            Some(id) if !id.is_empty() => Target::Structure(id.to_owned()),
                            _ => {
                                return Err(format!("at=\"{v}\" (structure:<id> or point wanted)"));
                            }
                        },
                    });
                }
                "scale" => {
                    let v = value.trim_start_matches("1:").trim();
                    d.scale = v
                        .parse::<f64>()
                        .ok()
                        .filter(|s| SCALES_ALLOWED.contains(s))
                        .ok_or_else(|| {
                            format!(
                                "scale \"{value}\" (1:{} to 1:{} wanted)",
                                SCALES_ALLOWED.start(),
                                SCALES_ALLOWED.end()
                            )
                        })?;
                }
                "label" => d.label = value.to_owned(),
                "turn" => {
                    d.turned = match value {
                        "sheet" | "" => Turned::Sheet,
                        "north" => Turned::North,
                        v => return Err(format!("turn=\"{v}\" (sheet or north wanted)")),
                    }
                }
                // Keys of later versions: read past.
                _ => {}
            }
        }
        d.target = target.ok_or("no at=… (what it shows)")?;
        Ok(d)
    }

    /// Its text as kept.
    pub fn key(&self) -> String {
        let at = match &self.target {
            Target::Structure(id) => format!("structure:{id}"),
            Target::Point => "point".to_owned(),
        };
        let mut out = format!(
            "at={at};scale={}",
            crate::template::format_number(self.scale, "")
        );
        let label = clean_label(&self.label);
        if !label.is_empty() {
            out.push_str(&format!(";label={label}"));
        }
        if self.turned == Turned::North {
            out.push_str(";turn=north");
        }
        out
    }

    /// Its scale in words: `1:500`.
    pub fn scale_text(&self) -> String {
        format!("1:{}", crate::template::format_number(self.scale, ""))
    }

    /// What it shows in words: `structure T3`, `the point picked`.
    pub fn what(&self) -> String {
        match &self.target {
            Target::Structure(id) => format!("structure {id}"),
            Target::Point => "the point picked".to_owned(),
        }
    }

    /// Its name: `Detail A` (no label: `Detail`).
    pub fn name(&self) -> String {
        let label = clean_label(&self.label);
        if label.is_empty() {
            "Detail".to_owned()
        } else {
            format!("Detail {label}")
        }
    }
}

/// A label as kept: one line, without `;` (the text's separator), trimmed.
pub fn clean_label(label: &str) -> String {
    label
        .lines()
        .next()
        .unwrap_or("")
        .replace(';', ",")
        .trim()
        .to_owned()
}

/// Where a detail inset's place is now: distance along the route and
/// offset, m, and the ground point (x, y).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Located {
    /// Distance along the route, m.
    pub along: f64,
    /// Offset from the axis, m (right positive).
    pub offset: f64,
    /// The ground point (x, y), m.
    pub xy: [f64; 2],
}

/// Where detail inset `a` (its text read: `detail`) shows on route `d`
/// now (why not: in words, said as NOT AVAILABLE).
pub fn locate(d: &RouteDrawing, a: &SheetAnnotation, detail: &Detail) -> Result<Located, String> {
    match &detail.target {
        Target::Structure(id) => d
            .structures
            .iter()
            .find(|m| &m.id == id)
            .map(|m| Located {
                along: m.station,
                offset: m.offset,
                xy: m.xy,
            })
            .ok_or_else(|| {
                format!(
                    "structure {id} is not on this route's sheets (deleted, renamed or moved \
                     away)"
                )
            }),
        Target::Point => {
            let Some(SheetPoint::Plan { along, offset, .. }) = a.points.get(2) else {
                return Err("its place is not in the plan".into());
            };
            if d.centreline.len() < 2 || *along < -1e-6 || *along > d.length + 1e-6 {
                return Err(format!(
                    "its point at {:.1} m along the route lies beyond the route's ends (0 to \
                     {:.1} m)",
                    along, d.length
                ));
            }
            let p = point_at(&d.centreline, *along, *offset);
            Ok(Located {
                along: *along,
                offset: *offset,
                xy: [p[0], p[1]],
            })
        }
    }
}

/// The detail insets of `list` on route `d` showing a structure that
/// stands on it, each with the distance along the route where it stands
/// now ([`SheetPlace::followed`]).
pub fn follow(d: &RouteDrawing, list: &[SheetAnnotation]) -> Vec<(String, f64)> {
    list.iter()
        .filter(|a| a.shape == Shape::Detail && a.route() == d.route)
        .filter_map(|a| {
            let detail = Detail::parse(&a.text).ok()?;
            matches!(detail.target, Target::Structure(_))
                .then(|| locate(d, a, &detail).ok())
                .flatten()
                .map(|l| (a.id.clone(), l.along))
        })
        .collect()
}

/// Gives `place` (a sheet of route `d`) what the detail insets of `list`
/// need: the route's structures and where the insets showing one are
/// now.
pub(crate) fn prepare(place: &mut SheetPlace, d: &RouteDrawing, list: &[SheetAnnotation]) {
    place.structures = d
        .structures
        .iter()
        .map(|m| (m.id.clone(), m.station, m.offset))
        .collect();
    place.followed = follow(d, list);
}

/// The direction along the paper of the true plan of the sheet `place`
/// (its turn's; the plan straightened: its chord's, as the true plan
/// would turn it).
fn sheet_along(d: &RouteDrawing, place: &SheetPlace) -> [f64; 2] {
    match &place.turn {
        Some(t) => t.turn.along,
        None => {
            PlanTurn::of_stretch(
                Arc::new(d.centreline.clone()),
                (place.from, place.to),
                (0.0, 1.0),
                0.0,
                1.0,
            )
            .turn
            .along
        }
    }
}

/// A line of the inset.
fn line(layer: Layer, points: Vec<[f64; 2]>, closed: bool, pen: &Pen) -> Item {
    Item::Path(Path {
        layer,
        points,
        closed,
        pen: pen.clone(),
        title: None,
    })
}

/// A text of the inset.
fn text(at: [f64; 2], size: f64, anchor: Anchor, bold: bool, color: Color, t: &str) -> Item {
    Item::Text(Text {
        layer: Layer::Detail,
        at,
        text: t.to_owned(),
        size,
        anchor,
        bold,
        color,
    })
}

/// The window's outline (`rect` on paper, mm, of the inset's `turn`) in
/// the sheet's plan of `place`, on paper: each side in eight pieces (the
/// straightened plan bends it where the route bends); none: the sheet
/// draws no plan.
fn mark_outline(
    d: &RouteDrawing,
    place: &SheetPlace,
    turn: &Turn,
    rect: [f64; 4],
) -> Option<Vec<[f64; 2]>> {
    place.plan.as_ref()?;
    let [x, y, w, h] = rect;
    let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    let n = 8;
    let mut out = Vec::with_capacity(4 * n);
    for k in 0..4 {
        let (p, q) = (corners[k], corners[(k + 1) % 4]);
        for i in 0..n {
            let t = i as f64 / n as f64;
            let g = turn.ground([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            let at = match &place.turn {
                Some(st) => st.turn.paper(g),
                None => {
                    let (along, offset) =
                        ohl_line::route::project(&d.centreline, [g[0], g[1], 0.0]);
                    place.to_paper(&SheetPoint::Plan {
                        route: place.route.clone(),
                        along,
                        offset,
                    })?
                }
            };
            out.push(at);
        }
    }
    Some(out)
}

/// Draws the detail insets of `list` the sheet `place` of route `d`
/// shows into `items` (over the sheet; [`prepare`] done); the warnings.
pub(crate) fn draw(
    items: &mut Vec<Item>,
    d: &RouteDrawing,
    o: &Options,
    place: &SheetPlace,
    list: &[SheetAnnotation],
) -> Vec<String> {
    let mut warnings = Vec::new();
    let t = &o.template;
    let pen = t.pen(Layer::Detail, Pen::new(Color::BLACK, 0.35));
    let thin = Pen {
        width: (pen.width * 0.6).max(0.13),
        ..pen.clone()
    };
    let text_color = Color::hex_or_black(&t.text.colour);
    for a in list
        .iter()
        .filter(|a| a.shape == Shape::Detail && place.shows(a))
    {
        let Some(b) = a.table_box() else {
            continue;
        };
        let size = a.text_size();
        let parsed = Detail::parse(&a.text);
        let name = parsed
            .as_ref()
            .map_or_else(|_| "Detail".to_owned(), Detail::name);
        // The white ground, the box, the title row.
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let row = 1.7 * size;
        items.push(Item::Fill(Fill::rect(
            Layer::Detail,
            [b[0], b[1], w, h],
            crate::inset::GROUND,
        )));
        let window = [b[0], b[1] + row, w, h - row];
        let mut title = name.clone();
        if let Ok(detail) = &parsed {
            title.push_str(&format!(": {}", detail.what()));
        }
        let scale_text = parsed.as_ref().map(Detail::scale_text).unwrap_or_default();
        let room = (w - crate::pdf::text_width(&scale_text, 0.8 * size, false) - 3.0).max(1.0);
        let (fitted, title) = crate::furniture::fit_line(&title, size, true, room);
        items.push(text(
            [b[0] + 1.0, b[1] + 1.25 * size],
            fitted,
            Anchor::Start,
            true,
            text_color,
            &title,
        ));
        items.push(text(
            [b[2] - 1.0, b[1] + 1.25 * size],
            0.8 * size,
            Anchor::End,
            false,
            text_color,
            &scale_text,
        ));
        // Where it shows, or why not.
        let located = parsed
            .as_ref()
            .map_err(|e| format!("its text does not read: {e}"));
        let located = located.and_then(|detail| locate(d, a, detail).map(|l| (detail, l)));
        let fits = window[2] >= MIN_WINDOW_MM && window[3] >= MIN_WINDOW_MM;
        match located {
            Err(why) => {
                not_available(items, window, size, &why);
                warnings.push(format!(
                    "{name} ({}): NOT AVAILABLE — {why}; choose another place (Edit… on the \
                     Sheet preview) or delete it",
                    a.id
                ));
            }
            Ok(_) if !fits => {
                let why = format!(
                    "its box is too small to show a window (at least {MIN_WINDOW_MM:.0} mm each \
                     way under its title)"
                );
                not_available(items, window, size, &why);
                warnings.push(format!("{name} ({}): {why}: make it larger", a.id));
            }
            Ok((detail, at)) => {
                let k = 1000.0 / detail.scale;
                let turn = Turn {
                    origin: at.xy,
                    along: match detail.turned {
                        Turned::Sheet => sheet_along(d, place),
                        Turned::North => [1.0, 0.0],
                    },
                    centre: [window[0] + 0.5 * window[2], window[1] + 0.5 * window[3]],
                    k,
                };
                let reach = 0.5 * window[2].hypot(window[3]) / k + at.offset.abs();
                items.push(crate::layout::plan_window(
                    d,
                    o,
                    PlanTurn {
                        turn,
                        centre: Arc::new(d.centreline.clone()),
                    },
                    window,
                    (at.along - reach, at.along + reach),
                ));
                // The north arrow at the window's top right, the scale at
                // its bottom left: over the window as on the sheet's plan,
                // no white under them (it would hide what the window shows
                // there without a word).
                let mut furniture = Vec::new();
                let arrow = (0.18 * window[2].min(window[3])).clamp(4.0, t.north_arrow.size.0);
                let dir = turn.north();
                let r = 0.5 * arrow + 4.0;
                let mid = [window[0] + window[2] - r, window[1] + r];
                let foot = [mid[0] - dir[0] * 0.5 * arrow, mid[1] - dir[1] * 0.5 * arrow];
                crate::furniture::north_arrow(&mut furniture, foot, dir, arrow, Layer::Detail);
                let bar = crate::layout::round_length(0.4 * window[2], k);
                if bar * k >= 8.0 && window[3] >= 20.0 {
                    let at = [window[0] + 3.0, window[1] + window[3] - 4.0];
                    crate::furniture::scale_bar(&mut furniture, at, bar, k, &detail.scale_text());
                }
                for item in &mut furniture {
                    if let Item::Path(p) = item {
                        p.layer = Layer::Detail;
                    } else if let Item::Text(x) = item {
                        x.layer = Layer::Detail;
                    }
                }
                items.extend(furniture);
                // The mark on the sheet's plan.
                match mark_outline(d, place, &turn, window) {
                    Some(outline) => {
                        let rect = place
                            .plan
                            .as_ref()
                            .map(|(p, ..)| p.rect)
                            .unwrap_or_default();
                        let top_left = outline
                            .iter()
                            .copied()
                            .min_by(|p, q| (p[0] + p[1]).total_cmp(&(q[0] + q[1])))
                            .unwrap_or_default();
                        let label = clean_label(&detail.label);
                        let mut mark = vec![line(
                            Layer::Detail,
                            outline.clone(),
                            true,
                            &pen.clone().dashed("2 1"),
                        )];
                        mark.push(text(
                            [top_left[0], top_left[1] - 0.8],
                            size,
                            Anchor::Start,
                            true,
                            text_color,
                            if label.is_empty() { "Detail" } else { &label },
                        ));
                        let seen = outline.iter().any(|p| crate::model::inside(*p, rect));
                        if !seen {
                            warnings.push(format!(
                                "{name} ({}): its place lies outside this sheet's plan panel \
                                 (its mark is not seen): a taller plan panel or a wider line \
                                 width shows it",
                                a.id
                            ));
                        }
                        items.push(Item::Clip(Clip { rect, items: mark }));
                    }
                    None => warnings.push(format!(
                        "{name} ({}): the sheet draws the profile alone, its place is not \
                         marked",
                        a.id
                    )),
                }
            }
        }
        // The frame over it all: the box and the title row's line.
        items.push(line(
            Layer::Detail,
            vec![[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]],
            true,
            &pen,
        ));
        items.push(line(
            Layer::Detail,
            vec![[b[0], b[1] + row], [b[2], b[1] + row]],
            false,
            &thin,
        ));
    }
    warnings
}

/// NOT AVAILABLE and why, in `window`, in red.
fn not_available(items: &mut Vec<Item>, window: [f64; 4], size: f64, why: &str) {
    let mut y = window[1] + 2.0 + size;
    items.push(text(
        [window[0] + 2.0, y],
        size,
        Anchor::Start,
        true,
        WARN_COLOR,
        "NOT AVAILABLE",
    ));
    for l in crate::furniture::wrap(why, 0.8 * size, false, (window[2] - 4.0).max(5.0)) {
        y += 1.4 * size;
        if y > window[1] + window[3] {
            break;
        }
        items.push(text(
            [window[0] + 2.0, y],
            0.8 * size,
            Anchor::Start,
            false,
            WARN_COLOR,
            &l,
        ));
    }
}
