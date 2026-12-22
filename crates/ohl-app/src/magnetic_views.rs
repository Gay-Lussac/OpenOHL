// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Magnetic field window's model settings and views (decided
//! 2026-10-29): the wires' pieces and how much of the line is modelled,
//! the levels drawn (a rule table: value, colour, shown), isolines from
//! above, the field in every cross-section panel open (vertical cuts:
//! what happens near buildings) and volumes over spans (isosurfaces in the
//! 3D view). Every setting says what it changes in the results and an
//! estimate of the time it takes on this computer (from the last run's
//! speed, else a short measurement); each run then says what it measured
//! (how far the drawings lie off their levels, what the wires left out
//! change).

use std::sync::Arc;

use eframe::egui;
use ohl_electrical::contour::Mesh;
use ohl_electrical::field_views::{self, CutValues, Deviation, VerticalCut};
use ohl_electrical::magnetic::{self, Wires3d};

use super::{MagneticFieldWindow, Spans, Stations};
use crate::field_common::FieldPage;
use crate::field_overlay::{self, Level, Overlay};
use crate::job::Job;
use crate::model::Model;
use crate::worked_part::Why;

/// Volumes and panel cuts reach this far above the highest wire, m.
pub const ABOVE: f64 = 10.0;

/// Until a run measured the speed here: a computation lasting more than a
/// few seconds runs at about half the speed of a short measurement on a
/// laptop (measured 2026-10-29: 1.28 M points/s falling to 0.6 M/s after
/// 5 s on all cores).
pub(crate) const SUSTAINED: f64 = 2.0;

/// Isolines from above over the spans ticked (decided 2026-10-30), the
/// grid's step.
#[derive(Debug, Clone, PartialEq)]
pub struct Above {
    /// Between the grid's points, m.
    pub step: f64,
}

/// A volume over the spans ticked (decided 2026-10-30: "volumes and
/// results computed only on selected spans"): one along each run of
/// ticked spans following each other.
#[derive(Debug, Clone, PartialEq)]
pub struct VolumeSetup {
    /// The fine lattice's step, m.
    pub step: f64,
    /// How far each side of the axis, m (decided 2026-11-01: a limit's
    /// surface may reach farther than the profiles' width).
    pub width: f64,
}

/// A cross-section panel's cut as computed: where, and the run it was
/// computed from.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelKey {
    /// The plane's point on the axis.
    pub origin: [f64; 2],
    /// To the right looking ahead.
    pub right: [f64; 2],
    /// To either side, m.
    pub width: f64,
    /// From this elevation to the next, m.
    pub heights: [f64; 2],
    /// The step, m.
    pub step: f64,
    /// The run (its generation).
    pub run: u64,
}

/// A panel cut computed: its values, how far its isolines lie off the
/// levels asked then (level, deviation), and the wires left out's change.
#[derive(Debug, Clone)]
pub struct PanelCut {
    /// Where.
    pub key: PanelKey,
    /// The values, µT.
    pub values: Arc<CutValues>,
    /// Per level: how far the isolines lie off it.
    pub deviation: Vec<(f64, Option<Deviation>)>,
    /// What the wires left out change ([`magnetic::Settings::modelled_within`]).
    pub left_out: Option<Deviation>,
    /// Pieces taken.
    pub pieces: usize,
}

/// The cuts of the cross-section panels: computed one batch at a time.
#[derive(Default)]
pub struct PanelCuts {
    /// The batch running.
    pub job: Job<Vec<PanelCut>>,
    /// The cuts computed for the panels open.
    pub done: Vec<PanelCut>,
    /// Counted up when `done` changes.
    pub generation: u64,
    /// Why the last batch failed.
    pub error: Option<String>,
    /// The batch's progress.
    pub progress: Option<Arc<field_views::Progress>>,
}

impl PanelCuts {
    /// The batch's progress bar while it runs (both field windows).
    pub fn progress_ui(&self, ui: &mut egui::Ui) {
        let Some(p) = self.progress.as_ref().filter(|_| self.job.running()) else {
            return;
        };
        let total = p.total.load(std::sync::atomic::Ordering::Relaxed).max(1);
        let done = p.done.load(std::sync::atomic::Ordering::Relaxed);
        let stage = p.stage();
        ui.add(
            egui::ProgressBar::new(done as f32 / total as f32)
                .show_percentage()
                .text(if stage.is_empty() {
                    format!("cross-section cuts: {done} of {total}")
                } else {
                    format!("cross-section cuts: {stage}")
                }),
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }
}

/// The wires' straight pieces as solved (for the estimates).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PieceStats {
    /// Pieces, every subconductor's.
    pub count: usize,
    /// The longest, m.
    pub longest: f64,
    /// The most a wire lies off them, m.
    pub off: f64,
    /// Every subconductor's length, m.
    pub length: f64,
    /// The line's length in plan along its spans, m.
    pub line: f64,
    /// Its spans.
    pub spans: usize,
    /// Sections not calculated because their routes are not worked on:
    /// in the pieces and their length by an estimate, in neither the
    /// longest nor the most off; on a large line those no view has shown
    /// yet too.
    pub not_worked: usize,
    /// Why.
    pub why: Why,
}

