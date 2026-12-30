// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The report of the vegetation and danger trees (roadmap O34 part 10): the
//! work sites of the vegetation check (Checks › Vegetation, `ohl lidar
//! vegetation`) with **a cross-section to scale at the worst point of
//! each**, and always the **questionable trees**, whose fall could not be
//! checked.
//!
//! The findings, the sites and the margins are the check's own
//! ([`ohl_clearance::vegetation`], [`ohl_clearance::work_sites`]). What a
//! drawing shows is found by that same check, run on the one point against
//! the wires' positions ([`drawn`]).

use std::fmt::Write as _;
use std::sync::Arc;

use ohl_clearance::fall::Tree;
use ohl_clearance::positions::Positions;
use ohl_clearance::vegetation::{VegPoint, VegetationCheck, VegetationParams};
use ohl_clearance::work_sites::{self, Finding, Findings, SpanName, WorkSite, WorkSites};
use ohl_clearance::written::decimals;
use ohl_clearance::zone_cut::MAX_CUTS;
use ohl_document::{Column, Document, Flag, Judgement, LongTable, Rows, Sheet, Table};
use ohl_line::{Line, Point};
use ohl_terrain::Terrain;

use crate::figure::{Frame, Labels, Style, ZONE_STYLE, around, found_words, not_drawn};
use crate::{Report, fmt, gis, out_of_date, warns};

/// What the drawing of a point shows beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zone {
    /// It grows in: the distance to the wire, and the one asked for with
    /// the growth and the buffer, m.
    Radial {
        /// To the wire's surface.
        found: f64,
        /// Asked for.
        required: f64,
    },
    /// It grows in by a rectangle: half its width and half its height with
    /// the growth and the buffer, m.
    Rectangle {
        /// Half its width.
        across: f64,
        /// Half its height.
        up: f64,
    },
    /// It falls in.
    Fall {
        /// The tree, grown.
        tree: Tree,
        /// The allowance A, m.
        allowance: f64,
        /// The ground stops its trunk before it points at the wire.
        rests: bool,
    },
}

/// The worst point of a work site as its drawing shows it: in the vertical
/// plane through the point and the wire point the check found.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeCut {
    /// The point (a tree's top as measured).
    pub point: Point,
    /// The ground under it (none: not known).
    pub base: Option<f64>,
    /// The wire point (its centre line).
    pub wire: Point,
    /// The wire's size round it, m.
    pub outer: f64,
    /// The wire's weather case and position.
    pub position: String,
    /// Its margin, m (the check's).
    pub margin: f64,
    /// What it is held against.
    pub zone: Zone,
    /// The ground along the plane: across from the point towards the wire,
    /// and its height.
    pub ground: Vec<Vec<[f64; 2]>>,
}

impl TreeCut {
    /// The wire's distance from the point in plan, m.
    fn across(&self) -> f64 {
        (self.wire[0] - self.point[0]).hypot(self.wire[1] - self.point[1])
    }

    /// The half width drawn on each side: before the point, beyond it.
    fn sides(&self) -> (f64, f64) {
        let u = self.across();
        let reach = match self.zone {
            Zone::Radial { required, .. } => required + self.outer,
            Zone::Rectangle { across, .. } => across + self.outer,
            Zone::Fall { tree, .. } => 0.3 * tree.length,
        };
        match self.zone {
            // (Room for the point's words beside the trunk.)
            Zone::Fall {
                tree, allowance, ..
            } => {
                let beyond = tree.root + tree.length + allowance + self.outer;
                (reach + 2.0, (u + 3.0).max(beyond) + 2.0)
            }
            _ => ((reach - u).max(3.0) + 2.0, u + reach + 2.0),
        }
    }

