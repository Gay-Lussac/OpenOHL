// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The work sites of the vegetation panel's results (2026-12-25): the
//! findings grouped into areas for the people who cut
//! ([`ohl_clearance::work_sites`]). The results' table shows the spans,
//! the work sites, or the points of one site; a site or a point clicked is
//! brought into the views. The grouping distance only sorts the findings
//! of the run shown: changed without running the check again.

use std::sync::Arc;

use eframe::egui;
use ohl_clearance::work_sites::{self, Finding, Findings, SpanName, WorkSites};

use ohl_reports::gis;

use crate::check_help as help;
use crate::check_ui::{self, Cell, Col, Row};
use crate::found_points::Paired;
use crate::vegetation::Report;

/// The two files for maps, with their hover.
const MAPS: [(Map, &str, &str); 2] = [
    (
        Map::Shapefiles,
        "Shapefiles…",
        "For a GIS, in the line's coordinates: every finding with its work site, the sites, \
         their outlines and the questionable trees, zipped",
    ),
    (
        Map::Kml,
        "KML…",
        "For an earth viewer or a phone on site, in WGS 84: the same layers. Not in invented \
         or local coordinates: the places would be wrong",
    ),
];

/// The help of the grouping distance.
const DISTANCE_HELP: (&str, &str) = (
    "Findings no farther apart than this in plan belong to one work site, and so do findings \
     joined by a chain of such steps.",
    "Choose what a crew works through without moving on. A larger distance: fewer and larger \
     sites — along a forest edge one site can run over many spans; a smaller one: more and \
     smaller sites; 0: every place alone. It sorts the findings of this run only: no finding is \
     added, left out or changed, and the check is not run again (about 0.1 s for 100 000 \
     findings).",
);

/// What a run saved before the sites says.
pub const NO_PLACES: &str = "This run was saved before the work sites (2026-12-25), without the \
    span, class and margin of each point: run the check again for its sites.";

/// Which table the results show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shown {
    /// A row per span.
    #[default]
    Spans,
    /// A row per work site.
    Sites,
    /// The findings of the site chosen.
    Points,
}

/// A file for maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Map {
    /// Zipped shapefiles in the line's coordinates.
    Shapefiles,
    /// KML in WGS 84.
    Kml,
}

/// What the kept grouping was made of: the answer shown (runs, saved runs)
/// and the distance's bits.
type Key = (u64, u64, u64);

/// The findings of a report and their sites.
type Grouped = (Arc<Paired>, WorkSites);

/// More findings than these are grouped on a thread of their own.
const GROUPED_AT_ONCE: usize = 5_000;

/// Whether the sites of a report are there to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// They are.
    There,
    /// Being made on a thread.
    Making,
    /// A run saved without its points' places: it has none.
    NoPlaces,
}

/// The sites of the report shown, and how they are looked at.
#[derive(Default)]
pub struct SitesView {
    /// The table shown.
    pub shown: Shown,
    /// The site whose points are listed (its place in the sites).
    pub site: usize,
    /// The grouping kept, with the findings it groups.
    kept: Option<(Key, Grouped)>,
    /// A grouping being made on a thread ([`SitesView::look`]).
    making: Option<crate::off_thread::Piece<Key, Grouped>>,
    rows: check_ui::CachedRows<Key>,
    points: check_ui::CachedRows<(Key, usize)>,
    /// A box to bring into the views: its lowest and highest corners.
    pub go: Option<[[f64; 3]; 2]>,
    /// What the last file for maps came to, and whether it failed.
    message: Option<(String, bool)>,
}

impl SitesView {
    /// The findings of `report` (the `answer`th shown) and their sites at
    /// `distance`: grouped once per answer and distance. None: a run
    /// saved without its points' places.
    pub fn grouped(
        &mut self,
        report: &Report,
        answer: (u64, u64),
        distance: f64,
    ) -> Option<(&Paired, &WorkSites)> {
        if !report.placed {
            return None;
        }
        let key = (answer.0, answer.1, distance.to_bits());
        if self.kept.as_ref().is_none_or(|k| k.0 != key) {
            let list = self
                .list_of(answer)
                .unwrap_or_else(|| Arc::new(report.findings()));
            let sites = work_sites::work_sites(&*list, distance);
            self.take(key, (list, sites));
        }
        self.kept.as_ref().map(|(_, g)| (&*g.0, &g.1))
    }

    /// The findings kept of the same answer (grouped by another distance).
    fn list_of(&self, answer: (u64, u64)) -> Option<Arc<Paired>> {
        let (k, g) = self.kept.as_ref()?;
        ((k.0, k.1) == answer).then(|| g.0.clone())
    }