impl PieceStats {
    /// What is said of the sections estimated; none: every one is solved.
    pub(crate) fn estimated(&self) -> String {
        if self.not_worked == 0 {
            return String::new();
        }
        format!(
            " {} section(s) {}: their pieces estimated from the others'; a run solves the \
             whole line first.",
            self.not_worked,
            self.why.what()
        )
    }

    /// The mean span's length, m.
    pub fn span(&self) -> f64 {
        if self.spans == 0 {
            400.0
        } else {
            self.line / self.spans as f64
        }
    }
}

/// "≈ 12 s", "≈ 3.5 min".
pub(crate) fn duration(s: f64) -> String {
    if s < 1.0 {
        "under a second".into()
    } else if s < 90.0 {
        format!("≈ {s:.0} s")
    } else if s < 5400.0 {
        format!("≈ {:.1} min", s / 60.0)
    } else {
        format!("≈ {:.1} h", s / 3600.0)
    }
}

/// The wires' straight pieces as solved in weather case `case` (index
/// into the model's cases), the earth wires' with `earth_wires`, and the
/// line's length along `spans`.
pub(crate) fn piece_stats(
    model: &Model,
    spans: &[(String, String)],
    case: usize,
    earth_wires: bool,
) -> PieceStats {
    let mut st = PieceStats::default();
    for (a, b) in spans.iter() {
        if let (Some(a), Some(b)) = (model.line.structure(a), model.line.structure(b)) {
            st.line += (b.position[0] - a.position[0]).hypot(b.position[1] - a.position[1]);
            st.spans += 1;
        }
    }
    if let Some(solved) = model.cases.get(case) {
        for shape in solved.shapes.iter() {
            let Some(section) = model.line.sections.iter().find(|s| s.id == shape.section) else {
                continue;
            };
            if section.system.is_none() && !earth_wires {
                continue;
            }
            let subs = section.bundle_offsets().len().max(1);
            for sp in &shape.spans {
                st.off = st.off.max(sp.polyline_error);
                for w in sp.points.windows(2) {
                    let l = ((w[1][0] - w[0][0]).powi(2)
                        + (w[1][1] - w[0][1]).powi(2)
                        + (w[1][2] - w[0][2]).powi(2))
                    .sqrt();
                    st.count += subs;
                    st.length += l * subs as f64;
                    st.longest = st.longest.max(l);
                }
            }
        }
        // Not worked on (Versions › Working on…): the run solves them too, so
        // its time counts them — their spans' chords, in as many pieces a
        // span as the others'.
        if solved.covers.is_some() {
            let held: Vec<&ohl_line::solve::SectionShape> = solved.shapes.iter().collect();
            let spans: usize = held.iter().map(|s| s.spans.len()).sum();
            let pieces: usize = held
                .iter()
                .flat_map(|s| &s.spans)
                .map(|s| s.points.len().saturating_sub(1))
                .sum();
            let each = pieces as f64 / spans.max(1) as f64;
            let drawn = model.not_calculated();
            for section in model
                .line
                .sections
                .iter()
                .filter(|s| !solved.holds(&s.id) && (s.system.is_some() || earth_wires))
            {
                let Some(d) = drawn.get(&section.id) else {
                    continue;
                };
                let subs = section.bundle_offsets().len().max(1);
                st.not_worked += 1;
                st.why = d.why;
                for p in d.spans.iter().filter(|p| p.len() > 1) {
                    let (a, b) = (p[0], p[p.len() - 1]);
                    let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2))
                        .sqrt();
                    st.count += (each * subs as f64).ceil() as usize;
                    st.length += l * subs as f64;
                }
            }
        }
    }
    st
}

/// A deviation in words.
pub fn off_text(d: &Option<Deviation>) -> String {
    match d {
        Some(d) => format!(
            "half within {:.2} %, nine in ten within {:.2} %, at most {:.1} % ({} points)",
            d.median * 100.0,
            d.p90 * 100.0,
            d.max * 100.0,
            d.points
        ),
        None => "no line".into(),
    }
}

/// Where a level lies when it draws nothing: `above`, the share of the
/// values at or above it.
pub(crate) fn nowhere(above: f64) -> &'static str {
    if above >= 1.0 {
        "the field is above it everywhere shown (widen the view to see it)"
    } else {
        "not reached"
    }
}

impl MagneticFieldWindow {
    /// The wires' pieces in the weather case chosen, listed once per
    /// version of the line and case.
    pub(super) fn piece_stats(&mut self, model: &Model) -> PieceStats {
        // (The case's solution too: a case solved when needed, after.)
        let key = (
            model.line_version,
            self.common.case,
            model.cases.get(self.common.case).map(|c| c.serial),
        );
        if let Some((k, s)) = &self.common.pieces_seen
            && *k == key
        {
            return *s;
        }
        let spans = self.common.spans(model);
        let st = piece_stats(model, &spans, self.common.case, self.earth_wires);
        self.common.pieces_seen = Some((key, st));
        st
    }

    /// The pieces with the piece length asked: about the length over the
    /// piece length, at least the solver's.
    fn pieces_with(&self, st: &PieceStats, length: Option<f64>) -> f64 {
        match length {
            Some(l) if l > 0.0 => (st.length / l).max(st.count as f64),
            _ => st.count as f64,
        }
    }