    fn of(
        p: &VegPoint,
        falls: bool,
        positions: &Positions,
        params: &VegetationParams,
        kv: Option<f64>,
        ground: Option<&Terrain>,
    ) -> Option<Self> {
        let k = if falls { p.fall_position } else { p.position }?;
        let shape = &positions.positions.get(k)?.shape;
        let (wire, margin) = if falls {
            (p.fall_point?, p.fall_margin?)
        } else {
            (
                p.rectangle.map_or(p.wire_point, |r| r.at),
                p.grow_margin(params),
            )
        };
        let more = params.growth() + params.buffer;
        let d = |a: Point, b: Point| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
        let base = p.height.map(|h| p.point[2] - h);
        let (zone, outer) = match (falls, &params.rectangle) {
            (true, _) => {
                let foot = [p.point[0], p.point[1], base?];
                let tree = Tree::new(foot, p.height? + params.growth(), params.root_ball);
                let allowance = params
                    .allowance_by_voltage
                    .as_ref()
                    .map_or(params.fall_allowance, |r| r.at_or_last(kv.unwrap_or(0.0)));
                let (rho, zeta, _) = tree.plane(wire);
                let to_wire = (rho - tree.root).hypot(zeta);
                let whole = shape.off_surface(to_wire) - tree.length - allowance;
                let zone = Zone::Fall {
                    tree,
                    allowance,
                    rests: margin > whole + 0.01,
                };
                (zone, shape.outer())
            }
            (false, Some(r)) => {
                let kv = kv.unwrap_or(0.0);
                let zone = Zone::Rectangle {
                    across: r.across.at_or_last(kv) + more,
                    up: r.up.at_or_last(kv) + more,
                };
                (zone, shape.outer())
            }
            (false, None) => {
                let zone = Zone::Radial {
                    found: p.distance,
                    required: p.required + more,
                };
                // (Of a bundle the nearest subconductor: no size beyond
                // the distance the check found.)
                (zone, (d(p.point, wire) - p.distance).max(0.0))
            }
        };
        let mut out = Self {
            point: p.point,
            base,
            wire,
            outer,
            position: positions.describe(k),
            margin,
            zone,
            ground: Vec::new(),
        };
        if let Some(t) = ground {
            let u = out.across();
            let dir = if u > 0.0 {
                [(wire[0] - p.point[0]) / u, (wire[1] - p.point[1]) / u]
            } else {
                [1.0, 0.0]
            };
            let (before, beyond) = out.sides();
            let at = |s: f64| [p.point[0] + s * dir[0], p.point[1] + s * dir[1]];
            let along = |g: Point| (g[0] - p.point[0]) * dir[0] + (g[1] - p.point[1]) * dir[1];
            out.ground = t
                .profile(at(-before), at(beyond))
                .into_iter()
                .map(|piece| piece.iter().map(|g| [along(g.point), g.point[2]]).collect())
                .filter(|p: &Vec<_>| p.len() >= 2)
                .collect();
        }
        Some(out)
    }
}

/// The worst finding of a site, and whether it falls in rather than grows
/// in.
fn worst_of(site: &WorkSite, findings: &dyn Findings) -> Option<(usize, bool)> {
    let &i = site.findings.first()?;
    let f = findings.get(i)?;
    let of = |m: Option<f64>| m.unwrap_or(f64::INFINITY);
    Some((i, of(f.fall) < of(f.grow)))
}