    /// Keeps the grouping made for `key`.
    fn take(&mut self, key: Key, grouped: Grouped) {
        if let Some(before) = self.kept.replace((key, grouped)) {
            crate::off_thread::dropped(before);
        }
        self.site = 0;
    }

    /// [`SitesView::grouped`] for a frame: many findings are grouped on a
    /// thread of their own, the same sites a few frames later (2026-12-27:
    /// five seconds of the frame in which the result of five routes came).
    /// One grouping at a time: of a distance dragged the last.
    pub(crate) fn look(
        &mut self,
        ctx: &egui::Context,
        report: &Report,
        answer: (u64, u64),
        distance: f64,
    ) -> Look {
        if !report.placed {
            return Look::NoPlaces;
        }
        let key = (answer.0, answer.1, distance.to_bits());
        if self.kept.as_ref().is_some_and(|k| k.0 == key) {
            return Look::There;
        }
        // (A thread that ended without its answer: made here.)
        let mut failed = false;
        if let Some(p) = &self.making {
            let of = p.key;
            match p.poll() {
                None if (of.0, of.1) == answer => return Look::Making,
                // Of a result gone: its answer is not waited for.
                None => {}
                Some(Some(made)) if (of.0, of.1) == answer => self.take(of, made),
                Some(Some(_)) => {}
                Some(None) => failed = true,
            }
            self.making = None;
            if self.kept.as_ref().is_some_and(|k| k.0 == key) {
                return Look::There;
            }
        }
        let many = report.grow.len() + report.fall.len() > GROUPED_AT_ONCE;
        if failed || !(many || crate::off_thread::wanted()) {
            self.grouped(report, answer, distance);
            return Look::There;
        }
        let list = self.list_of(answer);
        let (grow, fall) = (report.grow.clone(), report.fall.clone());
        self.making = Some(crate::off_thread::Piece::start(ctx, key, move |stop| {
            let list = list.unwrap_or_else(|| Arc::new(Paired::of(grow, fall)));
            if stop.is_set() {
                return None;
            }
            let sites = work_sites::work_sites(&*list, distance);
            Some((list, sites))
        }));
        Look::Making
    }

    /// Writes the findings and sites of `report` for maps, a finding at a
    /// time, by `save` (the name proposed, and what writes it to a path).
    /// `stale`: what changed since the run — then refused.
    #[allow(clippy::too_many_arguments)]
    pub fn map_file<R>(
        &mut self,
        what: Map,
        report: &Report,
        line: &ohl_line::Line,
        answer: (u64, u64),
        distance: f64,
        stale: Option<&str>,
        save: impl FnOnce(&str, &dyn Fn(&std::path::Path) -> Result<(), String>) -> R,
    ) -> Result<R, String> {
        if let Some(s) = stale {
            return Err(format!(
                "not written: {s} changed since this run; run it again first"
            ));
        }
        let (findings, sites) = self.grouped(report, answer, distance).ok_or(NO_PLACES)?;
        let questionable: Vec<_> = report
            .questionable
            .iter()
            .map(|q| (q.point, q.class, report.why(q)))
            .collect();
        let names = report.span_names(line);
        let early = report.early.as_ref();
        let unchecked = gis::Unchecked::of(line, early.map_or(&[], |e| &e.not_checked));
        let layers = gis::vegetation_layers(&gis::Vegetation {
            findings,
            sites,
            names: &names,
            questionable: &questionable,
            unchecked: &unchecked,
        });
        Ok(match what {
            Map::Shapefiles => save("vegetation-shapefiles.zip", &|path| {
                gis::write_shapefiles(path, &layers, &line.crs)
            }),
            Map::Kml => {
                // (Said before a place is asked for.)
                gis::to_wgs84(&line.crs)?;
                let head = early.map_or(String::new(), |e| {
                    let names: Vec<&str> = e.not_checked.iter().map(|u| u.0.as_str()).collect();
                    format!("{} ({}: {}). ", e.words(), e.why, names.join(", "))
                });
                let words = format!(
                    "{head}Vegetation and danger trees: {} findings in {} work sites, {} points of \
                     questionable trees; weather cases: {}",
                    findings.count(),
                    sites.sites.len(),
                    report.questionable_points,
                    report.cases.join(", ")
                );
                save("vegetation.kml", &|path| {
                    gis::write_kml(path, &layers, &line.crs, &line.name, &words)
                })
            }
        })
    }

