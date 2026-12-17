// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The spans a field window computes in, and what it computes in each
//! (decided 2026-10-30: "a list of all the spans … select and deselect
//! those we want …, the ones on the alignment first and the other ones
//! after; by default the ones outside the alignment are not wanted";
//! 2026-10-31, validated: one table, a tick dragged across rows to flip
//! them, per span the stations of its 2D cuts, its volume
//! and its isolines from above): every span ticked or not, listed by
//! alignment (its spans in station order), then the spans on none; a span
//! on an alignment ticked unless unticked, one on none unticked unless
//! ticked. Shared by the Magnetic and the Electric field windows.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use eframe::egui;

use crate::field_common::Spans;
use crate::object_list::{self, Division, Entry, Line, Rows, Shown, Ticked};

/// A span by its first and last structure.
type SpanIds = (String, String);

/// The spans of one alignment (or of none): its name and the spans'
/// indices into the line's spans, in order along it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Group {
    /// The alignment's name; `None`: the other spans (on no alignment,
    /// another line's, connections; [`groups`]).
    pub alignment: Option<String>,
    pub spans: Vec<usize>,
}

/// The line's spans by alignment: each alignment's spans in station
/// order, a span on several in the first only; then the others, in the
/// line's order. A span is an alignment's when it follows the line's run
/// along it ([`ohl_line::AlignmentView::consecutive`]), or leaves the
/// run's first or last structure for one off the run (the span into a
/// substation): another line's spans under or beside it (a crossing
/// line) and connections from a structure in the middle of the run go
/// last (decided 2026-10-31: "I don't really want to have the main line
/// span constantly interrupted by cross spans").
pub(crate) fn groups(line: &ohl_line::Line, spans: &[SpanIds]) -> Vec<Group> {
    let mut taken = vec![false; spans.len()];
    let mut out = Vec::new();
    // The spans at each structure: an alignment looks at those of its run
    // only (a country has thousands of others).
    let mut at_structure: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, (a, b)) in spans.iter().enumerate() {
        at_structure.entry(a.as_str()).or_default().push(k);
        at_structure.entry(b.as_str()).or_default().push(k);
    }
    for view in line.alignment_views() {
        let at: BTreeMap<&str, usize> = view
            .run()
            .enumerate()
            .map(|(k, s)| (s.as_str(), k))
            .collect();
        let last = at.len().saturating_sub(1);
        let near: BTreeSet<usize> = at
            .keys()
            .filter_map(|s| at_structure.get(s))
            .flatten()
            .copied()
            .collect();
        let mut on: Vec<(usize, usize)> = near
            .into_iter()
            .filter(|&k| !taken[k])
            .filter_map(|k| {
                let (a, b) = &spans[k];
                let place = match (at.get(a.as_str()), at.get(b.as_str())) {
                    (Some(&i), Some(&j)) if view.consecutive(a, b) => i.min(j),
                    // Out of the run's end to a structure off the run.
                    (Some(&i), None) | (None, Some(&i)) if i == 0 || i == last => i,
                    _ => return None,
                };
                Some((place, k))
            })
            .collect();
        if on.is_empty() {
            continue;
        }
        on.sort();
        for &(_, k) in &on {
            taken[k] = true;
        }
        let name = if view.name.is_empty() {
            view.id.clone()
        } else {
            view.name.clone()
        };
        out.push(Group {
            alignment: Some(name),
            spans: on.into_iter().map(|(_, k)| k).collect(),
        });
    }
    let rest: Vec<usize> = (0..spans.len()).filter(|k| !taken[*k]).collect();
    if !rest.is_empty() {
        out.push(Group {
            alignment: None,
            spans: rest,
        });
    }
    out
}

/// Where a 2D cut is asked in a span (decided 2026-10-31: "for the 2D cuts
/// it should be asked at which stations we want one"): at its middle, at
/// its lowest point, or this far from its first structure along it, m.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CutAt {
    Mid,
    Lowest,
    From(f64),
}

impl CutAt {
    /// As its chip says it.
    pub fn label(self) -> String {
        match self {
            CutAt::Mid => "mid".into(),
            CutAt::Lowest => "lowest".into(),
            CutAt::From(m) => format!("{m:.0} m"),
        }
    }