/// The spans of `positions` the worst findings of the sites are found
/// against: those a run with more ice on single spans needs them of again
/// ([`ohl_clearance::positions::add_unbalanced_ice`]).
pub fn spans_drawn(
    findings: &dyn Findings,
    sites: &WorkSites,
    names: &[SpanName],
    positions: &Positions,
) -> Vec<usize> {
    let mut out: Vec<usize> = (sites.sites.iter().take(MAX_CUTS))
        .filter_map(|s| {
            let f = findings.get(worst_of(s, findings)?.0)?;
            let n = names.get(f.span as usize)?;
            positions.span_of(&n.section, n.span)
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Per site the worst point's drawing (none: past the [`MAX_CUTS`] worst
/// sites, or not found again against `positions`), found by the check
/// itself: `positions`, `params` and `ground` as it was run with.
///
/// Expected cost: that of the check for one point a site.
pub fn drawn(
    findings: &dyn Findings,
    sites: &WorkSites,
    names: &[SpanName],
    positions: &Arc<Positions>,
    params: &VegetationParams,
    ground: Option<&Terrain>,
) -> Vec<Option<TreeCut>> {
    let taken: Vec<Option<(usize, bool)>> = (sites.sites.iter().take(MAX_CUTS))
        .map(|s| worst_of(s, findings))
        .collect();
    let mut classes: Vec<u8> = (taken.iter().flatten().map(|t| findings.at(t.0).class)).collect();
    classes.sort_unstable();
    classes.dedup();
    let params = VegetationParams {
        keep: taken.len().max(1),
        keep_all: false,
        ..params.clone()
    };
    let mut check =
        VegetationCheck::with_positions(Arc::clone(positions), &classes, params.clone());
    for (i, _) in taken.iter().flatten() {
        let f = findings.at(*i);
        check.visit(ground, f.point[0], f.point[1], f.point[2], f.class);
    }
    let results = check.finish();
    let mut out: Vec<Option<TreeCut>> = (taken.iter())
        .map(|t| {
            let (i, falls) = (*t)?;
            let f = findings.at(i);
            let n = names.get(f.span as usize)?;
            let k = positions.span_of(&n.section, n.span)?;
            let p = (results.get(k)?.worst.iter())
                .find(|p| p.point == f.point && p.class == f.class)?;
            let cut = TreeCut::of(
                p,
                falls,
                positions,
                &params,
                positions.spans[k].wire.kv(),
                ground,
            )?;
            // (Another margin than the finding's: not its drawing.)
            let own = if falls { f.fall } else { f.grow }?;
            ((cut.margin - own).abs() < 1e-3).then_some(cut)
        })
        .collect();
    out.resize(sites.sites.len(), None);
    out
}

/// A vegetation point whose fall was not checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Questionable {
    /// The point.
    pub point: Point,
    /// Its class.
    pub class: u8,
    /// The span it is nearest to in plan.
    pub near: SpanName,
    /// How far, m.
    pub distance: f64,
    /// Why it has no tree base.
    pub why: String,
}

/// What the report is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line.
    pub line: &'a Line,
    /// Every finding of the run.
    pub findings: &'a dyn Findings,
    /// Their work sites.
    pub sites: &'a WorkSites,
    /// The spans the findings are numbered by.
    pub names: &'a [SpanName],
    /// Per site its drawing ([`drawn`]; shorter: none).
    pub drawn: &'a [Option<TreeCut>],
    /// The questionable points listed, the nearest first.
    pub questionable: &'a [Questionable],
    /// How many there are.
    pub questionable_points: u64,
    /// The check's settings.
    pub params: &'a VegetationParams,
    /// The checks have a ground surface.
    pub has_ground: bool,
    /// How many vegetation points were read.
    pub points: u64,
    /// The weather cases checked.
    pub cases: &'a [String],
    /// The classes' names.
    pub classes: &'a [(u8, String)],
    /// What the run says.
    pub notes: &'a [String],
    /// Where the run comes from, in words.
    pub source: &'a str,
    /// What changed since it ran (none: nothing).
    pub stale: Option<&'a str>,
    /// The sections it had not checked whole when it ended early, none of
    /// them in the findings; its notes say why it ended.
    pub unchecked: &'a [gis::Unchecked],
    /// How many sections it was run on.
    pub sections: usize,
}

impl Inputs<'_> {
    /// The falling trees were checked.
    fn falls(&self) -> bool {
        self.params.fall_in && self.has_ground
    }

    fn class(&self, class: u8) -> String {
        class_words(self.classes, class)
    }

    fn margin(&self, i: Option<usize>, of: fn(&Finding) -> Option<f64>) -> Option<f64> {
        i.and_then(|i| self.findings.get(i)).and_then(|f| of(&f))
    }

    fn cut(&self, site: usize) -> Option<&TreeCut> {
        self.drawn.get(site)?.as_ref()
    }
}

/// A class by its number and its name.
fn class_words(classes: &[(u8, String)], class: u8) -> String {
    (classes.iter().find(|c| c.0 == class))
        .map_or_else(|| class.to_string(), |c| format!("{class} {}", c.1))
}

/// The work sites, the worst first.
fn sites_table(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![
        Column::num("Site"),
        Column::text("Spans"),
        Column::num("Points"),
        Column::num("Grow in"),
        Column::num("Fall in"),
        Column::num("Worst grow-in margin (m)"),
        Column::num("Worst fall-in margin (m)"),
        Column::num("Length (m)"),
        Column::num("Width (m)"),
        Column::num("Area (m²)"),
        Column::num("Middle x"),
        Column::num("Middle y"),
        Column::text("Drawing"),
    ]);
    for (k, s) in inp.sites.sites.iter().enumerate() {
        t.row_flagged(
            vec![
                (k + 1).to_string(),
                work_sites::spans_words(s, inp.names),
                s.points.to_string(),
                s.grow_in.to_string(),
                s.fall_in.to_string(),
                margin(inp.margin(s.worst_grow, |f| f.grow)),
                margin(inp.margin(s.worst_fall, |f| f.fall)),
                fmt(s.length, 1),
                fmt(s.width, 1),
                fmt(s.area, 0),
                fmt(s.centre[0], 1),
                fmt(s.centre[1], 1),
                if inp.cut(k).is_some() { "yes" } else { "" }.into(),
            ],
            true,
        );
    }
    t
}

/// What of a run the report keeps: the table "points" and the layers are
/// written from it when they are asked for, not held as text beside it
/// (2026-12-28; a row of text took some 450 bytes, a finding here some 20).
pub struct Kept {
    /// Every finding of the run.
    pub findings: Arc<dyn Findings + Send>,
    /// Their work sites.
    pub sites: Arc<WorkSites>,
    /// The spans the findings are numbered by.
    pub names: Arc<Vec<SpanName>>,
    /// The classes' names.
    pub classes: Vec<(u8, String)>,
    /// The sections not checked, where the run ended early.
    pub unchecked: Vec<gis::Unchecked>,
}