    /// The buttons writing the files for maps, and what the last one came
    /// to.
    pub fn maps_ui(
        &mut self,
        ui: &mut egui::Ui,
        report: &Report,
        line: &ohl_line::Line,
        answer: (u64, u64),
        distance: f64,
        stale: Option<&str>,
    ) {
        ui.label("for maps:");
        for (what, name, hover) in MAPS {
            if ui.button(name).on_hover_text(hover).clicked() {
                let save = |name: &str, write: &dyn Fn(&std::path::Path) -> Result<(), String>| {
                    crate::job::save_file(name, write)
                };
                self.message = self
                    .map_file(what, report, line, answer, distance, stale, save)
                    .unwrap_or_else(|e| Some((e, true)));
            }
        }
        if let Some((m, error)) = &self.message {
            crate::menu::message(
                ui,
                egui::RichText::new(m).small(),
                error.then_some(ui.visuals().warn_fg_color),
            );
        }
    }

    /// The choice of the table and, for the sites, the grouping distance.
    /// The table to show (the spans' where there are no sites).
    pub fn choose(
        &mut self,
        ui: &mut egui::Ui,
        report: &Report,
        answer: (u64, u64),
        distance: &mut f64,
    ) -> Shown {
        let look = self.look(ui.ctx(), report, answer, *distance);
        let count = (look == Look::There)
            .then(|| self.kept.as_ref().map(|(_, g)| g.1.sites.len()))
            .flatten();
        ui.horizontal_wrapped(|ui| {
            ui.label("Table");
            ui.selectable_value(&mut self.shown, Shown::Spans, "by span")
                .on_hover_text("A row per span: what was found near it");
            let text = match count {
                Some(n) => format!("by work site ({n})"),
                None if look == Look::Making => "by work site (…)".into(),
                None => "by work site".into(),
            };
            let there = look != Look::NoPlaces;
            ohl_ui::in_row::whole_enabled(ui, "by-site", there, |ui| {
                ui.selectable_value(&mut self.shown, Shown::Sites, text)
                    .on_hover_text(
                        "The findings grouped into areas for the people who cut: a row each, \
                         the worst first",
                    )
                    .on_disabled_hover_text(NO_PLACES);
            });
            if !there {
                self.shown = Shown::Spans;
            }
            if self.shown == Shown::Points {
                let text = format!("points of site {}", self.site + 1);
                ui.selectable_value(&mut self.shown, Shown::Points, text);
            }
            if self.shown != Shown::Spans {
                ui.separator();
                let label = ui
                    .label("grouping distance [m]")
                    .on_hover_text(DISTANCE_HELP.1);
                if ui
                    .add(
                        egui::DragValue::new(distance)
                            .speed(0.5)
                            .range(0.0..=1000.0)
                            .update_while_editing(false),
                    )
                    .labelled_by(label.id)
                    .on_hover_text(DISTANCE_HELP.1)
                    .changed()
                {
                    // (The site chosen is another one now.)
                    self.shown = Shown::Sites;
                }
                help::question_both(ui, DISTANCE_HELP.0, DISTANCE_HELP.1);
            }
        });
        self.shown
    }

    /// The table of the sites, or of the points of the one chosen. `below`
    /// is kept free under it.
    pub fn table(
        &mut self,
        ui: &mut egui::Ui,
        report: &Report,
        line: &ohl_line::Line,
        answer: (u64, u64),
        distance: f64,
        below: f32,
    ) {
        match self.look(ui.ctx(), report, answer, distance) {
            Look::There => {}
            Look::Making => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Grouping the findings into work sites…");
                });
                return;
            }
            Look::NoPlaces => return,
        }
        let (shown, site) = (self.shown, self.site);
        let Some((key, (list, sites))) = &self.kept else {
            return;
        };
        // (Made only when rows or a file are.)
        let names = || report.span_names(line);
        let clicked = if shown == Shown::Points {
            let rows = self
                .points
                .get_or_build((*key, site), || point_rows(&**list, sites, site, &names()));
            check_ui::ResultTable::new(
                "vegetation-site-points",
                vec![
                    Col::text("Span"),
                    Col::text("Found"),
                    Col::num("Class"),
                    Col::num("x [m]"),
                    Col::num("y [m]"),
                    Col::num("z [m]"),
                    Col::num("Grow-in margin [m]"),
                    Col::num("Fall-in margin [m]"),
                ],
            )
            .rows_kept(rows)
            .no_filter()
            .span_structures(0)
            .csv("work-site-points.csv")
            .below(below)
            .ui(ui)
        } else {
            let rows = self
                .rows
                .get_or_build(*key, || site_rows(&**list, sites, &names(), report));
            check_ui::ResultTable::new(
                "vegetation-sites",
                vec![
                    Col::num("Site").tip("Numbered from the worst margin on"),
                    Col::num("Points")
                        .tip("Vegetation points found; one found at several spans counts once"),
                    Col::num("Grow-in [points]"),
                    Col::num("Fall-in [points]").tip(crate::vegetation::FALL_IN_POINTS),
                    Col::num("Worst grow-in [m]").tip(
                        "The smallest grow-in margin: how far its point is inside the required \
                         distance, growth and buffer included",
                    ),
                    Col::num("Worst fall-in [m]")
                        .tip("The smallest margin of a falling tree to the allowance"),
                    Col::num("Size [m]").tip(
                        "Its length (its two points farthest apart) × its width square to that, \
                         of the points: crowns beyond them and the room to work not counted",
                    ),
                    Col::num("Area [m²]").tip("Inside the outline of its points"),
                    Col::num("Middle x, y [m]").tip("The mean of its points, line coordinates"),
                    Col::text("Spans").tip("The spans its points were found at"),
                ],
            )
            .rows_kept(rows)
            .no_filter()
            .csv("work-sites.csv")
            .full_csv_with(
                "work-site-points.csv",
                "Every finding of every site: its site, span, structures, class, place and \
                 margins",
                |out| {
                    work_sites::write_site_points_csv(out, sites, &**list, &names())?;
                    // Ended early: the sections not checked last.
                    for (section, _) in report.early.iter().flat_map(|e| &e.not_checked) {
                        let section = ohl_core::text::csv_field(section);
                        writeln!(out, "{},{section},,,,,,,,,", ohl_document::NOT_CHECKED)?;
                    }
                    Ok(())
                },
            )
            .below(below)
            .ui(ui)
        };
        let Some(k) = clicked else {
            return;
        };
        let Some(s) = sites
            .sites
            .get(if shown == Shown::Points { site } else { k })
        else {
            return;
        };
        if shown == Shown::Points {
            self.go = s.findings.get(k).map(|&f| [list.at(f).point; 2]);
        } else {
            (self.shown, self.site) = (Shown::Points, k);
            self.go = Some(extent(s));
        }
    }
}