    /// The place in a span of horizontal length `len` (0–1); none: its
    /// lowest point (found by the run).
    pub fn fraction(self, len: f64) -> Option<f64> {
        match self {
            CutAt::Mid => Some(0.5),
            CutAt::Lowest => None,
            CutAt::From(m) => Some((m / len.max(1e-9)).clamp(0.0, 1.0)),
        }
    }

    /// The cut of this chip in span `ids` as the engine takes it (decided
    /// 2026-10-31: "cuts are made on the alignment"): the middle and a
    /// distance at the alignment station of that place (between the
    /// stations of the span's structures on its alignment); the lowest
    /// point, found by the run, placed by it at its alignment station
    /// likewise. A span on no alignment: why no cut can be placed.
    pub fn place(
        self,
        line: &ohl_line::Line,
        views: &[ohl_line::route::AlignmentView],
        ids: &SpanIds,
        len: f64,
    ) -> Result<ohl_electrical::magnetic::CutAt, String> {
        use ohl_electrical::magnetic::CutAt as At;
        match self.fraction(len) {
            Some(f) => {
                let (alignment, station) = line.span_station(views, &ids.0, &ids.1, f)?;
                Ok(At::Station { alignment, station })
            }
            None => {
                line.span_alignment(views, &ids.0, &ids.1)?;
                Ok(At::InSpan {
                    from: ids.0.clone(),
                    to: ids.1.clone(),
                    fraction: None,
                })
            }
        }
    }
}

/// A column of ticks that a drag runs along ([`SpanPick::table`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Col {
    /// The span computed.
    Span,
    /// Its volume.
    Volume,
}

/// Which columns the table offers besides the spans' ticks (decided
/// 2026-11-01: 3D makes the volumes only, 2D the cuts and, if asked, the
/// profiles; the isolines from above dropped).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Columns {
    /// The spans' profiles (2D, profiles asked).
    pub profile: bool,
    /// The 2D cuts (2D).
    pub cuts: bool,
    /// The volumes (3D).
    pub volume: bool,
}

/// Which spans are ticked — the changes from the default (on an
/// alignment: ticked), kept in the project by the spans' structures —
/// and per span what is computed in it (decided 2026-10-31: the stations of
/// its 2D cuts, its volume, its isolines from above).
#[derive(Debug, Clone, Default)]
pub(crate) struct SpanPick {
    /// Spans on an alignment unticked.
    pub off: BTreeSet<SpanIds>,
    /// Spans of no alignment's group ticked ([`groups`]).
    pub on: BTreeSet<SpanIds>,
    /// The 2D cuts asked per span.
    pub cuts: BTreeMap<SpanIds, Vec<CutAt>>,
    /// The spans with a volume.
    pub volume: BTreeSet<SpanIds>,
    /// The spans with isolines from above.
    pub above: BTreeSet<SpanIds>,
    /// The groups and the table's rows, by line version and routes worked
    /// on.
    cache: Option<Cached>,
    /// The ticks counted for the table's rows.
    counted: Option<Arc<Counted>>,
    /// A press on a tick dragged across rows: its column and the state it
    /// gives every row it passes (decision: "you drag the mouse across while
    /// holding the click to flip the choices").
    drag: Option<(Col, bool)>,
    /// The row pressed last (shift-click: the range from it).
    anchor: Option<usize>,
    /// Only the spans whose name holds this.
    filter: String,
    /// The distance of a station being added, m.
    at: f64,
}

/// What is made once per version of the line and of the routes worked on.
#[derive(Debug, Clone)]
struct Cached {
    version: u64,
    routes: BTreeSet<String>,
    /// The spans listed and run ([`SpanPick::groups`]).
    groups: Arc<Vec<Group>>,
    /// The table's rows.
    listed: Arc<Listed>,
}

/// The table's rows: the spans of the routes worked on by alignment, the
/// others under *Other routes*.
#[derive(Debug)]
pub(crate) struct Listed {
    pub rows: Rows,
    /// Per row: the span, whether it is on an alignment, its length, m.
    spans: Vec<(usize, bool, f64)>,
}

/// The ticks counted ([`Ticked`]) while `off`, `on` and the rows are the
/// same.
#[derive(Debug)]
struct Counted {
    listed: Arc<Listed>,
    off: BTreeSet<SpanIds>,
    on: BTreeSet<SpanIds>,
    ticks: Ticked,
}