impl Report {
    /// The danger tree report with every point of every site: the table
    /// "points" (first of its other tables) and the layers, each made from
    /// `kept` when it is read.
    ///
    /// Expected cost: linear in the sites.
    pub fn with_points(mut self, kept: Kept, questionable: &[Questionable]) -> Self {
        let trees: Vec<(Point, u8, String)> = (questionable.iter())
            .map(|q| (q.point, q.class, q.why.clone()))
            .collect();
        self.layers = Some(gis::Layers::Read(Arc::new(Places {
            findings: Arc::clone(&kept.findings),
            sites: Arc::clone(&kept.sites),
            names: Arc::clone(&kept.names),
            trees,
            unchecked: kept.unchecked.clone(),
        })));
        self.others.insert(0, ("points", points_table(kept)));
        self
    }
}

/// What the layers are read from.
struct Places {
    findings: Arc<dyn Findings + Send>,
    sites: Arc<WorkSites>,
    names: Arc<Vec<SpanName>>,
    trees: Vec<(Point, u8, String)>,
    unchecked: Vec<gis::Unchecked>,
}

impl gis::Source for Places {
    fn layers(&self) -> gis::Written<'_> {
        gis::vegetation_layers(&gis::Vegetation {
            findings: &*self.findings,
            sites: &self.sites,
            names: &self.names,
            questionable: &self.trees,
            unchecked: &self.unchecked,
        })
    }
}

/// The rows of the table "points": every finding, by site, the worst first.
struct Points {
    kept: Kept,
    /// Per site the row its findings begin at.
    first: Vec<usize>,
    count: usize,
}

impl Points {
    /// The site of a row (its place) and the finding there.
    fn at(&self, row: usize) -> (usize, Finding) {
        let site = self.first.partition_point(|&f| f <= row) - 1;
        let i = self.kept.sites.sites[site].findings[row - self.first[site]];
        (site, self.kept.findings.at(i))
    }

    /// The text of a finding of a site in a column.
    fn text(&self, site: usize, f: &Finding, column: usize) -> String {
        match column {
            0 => (site + 1).to_string(),
            1 => f.kind().into(),
            2 => (self.kept.names.get(f.span as usize)).map_or_else(String::new, SpanName::words),
            3 => class_words(&self.kept.classes, f.class),
            4..=6 => fmt(f.point[column - 4], 2),
            7 => margin(f.grow),
            _ => margin(f.fall),
        }
    }
}

impl Rows for Points {
    fn count(&self) -> usize {
        self.count
    }

    /// (A finding is one: every row is beyond its limit.)
    fn flag(&self, _: usize) -> Flag {
        Flag::Beyond
    }

    fn cell(&self, row: usize, column: usize) -> String {
        let (site, f) = self.at(row);
        self.text(site, &f, column)
    }

    fn cells(&self, row: usize, columns: &[usize]) -> Vec<String> {
        let (site, f) = self.at(row);
        columns.iter().map(|&c| self.text(site, &f, c)).collect()
    }
}

/// Every finding, by site, the worst first.
fn points_table(kept: Kept) -> Sheet {
    let mut count = 0;
    let first = (kept.sites.sites.iter())
        .map(|s| {
            let at = count;
            count += s.findings.len();
            at
        })
        .collect();
    let columns = vec![
        Column::num("Site"),
        Column::text("Finding"),
        Column::text("Span"),
        Column::text("Class"),
        Column::num("x"),
        Column::num("y"),
        Column::num("z"),
        Column::num("Grow-in margin (m)"),
        Column::num("Fall-in margin (m)"),
    ];
    let rows = Points { kept, first, count };
    Sheet::Long(LongTable::new(columns, Arc::new(rows)))
}

/// The questionable trees, the nearest to a wire first.
fn questionable_table(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![
        Column::num("No"),
        Column::text("Nearest span"),
        Column::num("From it in plan (m)"),
        Column::text("Class"),
        Column::num("x"),
        Column::num("y"),
        Column::num("z"),
        Column::text("Why its fall was not checked"),
    ]);
    for (k, q) in inp.questionable.iter().enumerate() {
        t.row_flagged(
            vec![
                (k + 1).to_string(),
                q.near.words(),
                fmt(q.distance, 1),
                inp.class(q.class),
                fmt(q.point[0], 2),
                fmt(q.point[1], 2),
                fmt(q.point[2], 2),
                q.why.clone(),
            ],
            ohl_document::Flag::NotChecked,
        );
    }
    t
}