    /// Seconds per piece and point: the last run's speed here, else a
    /// short measurement made slower by [`SUSTAINED`]; and where it comes
    /// from.
    fn rate(&self) -> (f64, &'static str) {
        match self.common.rate {
            Some(r) => (r, "at the last run's speed"),
            None => (
                magnetic::seconds_per_piece_point() * SUSTAINED,
                "measured briefly on this computer",
            ),
        }
    }

    /// The setup of the model and the views (sections 3 and 4).
    pub(super) fn views_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let st = self.piece_stats(model);
        let (rate, rate_from) = self.rate();
        let pieces = self.pieces_with(&st, self.common.piece_length);
        // The wires a view takes (modelled within): the share of the line
        // within the distance either side of the view.
        let line = st.line.max(1.0);
        let taken = |d: Option<f64>, extent: f64| -> f64 {
            match d {
                Some(d) => pieces * ((2.0 * d + extent) / line).min(1.0),
                None => pieces,
            }
        };
        let page = self.common.page;
        let flat = self.two_d_page();
        if let Some(a) = crate::check_ui::section(ui, 4, "Model", Some(page.guide())) {
            self.common.guide = Some(a);
        }
        // Folded by default (decided 2026-10-31: the setup easy to read):
        // each setting with its effect and time when opened; only what the
        // page's method takes (decided 2026-11-12).
        egui::CollapsingHeader::new(match (page, flat) {
            (_, true) => "Earth wires",
            (FieldPage::Profiles, false) => "Earth wires, jumpers, wire pieces",
            _ => "Earth wires, jumpers, wire pieces, the wires modelled",
        })
        .id_salt("magnetic-field-model-fold")
        .default_open(false)
        .show(ui, |ui| {
            self.model_inputs_ui(ui);
            if flat {
                return;
            }
        egui::Grid::new("magnetic-field-model")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                ui.label("Wire pieces");
                ui.horizontal(|ui| {
                    let mut finer = self.common.piece_length.is_some();
                    ui.radio_value(&mut finer, false, "as solved");
                    ui.radio_value(&mut finer, true, "at most");
                    if !finer {
                        self.common.piece_length = None;
                    } else {
                        let l = self.common.piece_length.get_or_insert(1.0);
                        crate::style::field(
                            ui,
                            egui::DragValue::new(l).range(0.1..=50.0).speed(0.1).suffix(" m"),
                        )
                        .on_hover_text(
                            "The longest straight piece of a wire: shorter, a field closer to the \
                             curved wire's (a few hundredths of a per cent at 10 m), longer to \
                             compute in proportion",
                        );
                    }
                });
                ui.end_row();
                ui.label("");
                // One short line (the counts and the time), the rest behind
                // its (?) (decided 2026-11-12: no grey paragraphs).
                let solver = format!(
                    "As solved: {} pieces, the longest {:.1} m; a wire lies at most {:.1} mm off them.{}",
                    st.count,
                    st.longest,
                    st.off * 1e3,
                    st.estimated()
                );
                let (short, text) = match self.common.piece_length {
                    Some(l) if st.longest > 0.0 => {
                        let parts = (st.longest / l).ceil().max(1.0);
                        let off = st.off / (parts * parts);
                        let times = pieces / (st.count.max(1) as f64);
                        (
                            format!(
                                "≈ {pieces:.0} pieces, at most {:.2} mm off the wire; time × {times:.1}",
                                off * 1e3
                            ),
                            format!(
                                "{solver} At most {l} m: ≈ {pieces:.0} pieces, at most {:.2} mm off; the \
                                 field changes by about the wire's offset over the distance to it (at \
                                 1 m from a conductor ≈ {:.2} %, at 10 m ≈ {:.3} %, instead of {:.2} % \
                                 and {:.3} %). Time × {times:.1}.",
                                off * 1e3,
                                off * 100.0,
                                off * 10.0,
                                st.off * 100.0,
                                st.off * 10.0,
                            ),
                        )
                    }
                    _ => (
                        format!(
                            "{} pieces, at most {:.1} mm off the wire: ≈ {:.3} % at 10 m",
                            st.count,
                            st.off * 1e3,
                            st.off * 10.0
                        ),
                        format!(
                            "{solver} The field changes by about the wire's offset over the \
                             distance to it: ≈ {:.2} % at 1 m from a conductor, ≈ {:.3} % at 10 m.",
                            st.off * 100.0,
                            st.off * 10.0
                        ),
                    ),
                };
                crate::check_help::explain(
                    ui,
                    &short,
                    &format!(
                        "{text} Each straight piece's field is exact (Biot–Savart in closed \
                         form); the only error of the pieces is how far the wire curves away from \
                         them (the sagitta, falling with the square of the piece's length). \
                         Shorter pieces are placed on the curve through the solver's points; \
                         where it kinks (a spacer, a clamp) on the chord."
                    ),
                );
                ui.end_row();
                // The cut-off: cuts and volumes only (profiles take the
                // whole line).
                if page == FieldPage::Profiles {
                    return;
                }
                ui.label("Modelled");
                // No "whole line" choice (decided 2026-11-12: far too long to
                // compute; a larger distance simulates it).
                ui.horizontal(|ui| {
                    ui.label("wires within");
                    let d = self
                        .modelled_within
                        .get_or_insert(crate::magnetic_field::CUTOFF);
                    crate::style::field(
                        ui,
                        egui::DragValue::new(d)
                            .range(50.0..=100_000.0)
                            .speed(10.0)
                            .suffix(" m"),
                    )
                    .on_hover_text(
                        "The wires farther than this from a cut or volume are left out. \
                         Larger: closer to the whole line's field, longer to compute (a \
                         distance longer than the line takes every wire).",
                    );
                    ui.label("of a cut or volume");
                });
                ui.end_row();
                ui.label("");
                let d = self.modelled_within.unwrap_or(crate::magnetic_field::CUTOFF);
                crate::check_help::explain(
                    ui,
                    &format!(
                        "≈ {:.0} of {:.0} pieces for one span; each run says what the rest change",
                        taken(Some(d), st.span()),
                        pieces
                    ),
                    &format!(
                        "Cuts and volumes take the wires within {d:.0} m only: quicker; each run \
                         computes the whole line's field at some of their points and says the \
                         difference (on a real line 2 km changed it by at most 0.03 %). The NISV \
                         guide asks for at least five times the 1 µT reach before and after (said \
                         for the profiles). Profiles, grids and points always take the whole line."
                    ),
                );
                ui.end_row();
            });
        // The drawings of the model: the pieces of a span, (magnetic)
        // the wires modelled.
        let per_span =
            (st.span() / self.common.piece_length.unwrap_or(st.longest).max(0.1)).ceil() as usize;
        ui.horizontal(|ui| {
            crate::field_help::pieces(ui, per_span);
            if page != FieldPage::Profiles {
                crate::field_help::modelled(ui, self.modelled_within);
            }
        });
            });
        // The levels: drawn in cuts and volumes, not on a profile (its
        // plot draws the limit).
        if page == FieldPage::Profiles {
            return;
        }
        if let Some(a) = crate::check_ui::section(ui, 5, "Views and levels", Some(page.guide())) {
            self.common.guide = Some(a);
        }
        // The levels: a rule table.
        ui.horizontal(|ui| {
            ui.label("Levels drawn [µT]");
            crate::check_help::question(
                ui,
                "The isolines and surfaces drawn at these values, each in its colour, ticked to \
                 draw it: display only, none is a limit (give the limit in 2 Scope; + the limit \
                 adds it here). More levels: more surfaces to draw in a volume.",
            );
        });
        let mut remove = None;
        egui::Grid::new("magnetic-field-levels")
            .spacing([8.0, 2.0])
            .show(ui, |ui| {
                for (k, l) in self.common.levels.iter_mut().enumerate() {
                    ui.checkbox(&mut l.on, "");
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut l.value)
                            .range(0.001..=100_000.0)
                            .speed(0.01)
                            .suffix(" µT"),
                    )
                    .on_hover_text("An isoline (a surface in a volume) drawn at this value");
                    ui.color_edit_button_srgb(&mut l.rgb);
                    if ui
                        .small_button("×")
                        .on_hover_text("Remove this level")
                        .clicked()
                    {
                        remove = Some(k);
                    }
                    ui.end_row();
                }
            });
        if let Some(k) = remove {
            self.common.levels.remove(k);
        }
        ui.horizontal(|ui| {
            if ui.small_button("+ level").clicked() {
                let v = self.common.levels.last().map_or(1.0, |l| l.value * 10.0);
                self.common.levels.push(Level {
                    value: v,
                    rgb: [180, 90, 220],
                    on: true,
                });
            }
            if let Some(l) = self.common.limit
                && !self.common.levels.iter().any(|x| x.value == l)
                && ui.small_button(format!("+ the limit ({l} µT)")).clicked()
            {
                self.common.levels.push(Level {
                    value: l,
                    rgb: [230, 50, 50],
                    on: true,
                });
            }
            if page == FieldPage::Cuts {
                ui.checkbox(&mut self.common.fill, "colour the cuts by band");
            }
        });
        // The cross-section panels: cuts of their own (the cuts' page).
        if page != FieldPage::Cuts {
            return;
        }
        egui::Grid::new("magnetic-field-views")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                // The cross-section panels.
                if self.common.panel.job.running() {
                    ui.label("");
                    self.common.panel.progress_ui(ui);
                    ui.end_row();
                }
                ui.label("Cross-sections");
                ui.horizontal(|ui| {
                    let mut on = self.common.in_cuts.is_some();
                    ui.checkbox(&mut on, "also in any cross-section panel I open, every")
                        .on_hover_text(
                            "Besides the cuts asked in the table: the field in every \
                             cross-section panel you open (C), computed when it opens or moves",
                        );
                    if !on {
                        self.common.in_cuts = None;
                    } else {
                        let s = self.common.in_cuts.get_or_insert(1.0);
                        crate::style::field(
                            ui,
                            egui::DragValue::new(s).range(0.05..=10.0).speed(0.05).suffix(" m"),
                        )
                        .on_hover_text(
                            "The step of a panel's points: finer, isolines closer to their levels, \
                             four times the points at half the step",
                        );
                    }
                });
                ui.end_row();
                if let Some(step) = self.common.in_cuts {
                    let points = (100.0 / step + 1.0) * (70.0 / step + 1.0);
                    ui.label("");
                    crate::check_help::explain(
                        ui,
                        &format!(
                            "≈ {points:.0} points, {} per panel ({rate_from})",
                            duration(points * taken(self.modelled_within, 0.0) * rate)
                        ),
                        &format!(
                            "A cut of ±50 m × 70 m, computed after a run whenever a panel opens or \
                             moves. Isolines are drawn straight between points {step} m apart (each \
                             cut says how far they lie off their levels). Open a cross-section (C) \
                             at a building: the panel shows the field in its plane, the ground, the \
                             LiDAR points and the line. Cells coloured by the highest level at or \
                             below their value (optional), the levels' isolines over them. Not \
                             under the ground."
                        ),
                    );
                    ui.end_row();
                }
            });
    }

    /// The sizes of what the table asks (section 3, 3D; decided 2026-10-31:
    /// one line under the table): the isolines from above' step, the
    /// cuts' width, step and reach, the volumes' step, each with how long
    /// it takes.
    pub(super) fn sizes_ui(&mut self, ui: &mut egui::Ui, model: &Model, spans: &Spans) {
        let st = self.piece_stats(model);
        let (rate, rate_from) = self.rate();
        let pieces = self.pieces_with(&st, self.common.piece_length);
        let line = st.line.max(1.0);
        let taken = |d: Option<f64>, extent: f64| -> f64 {
            match d {
                Some(d) => pieces * ((2.0 * d + extent) / line).min(1.0),
                None => pieces,
            }
        };
        let n_levels = field_overlay::shown(&self.common.levels).len().max(1) as f64;
        // The cuts as the engine places them (on the alignment); why the
        // others cannot be.
        let (placed, unplaced) = self.common.span_pick.cut_places(model, spans);
        let cuts = placed.len();
        let runs = self.common.span_pick.volume_runs(model, spans);
        let ticked: usize = runs.iter().map(|r| r.1).sum();
        egui::Grid::new("magnetic-field-sizes")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                // The cuts' page: the cuts; the volumes' page: the volumes.
                if self.common.page == FieldPage::Cuts {
                    ui.label("Cut size");
                    ui.horizontal(|ui| {
                        ui.label("±");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.common.cut_width)
                                .range(5.0..=500.0)
                                .speed(1.0)
                                .suffix(" m"),
                        )
                        .on_hover_text(
                            "The cut's half width across the line: wider, more points, the low \
                             levels' isolines inside it",
                        );
                        ui.label("every");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.common.cut_step)
                                .range(0.05..=10.0)
                                .speed(0.05)
                                .suffix(" m"),
                        )
                        .on_hover_text(
                            "The step between the cut's points: finer, isolines closer to their \
                             levels, four times the points at half the step",
                        );
                        ui.label("up to");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.common.cut_above)
                                .range(0.0..=100.0)
                                .speed(0.5)
                                .suffix(" m"),
                        )
                        .on_hover_text(
                            "How far over the highest wire the cut reaches: higher, more points",
                        );
                        ui.label("over the highest wire");
                    });
                    ui.end_row();
                    let points =
                        (2.0 * self.common.cut_width / self.common.cut_step + 1.0) * (70.0 / self.common.cut_step + 1.0);
                    ui.label("");
                    crate::check_help::explain(
                        ui,
                        &format!(
                            "{cuts} cut(s) asked: ≈ {points:.0} points each, {} per cut ({rate_from})",
                            duration(points * taken(self.modelled_within, 0.0) * rate)
                        ),
                        "Each cut asked in the table (+ station) is a vertical plane across its \
                         span, its isolines at the levels (5); Results › Open cut shows it on the \
                         wires. Every point's value is exact; an isoline is drawn straight between \
                         points: measured, 1 m (default) keeps the 1 and 3 µT isolines within \
                         0.03 % of their level, those of 10 µT and more near the wires within 7 % \
                         (0.5 m: 1.5 %, four times the points). The cut is a vertical plane at the alignment station of its place in the \
                         span (between its structures' stations), perpendicular to the alignment — \
                         at an angle point along the bisector — as a cross-section panel opened \
                         there; from the lowest ground to this far over the highest wire.",
                    );
                    ui.end_row();
                    for why in &unplaced {
                        ui.label("");
                        ui.colored_label(ui.visuals().warn_fg_color, format!("No cut placed: {why}."));
                        ui.end_row();
                    }
                } else {
                    ui.label("Volume size");
                    ui.horizontal(|ui| {
                        let v = self.common.volume.get_or_insert(VolumeSetup {
                            step: 2.0,
                            width: self.common.width,
                        });
                        ui.label(format!(
                            "{ticked} span(s) with Volume ticked ({} volume(s)), ±",
                            runs.len(),
                        ));
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut v.width)
                                .range(1.0..=2000.0)
                                .speed(1.0)
                                .suffix(" m"),
                        )
                        .on_hover_text(
                            "The volume's half width across the line: wider, a low level's surface \
                             inside the box, more points",
                        );
                        ui.label("every");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut v.step)
                                .range(0.25..=20.0)
                                .speed(0.05)
                                .suffix(" m"),
                        )
                        .on_hover_text(
                            "The lattice step: halving it takes 4 to 8 times as long and places the \
                             surfaces closer to their levels",
                        );
                    });
                    ui.end_row();
                    if let (Some(v), true) = (&self.common.volume, ticked > 0) {
                        let n = ticked as f64;
                        let full =
                            n * (st.span() / v.step) * (2.0 * v.width / v.step) * (70.0 / v.step);
                        let share = self.common.volume_share.unwrap_or(0.5);
                        let t = full * share * taken(self.modelled_within, st.span() * n) * rate;
                        ui.label("");
                        crate::check_help::explain(
                            ui,
                            &format!(
                                "{n:.0} span(s) of ≈ {:.0} m: ≈ {:.1} M points, ≈ {:.0} % computed \
                                 ({}), {} ({rate_from}); {} levels",
                                st.span(),
                                full / 1e6,
                                share * 100.0,
                                if self.common.volume_share.is_some() {
                                    "as in the last run"
                                } else {
                                    "a guess until a run"
                                },
                                duration(t),
                                n_levels
                            ),
                            "Halving the step takes about 4 to 8 times as long and places the \
                             surfaces closer to their levels: on a real line 2 m put the 1 µT \
                             surface within 0.05 % for nine points in ten, the 10 µT one within 1 %, \
                             the 100 µT one (a thin tube around each conductor) within 15 % — 1 m \
                             within 0.01 %, 0.3 % and 4 %. Results › Show in 3D turns the 3D view to \
                             it. A coarse lattice first (4 steps apart), then the fine one only where a \
                             level passes, near the wires, and wherever a surface goes on; every \
                             lattice point is computed in full, only the surface between the points \
                             is interpolated. Drawn translucent in the 3D view, each level in its \
                             colour. Spans with Volume ticked that follow each other make one \
                             volume (no seam at the structures).",
                        );
                        ui.end_row();
                    }
                }
            });
    }

    /// What the run will compute and about how long it takes (decided
    /// 2026-10-31: a summary beside Run; 2026-11-12: the page shown), as
    /// "Run: 2D cuts at 3 stations, from the 3D model, ≈ 4 s".
    pub(super) fn summary(&mut self, model: &Model) -> String {
        let spans = self.common.spans(model);
        let n = self.common.span_pick.chosen(model, &spans).0.len();
        let st = self.piece_stats(model);
        let (rate, _) = self.rate();
        let pieces = self.pieces_with(&st, self.common.piece_length);
        match self.common.page {
            FieldPage::Profiles => {
                let profiles = match &self.common.stations {
                    Stations::EverySpan => n,
                    Stations::Beside { .. } => 2 * n,
                    Stations::One { .. } => 1,
                };
                let across = (2.0 * self.common.width / self.common.step.max(0.01)).round() + 1.0;
                let given = self.common.points.as_ref().map_or(0, |p| p.1.len());
                let points = if given > 0 {
                    format!(" + {given} point(s)")
                } else {
                    String::new()
                };
                if self.common.two_d {
                    format!(
                        "Run: 2D profiles, {profiles} profile(s){points}, 2D only (infinite \
                         straight conductors) — in a moment"
                    )
                } else {
                    format!(
                        "Run: 2D profiles, {profiles} profile(s){points}, from the 3D model — {}",
                        duration((profiles as f64 * across + given as f64) * pieces * rate)
                    )
                }
            }
            FieldPage::Cuts => {
                let cuts = self.common.span_pick.cuts_asked(model, &spans).len();
                let more = self.common.buildings.as_ref().map_or(0, |b| b.cuts.len());
                let cut_points = (2.0 * self.common.cut_width / self.common.cut_step + 1.0)
                    * (70.0 / self.common.cut_step + 1.0);
                let line = st.line.max(1.0);
                let taken = match self.modelled_within {
                    Some(d) => pieces * ((2.0 * d) / line).min(1.0),
                    None => pieces,
                };
                format!(
                    "Run: 2D cuts, {} cut(s), from the 3D model — {}",
                    cuts + more,
                    duration((cuts + more) as f64 * cut_points * taken * rate)
                )
            }
            FieldPage::Volumes => {
                let runs = self.common.span_pick.volume_runs(model, &spans);
                let volume_spans = runs.iter().map(|r| r.1).sum::<usize>();
                let points = self.common.volume.as_ref().map_or(0.0, |v| {
                    volume_spans as f64
                        * (st.span() / v.step)
                        * (2.0 * v.width / v.step)
                        * (70.0 / v.step)
                        * self.common.volume_share.unwrap_or(0.5)
                });
                format!(
                    "Run: 3D volumes, {} volume(s) over {volume_spans} span(s) — {}",
                    runs.len(),
                    duration(points * pieces * rate)
                )
            }
        }
    }

    /// The results of the views: what each measured.
    pub(super) fn views_results_ui(
        &self,
        ui: &mut egui::Ui,
        m: &magnetic::MagneticField,
        meshes: &[(f64, Arc<Mesh>)],
    ) {
        let mut mesh_at = meshes.iter();
        let levels = field_overlay::shown(&self.common.levels);
        if m.grids.is_empty()
            && m.volumes.is_empty()
            && self.common.panel.done.is_empty()
            && !self.common.panel.job.running()
        {
            return;
        }
        ui.separator();
        ui.strong("Views");
        self.common.panel.progress_ui(ui);
        let small = |ui: &mut egui::Ui, t: String| {
            ui.label(egui::RichText::new(t).small());
        };
        // From above: per level, the span whose isolines lie farthest off.
        for (k, l) in self.run_levels.iter().enumerate() {
            if m.grids.is_empty() {
                break;
            }
            let worst = m
                .grids
                .iter()
                .filter_map(|g| Some((g, g.deviation.get(k).copied().flatten()?)))
                .max_by(|a, b| a.1.max.total_cmp(&b.1.max));
            let everywhere = m
                .grids
                .iter()
                .all(|g| g.points.iter().all(|p| p.b_ut >= *l));
            small(
                ui,
                match worst {
                    Some((g, d)) => format!(
                        "From above ({} spans), {l} µT: the isolines lie off the level by {} — the farthest in {}–{}",
                        m.grids.len(),
                        off_text(&Some(d)),
                        g.from,
                        g.to
                    ),
                    None => format!(
                        "From above, {l} µT: {}",
                        nowhere(if everywhere { 1.0 } else { 0.0 })
                    ),
                },
            );
        }
        for v in &m.volumes {
            let vv = &v.values;
            small(
                ui,
                format!(
                    "Volume {}–{}: {} of {} lattice points computed ({} m apart), {} pieces{}",
                    v.from,
                    v.to,
                    vv.computed,
                    vv.full,
                    vv.bounds.step,
                    v.pieces,
                    match &v.left_out {
                        Some(d) => format!(
                            "; the wires left out change the field by {}",
                            off_text(&Some(*d))
                        ),
                        None => String::new(),
                    }
                ),
            );
            for (k, ((l, _), d)) in vv.surfaces.iter().zip(&vv.deviation).enumerate() {
                let n = mesh_at.next().map_or(0, |m| m.1.triangles.len());
                small(
                    ui,
                    if n == 0 {
                        format!(
                            "    {l} µT: no surface — {}{}",
                            nowhere(vv.above.get(k).copied().unwrap_or(0.0)),
                            field_views::left_out_text(vv.left_out.get(k).copied().unwrap_or(0))
                        )
                    } else {
                        format!(
                            "    {l} µT: {n} triangles, off the level by {}{}",
                            off_text(d),
                            field_views::left_out_text(vv.left_out.get(k).copied().unwrap_or(0))
                        )
                    },
                );
            }
        }
        for c in &self.common.panel.done {
            small(
                ui,
                format!(
                    "Cross-section cut ({} × {} points, {} m apart, {} pieces){}",
                    c.values.offsets.len(),
                    c.values.elevations.len(),
                    c.key.step,
                    c.pieces,
                    match &c.left_out {
                        Some(d) => format!(
                            "; the wires left out change the field by {}",
                            off_text(&Some(*d))
                        ),
                        None => String::new(),
                    }
                ),
            );
            for (l, d) in &c.deviation {
                if levels.iter().any(|x| x.value == *l) {
                    small(
                        ui,
                        match d {
                            Some(_) => {
                                format!("    {l} µT: isolines off the level by {}", off_text(d))
                            }
                            None => {
                                let all = c.values.values.iter().all(|v| v >= l);
                                format!("    {l} µT: {}", nowhere(if all { 1.0 } else { 0.0 }))
                            }
                        },
                    );
                }
            }
        }
        if let Some(e) = &self.common.panel.error {
            crate::menu::error_label(ui, e.as_str());
        }
    }

    /// Computes the field in the cross-section panels open (their plane,
    /// half width and heights) when shown and not computed yet.
    pub fn panel_cuts(
        &mut self,
        panels: Vec<(crate::xsection::Plane, f64, [f64; 2])>,
        model: &Model,
        ctx: &egui::Context,
    ) {
        self.common.panel.job.poll();
        if let Some(r) = self.common.panel.job.result.take() {
            match r {
                Ok(list) => {
                    self.common.panel.done.extend(list);
                    self.common.panel.error = None;
                }
                Err(e) => self.common.panel.error = Some(e),
            }
            self.common.panel.generation += 1;
        }
        let (Some(step), Some(wires)) = (self.common.in_cuts, self.wires.clone()) else {
            if !self.common.panel.done.is_empty() {
                self.common.panel.done.clear();
                self.common.panel.generation += 1;
            }
            return;
        };
        let run = self.common.job.generation;
        let keys: Vec<PanelKey> = panels
            .iter()
            .map(|(p, w, h)| PanelKey {
                origin: p.origin,
                right: p.right(),
                width: *w,
                heights: [h[0], h[1] + 2.0],
                step,
                run,
            })
            .collect();
        let before = self.common.panel.done.len();
        self.common.panel.done.retain(|c| keys.contains(&c.key));
        if self.common.panel.done.len() != before {
            self.common.panel.generation += 1;
        }
        let missing: Vec<PanelKey> = keys
            .into_iter()
            .filter(|k| !self.common.panel.done.iter().any(|c| c.key == *k))
            .collect();
        // (Not before the ground is there.)
        if missing.is_empty() || self.common.panel.job.running() || model.ground_waits().is_some() {
            return;
        }
        let ground = model.ground_for_checks();
        let levels: Vec<f64> = field_overlay::shown(&self.common.levels)
            .iter()
            .map(|l| l.value)
            .collect();
        let within = self.modelled_within;
        let progress = Arc::new(field_views::Progress::default());
        self.common.panel.progress = Some(progress.clone());
        self.common.panel.job.start(ctx, move || {
            let mut out = Vec::new();
            for key in missing {
                let cut = VerticalCut {
                    origin: key.origin,
                    right: key.right,
                    left: -key.width,
                    right_offset: key.width,
                    bottom: key.heights[0].floor(),
                    top: key.heights[1],
                    step: key.step,
                };
                let (a, b) = (cut.at(-key.width), cut.at(key.width));
                let line = field_views::Path::new(vec![[a[0], a[1], 0.0], [b[0], b[1], 0.0]])?;
                let local = within.map(|d| wires.within(&line, 0.0, d));
                let w: &Wires3d = local.as_ref().unwrap_or(&wires);
                let ut = |ps: &[[f64; 3]]| -> Vec<f64> {
                    w.field_block(ps).iter().map(|b| b.0 * 1e6).collect()
                };
                let height = |x: f64, y: f64| ground.as_ref().and_then(|t| t.height(x, y));
                progress
                    .total
                    .fetch_add(cut.points(), std::sync::atomic::Ordering::Relaxed);
                let values = field_views::vertical_cut(&cut, &ut, Some(&height), Some(&progress))?;
                let deviation = levels
                    .iter()
                    .map(|&l| (l, values.deviation(l, &ut)))
                    .collect();
                let left_out = local.as_ref().and_then(|_| {
                    let full = |ps: &[[f64; 3]]| -> Vec<f64> {
                        wires.field_block(ps).iter().map(|b| b.0 * 1e6).collect()
                    };
                    let pts: Vec<[f64; 3]> = values
                        .elevations
                        .iter()
                        .flat_map(|&z| {
                            values.offsets.iter().map(move |&s| {
                                let p = cut.at(s);
                                [p[0], p[1], z]
                            })
                        })
                        .collect();
                    relative(&pts, &full, &ut)
                });
                out.push(PanelCut {
                    key,
                    values: Arc::new(values),
                    deviation,
                    left_out,
                    pieces: w.count(),
                });
            }
            Ok(out)
        });
    }

    /// The overlay when it changed (the run, the panel cuts, the levels,
    /// open or closed, out of date or not).
    pub fn overlay_change(&mut self, model: &Model) -> Option<Overlay> {
        let stale = self.out_of_date(model).is_some();
        let levels = field_overlay::shown(&self.common.levels);
        let key = (
            self.common.open,
            self.common.job.generation,
            self.common.panel.generation,
            serde_json::to_string(&levels).unwrap_or_default(),
            self.common.fill,
            stale,
            format!("{:?}", self.common.hidden),
        );
        if self.common.drawn.as_ref() == Some(&key) {
            return None;
        }
        self.common.drawn = Some(key);
        let mut o = Overlay {
            stale,
            ..Default::default()
        };
        if !self.common.open {
            return Some(o);
        }
        if let Some(Ok(a)) = &self.common.job.result {
            for (k, g) in a.field.grids.iter().enumerate() {
                if self.common.hidden.contains(&("From above", k)) {
                    continue;
                }
                for l in &levels {
                    for line in g.isolines(l.value) {
                        o.plan.push((l.rgb, line));
                    }
                }
            }
            // The meshes in order, each volume's levels one after another.
            let per = a
                .field
                .volumes
                .first()
                .map_or(1, |v| v.values.surfaces.len().max(1));
            for (i, (level, mesh)) in a.meshes.iter().enumerate() {
                if self.common.hidden.contains(&("Volume", i / per)) {
                    continue;
                }
                if let Some(l) = levels.iter().find(|l| l.value == *level) {
                    o.surfaces.push((l.rgb, mesh.clone()));
                }
            }
            // The cuts asked in the table (decided 2026-10-31): drawn in
            // their planes, so a panel opened there (Open cut) shows them.
            for (k, c) in a.field.cuts.iter().enumerate() {
                if self.common.hidden.contains(&("Cut", k)) {
                    continue;
                }
                o.cuts.push(field_overlay::cut_drawing(
                    &c.values,
                    &levels,
                    self.common.fill,
                ));
            }
        }
        for c in &self.common.panel.done {
            o.cuts.push(field_overlay::cut_drawing(
                &c.values,
                &levels,
                self.common.fill,
            ));
        }
        Some(o)
    }
}