/// A span as the table names it.
pub(crate) fn span_name(ids: &SpanIds) -> String {
    format!("{}–{}", ids.0, ids.1)
}

impl Listed {
    /// Of the `groups` listed and run, and of `all` those of the whole line.
    fn of(model: &crate::model::Model, spans: &Spans, groups: &[Group], all: &[Group]) -> Self {
        let on = model.routes_of();
        let worked = model.working_on();
        let mut entries = Vec::with_capacity(spans.len());
        let mut heads = Vec::new();
        let mut of: HashMap<String, (usize, bool)> = HashMap::with_capacity(spans.len());
        let mut add = |k: usize, aligned: bool, entries: &mut Vec<Entry>| {
            let (a, b) = &spans[k];
            let name = span_name(&spans[k]);
            let routes = object_list::span_routes(&on, worked, a, b);
            if of.insert(name.clone(), (k, aligned)).is_none() {
                entries.push(Entry::new(&name, &name, Some(&routes)));
            }
        };
        for g in groups {
            heads.push((
                entries.len(),
                match &g.alignment {
                    Some(a) => format!("Alignment {a}"),
                    None => "Other spans: other lines, connections, off the alignments \
                             (unticked unless ticked)"
                        .to_owned(),
                },
            ));
            for &k in &g.spans {
                add(k, g.alignment.is_some(), &mut entries);
            }
        }
        if worked.is_some() {
            for g in all {
                for &k in &g.spans {
                    add(k, g.alignment.is_some(), &mut entries);
                }
            }
        }
        let rows = model.divided(entries, Division::Own).with_heads(heads);
        let places: HashMap<&str, [f64; 3]> = model
            .line
            .structures
            .iter()
            .map(|s| (s.id.as_str(), s.position))
            .collect();
        let spans = rows
            .iter()
            .map(|r| {
                let (k, aligned) = of[&r.key];
                let at = |id: &String| places.get(id.as_str());
                let length = match (at(&spans[k].0), at(&spans[k].1)) {
                    (Some(a), Some(b)) => (b[0] - a[0]).hypot(b[1] - a[1]),
                    _ => 0.0,
                };
                (k, aligned, length)
            })
            .collect();
        Self { rows, spans }
    }

    /// The span named `name` ([`span_name`]).
    pub fn span(&self, name: &str) -> Option<usize> {
        let r = self.rows.iter().position(|r| r.key == name)?;
        Some(self.spans[r].0)
    }

    /// The span of line `n` as shown and whether it is on an alignment
    /// (none: no row).
    fn at(&self, shown: &Shown, n: usize) -> Option<(usize, bool)> {
        match shown.lines.get(n)? {
            Line::Row(r) => Some((self.spans[*r].0, self.spans[*r].1)),
            _ => None,
        }
    }
}

impl SpanPick {
    /// The groups of the line's spans (listed once per version) — with a
    /// route worked on, its spans only (decided 2026-11-01: listed and run;
    /// the ticks of the others kept).
    pub fn groups(&mut self, model: &crate::model::Model, spans: &Spans) -> Arc<Vec<Group>> {
        self.cached(model, spans).0
    }

    /// The table's rows, for a list of them elsewhere.
    pub fn listed(&mut self, model: &crate::model::Model, spans: &Spans) -> Arc<Listed> {
        self.cached(model, spans).1
    }

    /// The groups and the table's rows, made again when the line or the
    /// routes worked on changed.
    fn cached(
        &mut self,
        model: &crate::model::Model,
        spans: &Spans,
    ) -> (Arc<Vec<Group>>, Arc<Listed>) {
        if let Some(c) = &self.cache
            && c.version == model.line_version
            && c.routes == model.work_routes
        {
            return (c.groups.clone(), c.listed.clone());
        }
        let all = groups(&model.line, spans);
        let mut worked = all.clone();
        if let Some(on) = model.scope_kept() {
            for g in &mut worked {
                g.spans.retain(|&k| {
                    on.structures.contains(&spans[k].0) && on.structures.contains(&spans[k].1)
                });
            }
            worked.retain(|g| !g.spans.is_empty());
        }
        let listed = Arc::new(Listed::of(model, spans, &worked, &all));
        let worked = Arc::new(worked);
        self.cache = Some(Cached {
            version: model.line_version,
            routes: model.work_routes.clone(),
            groups: worked.clone(),
            listed: listed.clone(),
        });
        (worked, listed)
    }