/// A margin in metres; one below 0 never as "0.00" (none: empty).
fn margin(m: Option<f64>) -> String {
    m.map_or(String::new(), |m| fmt(m, decimals(m, 0.0, 2)))
}

fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The sections not checked, by name.
fn unchecked_table(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![
        Column::text("Section"),
        Column::text("Result"),
        Column::num("Points found until then"),
    ]);
    for s in inp.unchecked {
        t.row_flagged(
            vec![
                s.section.clone(),
                ohl_document::NOT_CHECKED.into(),
                s.found.to_string(),
            ],
            ohl_document::Flag::NotChecked,
        );
    }
    t
}

/// How much a run ended early has not checked: "NOT ALL CHECKED: 2 of 5
/// sections NOT CHECKED".
pub fn unchecked_words(unchecked: usize, sections: usize) -> String {
    format!(
        "{}: {unchecked} of {} {}",
        ohl_document::NOT_ALL_CHECKED,
        counted(sections, "section", "sections"),
        ohl_document::NOT_CHECKED
    )
}

/// The report's verdict in one line.
pub fn verdict(inp: &Inputs<'_>) -> String {
    let sites = &inp.sites.sites;
    let sum = |f: fn(&WorkSite) -> usize| sites.iter().map(f).sum::<usize>();
    let mut out = if sites.is_empty() {
        let falls = if inp.falls() {
            " and none belongs to a tree that could fall onto a wire"
        } else {
            ""
        };
        format!(
            "{} vegetation points read: none grows in{falls}",
            inp.points
        )
    } else {
        format!(
            "{} with {} ({} in, {} from trees that could fall onto a wire), the worst margin {} m \
             in site 1",
            counted(sites.len(), "work site", "work sites"),
            counted(sum(|s| s.points), "vegetation point", "vegetation points"),
            counted(sum(|s| s.grow_in), "grows", "grow"),
            sum(|s| s.fall_in),
            margin(Some(sites[0].worst(inp.findings)))
        )
    };
    if !inp.unchecked.is_empty() {
        let head = unchecked_words(inp.unchecked.len(), inp.sections);
        out = format!("{head}. Of the others: {out}");
    }
    if inp.questionable_points > 0 {
        let _ = write!(
            out,
            "; {} questionable, fall NOT CHECKED",
            inp.questionable_points
        );
    }
    if !inp.falls() {
        out.push_str("; falling trees NOT CHECKED");
    }
    if inp.stale.is_some() {
        out.push_str(" (NOT ALL CHECKED: out of date)");
    }
    out
}

/// What is not on the safe side or not checked, out of date first.
pub fn not_safe(inp: &Inputs<'_>) -> Vec<String> {
    let mut out: Vec<String> = (inp.stale)
        .map(|what| out_of_date("the vegetation and the danger trees", inp.source, what))
        .into_iter()
        .collect();
    if !inp.falls() {
        let why = if inp.params.fall_in {
            "there is no ground surface to take the trees' height from. Safe: give the checks a \
             ground"
        } else {
            "the run did not ask for it. Safe: tick the fall-in check and run it again"
        };
        out.push(format!(
            "NOT CHECKED: trees that could fall onto a wire, {why}. A tree outside the grow-in \
             distance can still reach a wire when it falls."
        ));
    }
    ohl_clearance::solve_notes::add(&mut out, inp.notes.iter().filter(|n| warns(n)).cloned());
    out
}