/// The box round site `s`.
fn extent(s: &work_sites::WorkSite) -> [[f64; 3]; 2] {
    let mut out = [
        [f64::INFINITY, f64::INFINITY, s.heights[0]],
        [f64::NEG_INFINITY, f64::NEG_INFINITY, s.heights[1]],
    ];
    for p in &s.outline {
        for k in 0..2 {
            out[0][k] = out[0][k].min(p[k]);
            out[1][k] = out[1][k].max(p[k]);
        }
    }
    out
}

/// A row per site; after them, where the run ended early, one per section
/// not checked.
fn site_rows(
    list: &dyn Findings,
    sites: &WorkSites,
    names: &[SpanName],
    report: &Report,
) -> Vec<Row> {
    let not_checked = |(section, _): &(String, u64)| {
        let mut cells = vec![Cell::text(ohl_document::NOT_CHECKED).bad(true)];
        cells.extend((1..9).map(|_| Cell::text("-")));
        cells.push(Cell::text(format!("section {section}")));
        Row::new(cells, true)
    };
    let count = |n: usize| Cell::sorted(n.to_string(), n as f64);
    let margin = |k: Option<usize>, of: fn(&Finding) -> Option<f64>| {
        Cell::margin(k.and_then(|k| of(&list.at(k))))
    };
    sites
        .sites
        .iter()
        .enumerate()
        .map(|(k, s)| {
            Row::new(
                vec![
                    count(k + 1),
                    count(s.points),
                    count(s.grow_in),
                    count(s.fall_in),
                    margin(s.worst_grow, |f| f.grow),
                    margin(s.worst_fall, |f| f.fall),
                    Cell::sorted(format!("{:.1} × {:.1}", s.length, s.width), s.length),
                    Cell::num(Some(s.area), 0),
                    Cell::sorted(
                        format!("{:.1}, {:.1}", s.centre[0], s.centre[1]),
                        s.centre[0],
                    ),
                    Cell::text(work_sites::spans_words(s, names)),
                ],
                true,
            )
        })
        .chain(
            report
                .early
                .iter()
                .flat_map(|e| &e.not_checked)
                .map(not_checked),
        )
        .collect()
}

/// A row per finding of site `site`, the worst first.
fn point_rows(list: &dyn Findings, sites: &WorkSites, site: usize, names: &[SpanName]) -> Vec<Row> {
    sites
        .sites
        .get(site)
        .map_or(&[][..], |s| &s.findings)
        .iter()
        .map(|&k| {
            let f = list.at(k);
            let name = names.get(f.span as usize).cloned().unwrap_or_default();
            Row::new(
                vec![
                    Cell::span(&name.section, name.span),
                    Cell::text(f.kind()),
                    Cell::sorted(f.class.to_string(), f64::from(f.class)),
                    Cell::num(Some(f.point[0]), 2),
                    Cell::num(Some(f.point[1]), 2),
                    Cell::num(Some(f.point[2]), 2),
                    Cell::margin(f.grow),
                    Cell::margin(f.fall),
                ],
                true,
            )
            .export(name.structures)
        })
        .collect()
}