    /// The ticks of the table's rows, counted again when one changed.
    fn count(&mut self, listed: &Arc<Listed>, spans: &Spans) -> Arc<Counted> {
        if let Some(c) = &self.counted
            && Arc::ptr_eq(&c.listed, listed)
            && c.off == self.off
            && c.on == self.on
        {
            return c.clone();
        }
        let ticks = Ticked::by(&listed.rows, |r| {
            let (k, aligned, _) = listed.spans[r];
            self.ticked(&spans[k], aligned)
        });
        let c = Arc::new(Counted {
            listed: listed.clone(),
            off: self.off.clone(),
            on: self.on.clone(),
            ticks,
        });
        self.counted = Some(c.clone());
        c
    }

    /// Whether span `ids` is ticked, `aligned`: on an alignment.
    pub fn ticked(&self, ids: &SpanIds, aligned: bool) -> bool {
        if aligned {
            !self.off.contains(ids)
        } else {
            self.on.contains(ids)
        }
    }

    fn set(&mut self, ids: &SpanIds, aligned: bool, tick: bool) {
        let (set, add) = if aligned {
            (&mut self.off, !tick)
        } else {
            (&mut self.on, tick)
        };
        if add {
            set.insert(ids.clone());
        } else {
            set.remove(ids);
        }
    }

    /// Column `col` of span `ids`.
    fn get_col(&self, col: Col, ids: &SpanIds, aligned: bool) -> bool {
        match col {
            Col::Span => self.ticked(ids, aligned),
            Col::Volume => self.volume.contains(ids),
        }
    }

    fn set_col(&mut self, col: Col, ids: &SpanIds, aligned: bool, v: bool) {
        let set = match col {
            Col::Span => return self.set(ids, aligned, v),
            Col::Volume => &mut self.volume,
        };
        if v {
            set.insert(ids.clone());
        } else {
            set.remove(ids);
        }
    }

    /// The spans ticked (indices into the line's spans, listed order) and
    /// whether that is every span.
    pub fn chosen(&mut self, model: &crate::model::Model, spans: &Spans) -> (Vec<usize>, bool) {
        let groups = self.groups(model, spans);
        let this = &*self;
        let out: Vec<usize> = groups
            .iter()
            .flat_map(|g| {
                let aligned = g.alignment.is_some();
                g.spans
                    .iter()
                    .copied()
                    .filter(move |&k| this.ticked(&spans[k], aligned))
            })
            .collect();
        let all = out.len() == spans.len();
        (out, all)
    }

    /// The ticked spans in `set` as runs of spans following each other:
    /// each run's first and last structure and how many spans it holds.
    /// Along each alignment in its own order, whatever the order the line
    /// lists its spans in (decided 2026-11-10: two spans following each
    /// other on the ground are one volume, not two overlapping at the
    /// structure between them); a run stays on its alignment.
    fn runs_of(
        &mut self,
        model: &crate::model::Model,
        spans: &Spans,
        set: &BTreeSet<SpanIds>,
    ) -> Vec<(SpanIds, usize)> {
        let groups = self.groups(model, spans);
        let mut out: Vec<(SpanIds, usize)> = Vec::new();
        for g in groups.iter() {
            let aligned = g.alignment.is_some();
            let first = out.len();
            for &k in &g.spans {
                if !(self.ticked(&spans[k], aligned) && set.contains(&spans[k])) {
                    continue;
                }
                let (a, b) = &spans[k];
                match out[first..].last_mut() {
                    Some(last) if last.0.1 == *a => {
                        last.0.1 = b.clone();
                        last.1 += 1;
                    }
                    _ => out.push(((a.clone(), b.clone()), 1)),
                }
            }
        }
        out
    }

    /// The volumes: the runs of ticked spans with a volume ticked that
    /// follow each other, and how many spans each holds.
    pub fn volume_runs(
        &mut self,
        model: &crate::model::Model,
        spans: &Spans,
    ) -> Vec<(SpanIds, usize)> {
        let set = self.volume.clone();
        self.runs_of(model, spans, &set)
    }