/// How the report's values are defined, and what else the run says.
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    let p = inp.params;
    let asked = |fixed: f64, by: &Option<ohl_clearance::rules::Requirement>| {
        by.as_ref()
            .map_or_else(|| format!("{} m", fmt(fixed, 2)), |r| r.to_string())
    };
    let more = format!(
        "{} m of growth ({} m a year, {} years) and {} m of buffer added",
        fmt(p.growth(), 2),
        fmt(p.growth_per_year, 2),
        fmt(p.years, 1),
        fmt(p.buffer, 2)
    );
    let mut out = vec![
        format!(
            "Check: {}, its last findings as they are; weather cases: {}.",
            inp.source,
            inp.cases.join(", ")
        ),
        match &p.rectangle {
            Some(r) => format!(
                "Grows in: nearer to a wire than {} in plan and than {} in height, {more}.",
                r.across, r.up
            ),
            None => format!(
                "Grows in: nearer to a wire's surface than {}, {more}.",
                asked(p.clearance, &p.clearance_by_voltage)
            ),
        },
    ];
    if p.fall_in {
        out.push(format!(
            "Falls in: a tree standing straight under its point on the ground, grown by the same, \
             turning about its root ball (radius {} of its height), comes nearer to a wire than \
             the allowance A, {}.",
            fmt(p.root_ball, 3),
            asked(p.fall_allowance, &p.allowance_by_voltage)
        ));
    }
    out.push(
        "Margin: how far outside the distance asked for; negative: inside it by that much.".into(),
    );
    out.push(format!(
        "Work site: findings no farther than {} m apart in plan, joined step by step; every \
         finding is in one site. Length, width and area are those of its points, without crowns \
         and working room.",
        fmt(inp.sites.distance, 1)
    ));
    if inp.drawn.iter().any(Option::is_some) {
        out.push(
            "Cross-sections: one per site, at its worst point, to scale in the vertical plane \
             through the point and the wire point found, seen from the side: the point left, the \
             wire right of it. The site's other points and the other wires are not drawn."
                .into(),
        );
    }
    let sites = inp.sites.sites.len();
    if sites > MAX_CUTS {
        out.push(format!(
            "Cross-sections of the {MAX_CUTS} worst sites; the table lists all {sites}."
        ));
    }
    let missing = (0..sites.min(MAX_CUTS))
        .filter(|&k| inp.cut(k).is_none())
        .count();
    if missing > 0 {
        out.push(format!(
            "Without a cross-section: {} whose wire position was not found again.",
            counted(missing, "site", "sites")
        ));
    }
    let quiet = inp.notes.iter().filter(|n| !warns(n)).cloned();
    ohl_clearance::solve_notes::add(&mut out, quiet);
    out
}

/// The report's page and its tables, without every point
/// ([`Report::with_points`]).
///
/// Expected cost: linear in the sites; at most [`MAX_CUTS`] drawings.
pub fn report(inp: &Inputs<'_>, title: &str, date: &str) -> Report {
    let (not_safe, notes) = (not_safe(inp), definitions(inp));
    let words = crate::head_line(&verdict(inp), &not_safe);
    let judged = Judgement::of(
        !inp.sites.sites.is_empty(),
        inp.points > 0,
        std::iter::once(&words).chain(&not_safe),
    );
    let main = sites_table(inp);
    let questionable = questionable_table(inp);
    let mut d = Document::new("Vegetation and danger trees", title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged, words.clone(), &not_safe);
    d.list(notes.clone());
    let unchecked = (!inp.unchecked.is_empty()).then(|| unchecked_table(inp));
    if let Some(t) = &unchecked {
        d.h2("Sections not checked");
        d.para(
            "The run ended before every point near these sections was checked: nothing of them is \
             in this report, also not what was already found near them.",
        );
        d.table(t.clone());
    }
    d.h2("Work sites");
    if main.rows.is_empty() && unchecked.is_some() {
        d.para("None in the sections checked.");
    } else if main.rows.is_empty() {
        d.para("None: no finding.");
    } else {
        d.para(
            "The worst first. Every point of every site: the table \"points\" beside this page \
             (CSV), the shapefiles and the KML.",
        );
        d.table(main.clone());
    }
    // Always there: what was not checked is never only a number.
    d.h2("Questionable trees");
    if !inp.falls() {
        d.para("Not looked for: falling trees were not checked at all.");
    } else if inp.questionable_points == 0 && unchecked.is_some() {
        d.para("None in the sections checked.");
    } else if inp.questionable_points == 0 {
        d.para("None: every vegetation point near a wire has the ground under it.");
    } else {
        let listed = inp.questionable.len();
        let all = if listed as u64 >= inp.questionable_points {
            "every one listed".to_owned()
        } else {
            format!("the {listed} nearest to a wire listed")
        };
        d.para(format!(
            "NOT CHECKED: {} vegetation points without a tree base, {all}. Such a tree could reach \
             a wire unseen: check them on site, or give the ground there.",
            inp.questionable_points
        ));
        d.table(questionable.clone());
    }
    if inp.drawn.iter().any(Option::is_some) {
        d.h2("Cross-sections");
    }
    for (k, s) in inp.sites.sites.iter().enumerate() {
        let (Some(cut), Some((i, _))) = (inp.cut(k), worst_of(s, inp.findings)) else {
            continue;
        };
        let f = inp.findings.at(i);
        d.h3(format!(
            "Site {}: {} at {}, margin {} m",
            k + 1,
            if matches!(cut.zone, Zone::Fall { .. }) {
                "a tree falls in"
            } else {
                "a point grows in"
            },
            (inp.names.get(f.span as usize)).map_or_else(String::new, SpanName::words),
            margin(Some(cut.margin))
        ));
        d.para(caption(inp, cut, f.class));
        let frame = frame(cut);
        d.figure(svg(cut, &frame), legend(cut, &frame));
    }
    Report {
        document: d,
        table: main,
        others: std::iter::once(("questionable trees", questionable.into()))
            .chain(unchecked.map(|t| ("sections not checked", t.into())))
            .collect(),
        layers: None,
        verdict: words,
        not_safe,
        notes,
    }
}