/// The relative difference of `b` to `a` at up to
/// [`field_views::CHECKED`] of `pts`.
fn relative(
    pts: &[[f64; 3]],
    a: field_views::Field<'_, f64>,
    b: field_views::Field<'_, f64>,
) -> Option<Deviation> {
    let every = pts.len().div_ceil(field_views::CHECKED).max(1);
    let picked: Vec<[f64; 3]> = pts.iter().step_by(every).copied().collect();
    let x = field_views::compute_all(&picked, a, None).ok()?;
    let y = field_views::compute_all(&picked, b, None).ok()?;
    let mut d: Vec<f64> = x
        .iter()
        .zip(&y)
        .filter(|(p, _)| **p > 0.0)
        .map(|(p, q)| (p - q).abs() / p)
        .collect();
    if d.is_empty() {
        return None;
    }
    d.sort_by(f64::total_cmp);
    let at = |q: f64| d[((d.len() - 1) as f64 * q).round() as usize];
    Some(Deviation {
        points: d.len(),
        median: at(0.5),
        p90: at(0.9),
        max: at(1.0),
    })
}

/// A run's meshes taken out of its volumes (shared with the overlay, not
/// copied at every redraw).
pub fn take_meshes(volumes: &mut [magnetic::FieldVolume]) -> Vec<(f64, Arc<Mesh>)> {
    let mut out = Vec::new();
    for v in volumes {
        for (l, m) in &mut v.values.surfaces {
            out.push((*l, Arc::new(std::mem::take(m))));
        }
    }
    out
}