    /// The cuts asked in the ticked spans, (span, where), in the line's
    /// order.
    pub fn cuts_asked(
        &mut self,
        model: &crate::model::Model,
        spans: &Spans,
    ) -> Vec<(SpanIds, CutAt)> {
        let (mut chosen, _) = self.chosen(model, spans);
        chosen.sort_unstable();
        let mut out = Vec::new();
        for k in chosen {
            for c in self.cuts.get(&spans[k]).into_iter().flatten() {
                out.push((spans[k].clone(), *c));
            }
        }
        out
    }

    /// The cuts asked in the ticked spans as the engine places them
    /// ([`CutAt::place`]), in the line's order; and, for those that
    /// cannot be placed (a span on no alignment), why — once per span.
    pub fn cut_places(
        &mut self,
        model: &crate::model::Model,
        spans: &Spans,
    ) -> (Vec<ohl_electrical::magnetic::CutAt>, Vec<String>) {
        let asked = self.cuts_asked(model, spans);
        if asked.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let views = model.line.alignment_views();
        let mut placed = Vec::new();
        let mut why: Vec<String> = Vec::new();
        for (ids, at) in asked {
            match at.place(&model.line, &views, &ids, span_length(model, &ids)) {
                Ok(c) => placed.push(c),
                Err(e) => {
                    if !why.contains(&e) {
                        why.push(e);
                    }
                }
            }
        }
        (placed, why)
    }

    /// Ticks the spans `keep` says only (tests).
    #[cfg(test)]
    pub fn only_where(
        &mut self,
        model: &crate::model::Model,
        spans: &Spans,
        keep: impl Fn(&SpanIds) -> bool,
    ) {
        let groups = self.groups(model, spans);
        for g in groups.iter() {
            let aligned = g.alignment.is_some();
            for &j in &g.spans {
                self.set(&spans[j], aligned, keep(&spans[j]));
            }
        }
    }

    /// Ticks span `k` only (tests).
    #[cfg(test)]
    pub fn only(&mut self, model: &crate::model::Model, spans: &Spans, k: usize) {
        let groups = self.groups(model, spans);
        for g in groups.iter() {
            let aligned = g.alignment.is_some();
            for &j in &g.spans {
                self.set(&spans[j], aligned, j == k);
            }
        }
    }