/// The words over a cross-section: the point, the wire and the numbers.
fn caption(inp: &Inputs<'_>, c: &TreeCut, class: u8) -> String {
    let at = |p: Point| format!("({}, {}, {})", fmt(p[0], 2), fmt(p[1], 2), fmt(p[2], 2));
    let height = c.base.map_or(String::new(), |b| {
        format!(", {} m above the ground", fmt(c.point[2] - b, 2))
    });
    let held = match c.zone {
        Zone::Radial { found, required } => {
            let d = decimals(found, required, 2);
            format!(
                "{} m to the wire's surface; {} m asked for with the growth and the buffer",
                fmt(found, d),
                fmt(required, d)
            )
        }
        Zone::Rectangle { across, up } => format!(
            "asked for with the growth and the buffer: {} m in plan or {} m in height",
            fmt(across, 2),
            fmt(up, 2)
        ),
        Zone::Fall {
            tree, allowance, ..
        } => format!(
            "grown to {} m, turning {} m from its trunk, its top {} m from there; allowance {} m",
            fmt(tree.height, 2),
            fmt(tree.root, 2),
            fmt(tree.length, 2),
            fmt(allowance, 2)
        ),
    };
    format!(
        "Point {} of class {}{height}; wire point {}, {} m from it in plan, in {}. {held}.",
        at(c.point),
        inp.class(class),
        at(c.wire),
        fmt(c.across(), 2),
        c.position
    )
}

/// The words under a cross-section.
fn legend(c: &TreeCut, frame: &Frame) -> String {
    let held = match c.zone {
        Zone::Radial { .. } => {
            "×: the vegetation point; red area: nearer to the wire than asked for".to_owned()
        }
        Zone::Rectangle { .. } => {
            "×: the vegetation point; red area: the rectangle round the wire".to_owned()
        }
        Zone::Fall { rests, .. } => format!(
            "green: the tree as measured, dashed: grown and falling, its top along the arc; red, \
             dashed: the allowance and the wire's size beyond it, the margin measured from \
             there{}",
            if rests {
                ". The ground stops the trunk before it points at the wire: the margin is taken \
                 from where it rests"
            } else {
                ""
            }
        ),
    };
    let ground = if c.ground.is_empty() {
        ""
    } else {
        "; brown: the ground"
    };
    let left_out = (frame.break_words()).map_or(String::new(), |w| format!(" {w}"));
    let not = not_drawn(&[("other wires", true), ("other vegetation points", true)]);
    format!("From the side, to scale. Red dot: the wire; {held}{ground}.{not}{left_out}")
}

/// The angles of the arc of a falling tree drawn, from upright down to a
/// little below the wire's, rad.
fn arc(c: &TreeCut, tree: &Tree) -> (f64, f64) {
    let to_wire = (c.wire[2] - tree.base[2]).atan2(c.across() - tree.root);
    (tree.theta0, (to_wire - 0.25).clamp(-1.2, 0.0))
}

/// The points of the arc of radius `r` about the hinge of `tree`.
fn arc_points(c: &TreeCut, tree: &Tree, r: f64) -> Vec<[f64; 2]> {
    let (a, b) = arc(c, tree);
    (0..=60)
        .map(|k| {
            let t = a + (b - a) * f64::from(k) / 60.0;
            [tree.root + r * t.cos(), tree.base[2] + r * t.sin()]
        })
        .collect()
}

/// The frame: the point, the wire with its zone, the ground between.
fn frame(c: &TreeCut) -> Frame {
    let (before, beyond) = c.sides();
    let mut parts = vec![(c.point[2], c.point[2])];
    let round = |r: f64| (c.wire[2] - r, c.wire[2] + r);
    match c.zone {
        Zone::Radial { required, .. } => parts.push(round(required + c.outer)),
        Zone::Rectangle { up, .. } => parts.push(round(up + c.outer)),
        Zone::Fall {
            tree, allowance, ..
        } => {
            parts.push(round(1.0));
            // (Its whole height: no break through a tree.)
            let top = tree.base[2] + tree.length + allowance + c.outer;
            parts.push((tree.base[2], top));
        }
    }
    parts.extend(c.ground.iter().flatten().map(|g| (g[1], g[1])));
    Frame::fitted((-before, beyond), &parts)
}

/// The cross-section as an SVG element (no external reference).
fn svg(c: &TreeCut, frame: &Frame) -> String {
    let px = |q: [f64; 2]| [frame.x(q[0]), frame.y(q[1])];
    let line = |o: &mut String, pts: &[[f64; 2]], style: &str| {
        let mut s = String::new();
        for q in pts {
            let q = px(*q);
            let _ = write!(s, "{:.1},{:.1} ", q[0], q[1]);
        }
        let _ = write!(o, "<polyline points=\"{s}\" fill=\"none\" {style}/>");
    };
    let mut o = String::new();
    let mut labels = Labels::new(frame);
    frame.open(&mut o, "from the point towards the wire (m)");
    frame.ground(&mut o, &c.ground);
    for p in frame.ground_px(&c.ground) {
        labels.polyline(&p);
    }
    let (point, wire) = ([0.0, c.point[2]], [c.across(), c.wire[2]]);
    let mut words = format!("margin {} m", margin(Some(c.margin)));
    match c.zone {
        Zone::Radial { found, required } => {
            let q = px(wire);
            let _ = write!(
                o,
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" {ZONE_STYLE}/>",
                q[0],
                q[1],
                (required + c.outer) * frame.s
            );
            words = found_words(found, required);
            frame.distance(&mut o, &mut labels, point, wire, &words, true, 0.0);
        }
        Zone::Rectangle { across, up } => {
            let (w, h) = (across + c.outer, up + c.outer);
            let q = px([wire[0] - w, wire[1] + h]);
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" {ZONE_STYLE}/>",
                q[0],
                q[1],
                2.0 * w * frame.s,
                2.0 * h * frame.s
            );
            frame.distance(&mut o, &mut labels, point, wire, &words, true, 0.0);
        }
        Zone::Fall {
            tree, allowance, ..
        } => {
            let foot = [0.0, tree.base[2]];
            line(
                &mut o,
                &[foot, point],
                "stroke=\"#2e7d32\" stroke-width=\"4\"",
            );
            let grown = [0.0, tree.base[2] + tree.height];
            let dashed = "stroke=\"#2e7d32\" stroke-width=\"1.5\" stroke-dasharray=\"5 3\"";
            line(&mut o, &[point, grown], dashed);
            let tip = arc_points(c, &tree, tree.length);
            line(&mut o, &tip, dashed);
            let reach = arc_points(c, &tree, tree.length + allowance + c.outer);
            line(
                &mut o,
                &reach,
                "stroke=\"#c62828\" stroke-width=\"1.5\" stroke-dasharray=\"5 3\"",
            );
            for arc in [&tip, &reach] {
                let pts: Vec<[f64; 2]> = arc.iter().map(|q| px(*q)).collect();
                labels.polyline(&pts);
            }
            // The trunk pointing at the wire.
            let hinge = [tree.root, tree.base[2]];
            let (du, dz) = (wire[0] - hinge[0], wire[1] - hinge[1]);
            let r = du.hypot(dz).max(1e-9);
            let along = |r1: f64| [hinge[0] + r1 * du / r, hinge[1] + r1 * dz / r];
            let end = along(tree.length);
            line(&mut o, &[hinge, end], dashed);
            labels.line(px(hinge), px(end));
            labels.line(px(foot), px(grown));
            // The margin: from the wire to as far as it must stay away.
            let clear = along(tree.length + allowance + c.outer);
            frame.distance(&mut o, &mut labels, clear, wire, &words, true, 0.0);
        }
    }
    let (p, w) = (px(point), px(wire));
    let _ = write!(
        o,
        "<path d=\"M {:.1} {:.1} l 10 10 m 0 -10 l -10 10\" stroke=\"#000\" stroke-width=\"2\"/>",
        p[0] - 5.0,
        p[1] - 5.0
    );
    let _ = write!(
        o,
        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4.5\" fill=\"#c62828\" stroke=\"#fff\" \
         stroke-width=\"1\"/>",
        w[0], w[1]
    );
    labels.mark(p, 6.0);
    labels.mark(w, 5.0);
    for (q, name, fill) in [
        (w, "the wire", "#c62828"),
        (p, "the vegetation point", "#1b5e20"),
    ] {
        labels.place(
            &mut o,
            &around(q, 8.0),
            name,
            Style {
                bold: true,
                fill,
                size: 10.0,
            },
        );
    }
    o.push_str("</svg>");
    o
}

#[cfg(test)]
#[path = "danger_trees_tests.rs"]
mod tests;