    /// The table (decided 2026-10-31, validated): every span a row —
    /// alignment by alignment, then those on none — with its tick (an
    /// unticked row greyed), its length, its profile, the stations of its
    /// 2D cuts, its volume and (`cols.above`) its isolines from above. A
    /// press on a tick dragged across rows gives each the state the press
    /// gave; shift-click: the range from the row pressed before; a filter;
    /// All, None and Invert on the rows shown. `id` keeps its height and
    /// scroll apart from another window's.
    pub fn table(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        model: &crate::model::Model,
        spans: &Spans,
        cols: Columns,
    ) {
        let (_, listed) = self.cached(model, spans);
        let counted = self.count(&listed, spans);
        let rows = &listed.rows;
        let list = egui::Id::new((id, "span-table-list"));
        object_list::keep(ui, list);
        let shown = object_list::shown_kept(ui.ctx(), list, rows, &self.filter);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("filter: T2")
                    .desired_width(130.0),
            )
            .on_hover_text(if rows.has_others() {
                "Only the spans whose name or route holds this: those of the routes worked on, \
                 then the other routes'"
            } else {
                "Only the spans whose name or route holds this"
            });
            let others = if rows.has_others() {
                " (of the routes worked on: under Other routes tick them in the table)"
            } else {
                ""
            };
            // The buttons: the spans shown of the routes worked on.
            let all = |this: &mut Self, v: Option<bool>| {
                for &r in &shown.found[..shown.found_worked] {
                    let (k, aligned, _) = listed.spans[r];
                    let now = this.ticked(&spans[k], aligned);
                    this.set(&spans[k], aligned, v.unwrap_or(!now));
                }
            };
            if ui
                .small_button("All")
                .on_hover_text(format!("Tick the spans shown{others}"))
                .clicked()
            {
                all(self, Some(true));
            }
            if ui
                .small_button("None")
                .on_hover_text(format!("Untick the spans shown{others}"))
                .clicked()
            {
                all(self, Some(false));
            }
            if ui
                .small_button("Invert")
                .on_hover_text(format!("Flip the spans shown{others}"))
                .clicked()
            {
                all(self, None);
            }
            ui.label(
                egui::RichText::new(format!(
                    "{} of {} ticked — drag across the ticks to flip them; shift-click a range",
                    counted.ticks.worked,
                    spans.len()
                ))
                .small()
                .weak(),
            );
        });
        // A drag ends with the button.
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let shift = ui.input(|i| i.modifiers.shift);
        // The columns' widths: only the rows in view are laid out, so they
        // are the same for all.
        let name = rows.width().min(300.0) - 40.0;
        let wide = [name, 60.0, 50.0];
        let cell = |ui: &mut egui::Ui, width: f32, text: egui::RichText| {
            let size = egui::vec2(width, ui.spacing().interact_size.y);
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(size, left, |ui| {
                ui.set_min_width(width);
                ui.add(egui::Label::new(text).truncate());
            });
        };
        let row_height = ui.spacing().interact_size.y;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.add_space(8.0);
            cell(ui, wide[0] + 8.0, egui::RichText::new("Span").strong());
            cell(ui, wide[1], egui::RichText::new("Length").strong());
            if cols.profile {
                cell(ui, wide[2], egui::RichText::new("Profile").strong());
            }
            if cols.volume {
                cell(ui, wide[2], egui::RichText::new("Volume").strong());
            }
            if cols.cuts {
                ui.strong("2D cuts at");
            }
        });
        crate::check_help::list_rows(
            ui,
            (id, "span-table"),
            260.0,
            egui::ScrollArea::vertical()
                .id_salt((id, "span-table-scroll"))
                .auto_shrink([false, true]),
            row_height,
            shown.lines.len(),
            |ui, range| {
                for n in range.start..range.end.min(shown.lines.len()) {
                    let r = match shown.lines[n] {
                        Line::Row(r) => r,
                        line => {
                            let size = egui::vec2(ui.available_width(), row_height);
                            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                            object_list::other_line(
                                ui,
                                list,
                                rows,
                                &shown,
                                line,
                                rect,
                                Some(&counted.ticks),
                                crate::check_ui::NOT_RUN,
                            );
                            continue;
                        }
                    };
                    let (k, aligned, len) = listed.spans[r];
                    let ids = &spans[k];
                    let top = ui.cursor().min;
                    if n % 2 == 1 {
                        let size = egui::vec2(ui.available_width(), row_height);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(top, size),
                            0.0,
                            ui.visuals().faint_bg_color,
                        );
                    }
                    let indent = object_list::indent(rows, r, shown.searching);
                    let size = egui::vec2(ui.available_width(), row_height);
                    let left = egui::Layout::left_to_right(egui::Align::Center);
                    ui.allocate_ui_with_layout(size, left, |ui| {
                        ui.set_min_height(row_height);
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let ticks = (&*listed, &*shown);
                        self.tick_cell(ui, Col::Span, ticks, n, spans, (pressed, shift), true);
                        let on = self.ticked(ids, aligned);
                        let text = |t: String| {
                            if on {
                                egui::RichText::new(t)
                            } else {
                                egui::RichText::new(t).weak()
                            }
                        };
                        ui.add_space(indent);
                        cell(
                            ui,
                            wide[0] - indent,
                            text(object_list::row_words(rows, r, shown.searching)),
                        );
                        cell(ui, wide[1], text(format!("{len:.0} m")));
                        if cols.profile {
                            let yes = if on { "yes" } else { "" };
                            cell(ui, wide[2], text(yes.to_owned()));
                        }
                        if cols.volume {
                            self.tick_cell(ui, Col::Volume, ticks, n, spans, (pressed, shift), on);
                            ui.add_space(wide[2] - 28.0);
                        }
                        if cols.cuts {
                            ui.add_enabled_ui(on, |ui| self.cuts_cell(ui, ids, len));
                        }
                    });
                }
            },
        );
    }

    /// The stations of span `ids`'s cuts as chips (a click removes one)
    /// and "+ station" (at its middle, its lowest point, or a distance
    /// from its first structure).
    fn cuts_cell(&mut self, ui: &mut egui::Ui, ids: &SpanIds, len: f64) {
        let mut remove = None;
        for (n, c) in self.cuts.get(ids).into_iter().flatten().enumerate() {
            if ui
                .small_button(format!("{} ×", c.label()))
                .on_hover_text("Remove this cut")
                .clicked()
            {
                remove = Some(n);
            }
        }
        if let Some(n) = remove
            && let Some(list) = self.cuts.get_mut(ids)
        {
            list.remove(n);
            if list.is_empty() {
                self.cuts.remove(ids);
            }
        }
        let mut add = None;
        let at = &mut self.at;
        ui.menu_button("+ station", |ui| {
            if ui.button("at mid-span").clicked() {
                add = Some(CutAt::Mid);
            }
            if ui.button("at its lowest point").clicked() {
                add = Some(CutAt::Lowest);
            }
            ui.horizontal(|ui| {
                crate::style::field(
                    ui,
                    egui::DragValue::new(at)
                        .range(0.0..=len.max(1.0))
                        .speed(1.0)
                        .suffix(" m"),
                );
                if ui
                    .button(format!("from {}", ids.0))
                    .on_hover_text("This far along the span from its first structure")
                    .clicked()
                {
                    add = Some(CutAt::From(*at));
                }
            });
        })
        .response
        .on_hover_text("A vertical cut across the span, computed with the run");
        if let Some(c) = add {
            let list = self.cuts.entry(ids.clone()).or_default();
            if !list.contains(&c) {
                list.push(c);
            }
        }
    }

    /// A tick of column `col` in line `line` of `listed` as shown (a row):
    /// a press flips it and
    /// starts a drag that gives every row passed the same state (with
    /// shift: the range from the row pressed before); `enabled` false:
    /// drawn faint, not changed. `(pressed, shift)`: the pointer's button
    /// pressed this frame, the shift key held.
    #[allow(clippy::too_many_arguments)]
    fn tick_cell(
        &mut self,
        ui: &mut egui::Ui,
        col: Col,
        (listed, shown): (&Listed, &Shown),
        line: usize,
        spans: &Spans,
        (pressed, shift): (bool, bool),
        enabled: bool,
    ) {
        let Some((k, aligned)) = listed.at(shown, line) else {
            return;
        };
        let ids = &spans[k];
        let value = self.get_col(col, ids, aligned);
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click_and_drag());
        let what = match col {
            Col::Span => "span",
            Col::Volume => "volume",
        };
        let label = format!("{what} {}–{}", ids.0, ids.1);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, value, &label)
        });
        // Over it: by the pointer's place (a drag started on another tick
        // keeps egui's hover on that one).
        let over = ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rect.contains(p) && ui.is_rect_visible(rect));
        if enabled && over {
            if pressed {
                let v = !value;
                match self.anchor {
                    Some(a) if shift => {
                        for n in a.min(line)..=a.max(line) {
                            if let Some((j, al)) = listed.at(shown, n) {
                                self.set_col(col, &spans[j], al, v);
                            }
                        }
                    }
                    _ => self.set_col(col, ids, aligned, v),
                }
                self.drag = Some((col, v));
                self.anchor = Some(line);
            } else if let Some((c, v)) = self.drag
                && c == col
                && value != v
            {
                self.set_col(col, ids, aligned, v);
            }
        }
        // Drawn as a check box (faint when it cannot change).
        let value = self.get_col(col, ids, aligned);
        let colour = if enabled {
            ui.style().interact(&resp).fg_stroke.color
        } else {
            ui.visuals().weak_text_color()
        };
        let r = rect.shrink(2.0);
        ui.painter().rect_stroke(
            r,
            2.0,
            egui::Stroke::new(1.0, colour),
            egui::StrokeKind::Inside,
        );
        if value {
            ui.painter().line(
                vec![
                    egui::pos2(r.left() + 2.5, r.center().y),
                    egui::pos2(r.center().x - 1.0, r.bottom() - 3.0),
                    egui::pos2(r.right() - 2.5, r.top() + 3.0),
                ],
                egui::Stroke::new(1.6, colour),
            );
        }
        resp.on_hover_text("Press and drag across the rows to give them all this state");
    }
}

/// A span's horizontal length between its structures, m.
pub(crate) fn span_length(model: &crate::model::Model, ids: &SpanIds) -> f64 {
    let at = |id: &str| model.line.structure(id).map(|s| s.position);
    match (at(&ids.0), at(&ids.1)) {
        (Some(a), Some(b)) => (b[0] - a[0]).hypot(b[1] - a[1]),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The synthetic line: the main alignment's spans first, the
    /// branch's after; a span on no alignment last and unticked.
    #[test]
    fn spans_are_listed_by_alignment_and_ticked_on_them() {
        let line = crate::tests::synthetic().line;
        let spans: Vec<SpanIds> = ohl_electrical::cross_section::line_spans(&line)
            .into_iter()
            .map(|s| (s.from, s.to))
            .collect();
        let g = groups(&line, &spans);
        let all: Vec<usize> = g.iter().flat_map(|g| g.spans.clone()).collect();
        let mut sorted = all.clone();
        sorted.sort();
        assert_eq!(
            sorted,
            (0..spans.len()).collect::<Vec<_>>(),
            "each span once"
        );
        assert!(g[0].alignment.is_some());
        let mut pick = SpanPick::default();
        let x = ("X".to_owned(), "Y".to_owned());
        assert!(pick.ticked(&spans[g[0].spans[0]], true));
        assert!(!pick.ticked(&x, false));
        pick.set(&x, false, true);
        assert!(pick.ticked(&x, false));
        pick.set(&spans[0], true, false);
        assert!(!pick.ticked(&spans[0], true));
        assert!(pick.off.contains(&spans[0]));
    }

    /// Another line crossing under the main line's first span (two towers
    /// either side of it, near the alignment): its span goes last, after
    /// every alignment's, and the main alignment's spans stay together.
    #[test]
    fn a_crossing_line_goes_last() {
        let mut line = crate::tests::synthetic().line;
        let ids = |line: &ohl_line::Line| -> Vec<SpanIds> {
            ohl_electrical::cross_section::line_spans(line)
                .into_iter()
                .map(|s| (s.from, s.to))
                .collect()
        };
        let before = groups(&line, &ids(&line));
        let main: Vec<SpanIds> = {
            let spans = ids(&line);
            before[0].spans.iter().map(|&k| spans[k].clone()).collect()
        };
        let view = line.alignment_views().remove(0);
        let (a, b) = (view.run().next().unwrap(), view.run().nth(1).unwrap());
        let (pa, pb) = (
            line.structure(a).unwrap().position,
            line.structure(b).unwrap().position,
        );
        let mid = [0.5 * (pa[0] + pb[0]), 0.5 * (pa[1] + pb[1])];
        let n = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
        let across = [(pb[1] - pa[1]) / n, -(pb[0] - pa[0]) / n];
        for (id, side) in [("X1", 15.0), ("X2", -15.0)] {
            let mut c = line.structures[0].clone();
            c.id = id.into();
            c.position = [
                mid[0] + side * across[0],
                mid[1] + side * across[1],
                pa[2] - 10.0,
            ];
            c.routes = vec![view.route.clone()];
            line.structures.push(c);
        }
        let mut cross = line.sections[0].clone();
        cross.id = "cross".into();
        cross.points = vec![
            ohl_line::SectionPoint {
                structure: "X1".into(),
                set: cross.points[0].set,
            },
            ohl_line::SectionPoint {
                structure: "X2".into(),
                set: cross.points[0].set,
            },
        ];
        line.sections.push(cross);
        // Both stand on the main alignment (by both structures on it, the
        // span was the alignment's), off its run.
        let view = line.alignment_views().remove(0);
        assert!(
            ["X1", "X2"]
                .iter()
                .all(|x| view.structures.iter().any(|s| s == x))
        );
        assert!(!view.consecutive("X1", "X2"));
        let spans = ids(&line);
        let g = groups(&line, &spans);
        let first: Vec<SpanIds> = g[0].spans.iter().map(|&k| spans[k].clone()).collect();
        assert_eq!(first, main, "the main alignment's spans as before");
        let last = g.last().unwrap();
        assert!(last.alignment.is_none());
        assert!(
            last.spans
                .iter()
                .any(|&k| spans[k] == ("X1".to_owned(), "X2".to_owned())
                    || spans[k] == ("X2".to_owned(), "X1".to_owned())),
            "{g:?}"
        );
    }

    /// A cut's place: the middle, the lowest point (the run finds it), a
    /// distance from the first structure (held within the span).
    #[test]
    fn a_cut_station_is_a_place_in_its_span() {
        assert_eq!(CutAt::Mid.fraction(300.0), Some(0.5));
        assert_eq!(CutAt::Lowest.fraction(300.0), None);
        assert_eq!(CutAt::From(75.0).fraction(300.0), Some(0.25));
        assert_eq!(CutAt::From(500.0).fraction(300.0), Some(1.0));
        assert_eq!(CutAt::From(120.0).label(), "120 m");
    }
}
