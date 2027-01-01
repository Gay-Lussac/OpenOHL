// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plans & sheets › Bill of materials › Cables: the wire lengths of each cable and
//! their stringing, priced with a cost file (`.ohlcost`), computed in the
//! background from the model as it is; the model is not changed. CSV
//! export. *Options › Lengths per section* (decided 2026-12-02, for
//! grouping the lengths into drums) shows one row per section and
//! jumper instead, the totals per wire type and role under the table.
//! With the cost file's stringing allowance (`[order]`, 2026-12-02) both
//! tables show the order lengths beside the cut lengths; *Options ›
//! Drums* shows the drum proposal (a maximum length per wire type: the
//! wire library's `max_length`, or the cost file's).
//! (The bill also counts structures, insulators and hardware; those parts
//! are not offered yet.)

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_bom::{CostData, CostEstimate};

use crate::check_help as help;
use crate::model::Model;
use crate::selection::Selection;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// The page and section its **Bill of materials: user guide ↗** opens.
pub const HELP: (&str, &str) = ("user-guide/bom-and-cost", "in-the-application");

/// The categories of the bill shown: the cables'.
pub const CABLES: [&str; 2] = ["wire", "stringing"];

/// `e` with only the lines of `categories` (its total and the items
/// without a price of those only).
fn only(mut e: CostEstimate, categories: &[&str]) -> CostEstimate {
    e.lines
        .retain(|l| categories.contains(&l.category.as_str()));
    e.total = e.lines.iter().filter_map(|l| l.amount).sum();
    e.missing
        .retain(|m| categories.iter().any(|c| m.starts_with(&format!("{c}:"))));
    // (The structures are not in this window.)
    (e.bom.notes).retain(|n| !ohl_bom::versions::is_of_structures(n));
    e
}

/// The Bill of materials window (the cables).
#[derive(Default)]
pub struct BomWindow {
    /// Shown.
    pub open: bool,
    /// The cost file used (none: quantities only).
    pub cost_path: Option<PathBuf>,
    /// The last answer (or why there is none).
    pub result: Option<Result<CostEstimate, String>>,
    running: Option<Receiver<Result<CostEstimate, String>>>,
    /// What the last export did.
    status: String,
    /// What the last answer was computed from ([`crate::revision`]).
    stamp: crate::revision::Stamp,
    /// Counts the answers taken.
    arrived: u64,
    /// *Options › Lengths per section*: one row per section and jumper
    /// (else the totals per wire type and role).
    pub per_section: bool,
    /// *Options › Drums*: the drum proposal (ticking it unticks
    /// [`BomWindow::per_section`] and the other way round).
    pub drums: bool,
    /// The table's rows, by the answers taken, the answer's lines and
    /// the view (0 totals, 1 per section, 2 drums).
    rows: crate::check_ui::CachedRows<(u64, usize, u8)>,
}

impl BomWindow {
    /// Opens the window and computes (the project's cost file, next to a
    /// line file, is used until another is chosen).
    pub fn open(&mut self, model: &Model, ctx: &egui::Context) {
        self.open = true;
        if self.cost_path.is_none() {
            self.cost_path = model.project_files("costs").into_iter().next();
        }
        self.start(model, ctx);
    }

    /// Whether a computation runs.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// Computes the bill of the model as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        let line = model.line.clone();
        let library = model.library.clone();
        let path = self.cost_path.clone();
        let (tx, rx) = channel();
        let c = ctx.clone();
        self.stamp.started(model.revision(), self.asked());
        std::thread::spawn(move || {
            let r = path.as_deref().map(CostData::load).transpose().map(|cost| {
                let hardware = cost
                    .as_ref()
                    .map(|c| c.hardware.clone())
                    .unwrap_or_default();
                let order = cost.as_ref().map(|c| c.order.clone()).unwrap_or_default();
                let bom = ohl_bom::bill_of_materials_ordered(&line, &library, &hardware, &order);
                only(CostEstimate::new(bom, cost.as_ref()), &CABLES)
            });
            let _ = tx.send(r);
            c.request_repaint();
        });
        self.running = Some(rx);
    }

    /// Takes the answer, when it came.
    pub(crate) fn poll(&mut self) {
        let Some(rx) = &self.running else {
            return;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("the computation stopped".into())
            }
        };
        self.result = Some(r);
        self.arrived += 1;
        self.stamp.arrived();
        self.running = None;
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    /// Lengths per section and Drums are views of one answer.
    fn asked(&self) -> crate::revision::Asked {
        crate::revision::Asked::nothing().the(
            "the cost file",
            &(self.cost_path.as_ref()).map(|p| (p, crate::revision::file_time(p))),
        )
    }

    /// What the last answer was computed from that changed since, in
    /// words (`None`: nothing, or no answer): the line and its files
    /// ([`crate::revision`]).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, USES, || self.asked()))
            .flatten()
    }

    /// The window, when open; what a row clicked is about (a section's
    /// spans, a jumper), to select and bring the views to.
    pub fn show(&mut self, ctx: &egui::Context, model: &Model) -> Option<Vec<Selection>> {
        if !self.open {
            return None;
        }
        self.poll();
        let mut open = true;
        let mut go = None;
        help::window(
            ctx,
            crate::dockable::Panel::BillOfMaterials,
            "Bill of materials: wires",
            [860.0, 760.0],
            &mut open,
            |ui| {
                // Run in the footer at the bottom left, always visible
                // (decided 2026-10-21); the table fills the room above it
                // (2026-10-28, the shared results table).
                go = crate::check_ui::results_area(ui, "bom-window", |ui| self.ui(ui, model));
                help::footer(ui, "bom-window", |ui| {
                    // The shared Run footer (2026-10-27): Stop while it
                    // runs (the previous estimate stays).
                    let f = crate::check_ui::RunFooter {
                        running: self.running().then(crate::check_ui::Progress::default),
                        hover: "From the line as it is now",
                        ..Default::default()
                    };
                    match crate::check_ui::run_footer(ui, f, |_| {}) {
                        crate::check_ui::Action::Run => self.start(model, ui.ctx()),
                        crate::check_ui::Action::Stop => self.running = None,
                        crate::check_ui::Action::None => {}
                    }
                });
            },
        );
        self.open = open;
        go
    }

    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Option<Vec<Selection>> {
        crate::help::guide_button(ui, "Bill of materials", HELP);
        ui.horizontal(|ui| {
            ui.label("Cost file:");
            let name =
                self.cost_path
                    .as_ref()
                    .map_or("— none: quantities only —".into(), |p| {
                        p.file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                    });
            ui.strong(name);
            if ui
                .button("Choose…")
                .on_hover_text("Unit costs (.ohlcost)")
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("Unit costs", &[ohl_bom::cost::COST_FILE_EXTENSION])
                    .pick_file()
            {
                self.cost_path = Some(p);
                self.start(model, ui.ctx());
            }
            if self.cost_path.is_some() && ui.button("No prices").clicked() {
                self.cost_path = None;
                self.start(model, ui.ctx());
            }
            ui.separator();
            let estimate = self.result.as_ref().and_then(|r| r.as_ref().ok());
            if ui
                .add_enabled(estimate.is_some(), egui::Button::new("Export CSV…"))
                .clicked()
                && let Some(e) = estimate
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("bill-of-materials-wires.csv")
                    .save_file()
            {
                self.status = match std::fs::write(&path, e.csv()) {
                    Ok(()) => format!("wrote {}", path.display()),
                    Err(err) => format!("{}: {err}", path.display()),
                };
            }
            // A menu of ticks: ticking never closes it (2026-10-21).
            crate::menu::options_menu(ui, "Options", |ui| {
                if ui
                    .checkbox(&mut self.per_section, "Lengths per section")
                    .on_hover_text(PER_SECTION_HELP)
                    .changed()
                    && self.per_section
                {
                    self.drums = false;
                }
                if ui
                    .checkbox(&mut self.drums, "Drums")
                    .on_hover_text(DRUMS_HELP)
                    .changed()
                    && self.drums
                {
                    self.per_section = false;
                }
            });
        });
        if !self.status.is_empty() {
            ui.label(egui::RichText::new(&self.status).small().weak());
        }
        ui.separator();
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, !self.running())
        {
            self.start(model, ui.ctx());
        }
        match &self.result {
            None => {
                ui.label("Computing…");
                None
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                None
            }
            Some(Ok(e)) => {
                // Built once per answer and view, not every frame.
                let view = if self.drums {
                    2
                } else {
                    u8::from(self.per_section)
                };
                let key = (self.arrived, e.lines.len(), view);
                if view == 2 {
                    match &e.bom.drums {
                        Some(d) => {
                            let rows = self.rows.get_or_build(key, || drum_rows(d));
                            drum_table(ui, e, d, rows).map(|k| drum_target(&e.bom, k))
                        }
                        None => {
                            ui.label(NO_DRUMS);
                            None
                        }
                    }
                } else if view == 1 {
                    let rows = self.rows.get_or_build(key, || section_rows(&e.bom));
                    section_table(ui, e, rows).map(|k| row_target(&e.bom, k))
                } else {
                    let rows = self.rows.get_or_build(key, || table_rows(e));
                    table(ui, e, rows);
                    None
                }
            }
        }
    }
}

/// What *Lengths per section* shows, on hover and in the user guide.
pub const PER_SECTION_HELP: &str = "One row per section and jumper: its first and last \
structure, wire type, role, spans, wires (subconductors), the cut length per wire and the \
section's total; group by wire type to put sections on drums. The totals per wire type and \
role stay under the table. Cut (unstressed) lengths; with the cost file's stringing allowance \
([order]) the order lengths beside them (the cut lengths never change).";

/// What *Drums* shows, on hover and in the user guide.
pub const DRUMS_HELP: &str = "The drum proposal: each section's wires (by the order length \
with a stringing allowance, else the cut length) put on drums of the wire type's maximum \
length (the wire library's max_length, or the cost file's [[order.cable]] max_length for this \
estimate). A wire runs on through the strain structures from one drum while the drum allows \
(the wire there forms the jumper; the cuts at strain structures listed with why; the cost \
file's cut_at_every_strain_structure = true: one piece per section). Each subconductor of a \
bundle on its own drum. A wire longer than a drum is cut into pieces and the joint flagged. A \
jumper with jumper_overlap is two halves (they may share a drum). First-fit decreasing: a \
proposal, not an optimum; no length is changed.";

/// *Drums* without a maximum length for any wire type.
pub const NO_DRUMS: &str = "No drum proposal: no wire type has a maximum length. Give one \
in the wire library (max_length, the longest piece in one length) or in the cost file \
([[order.cable]] max_length).";

/// The sections and jumpers on drum row `k` of [`drum_rows`]: their
/// spans and jumpers.
pub(crate) fn drum_target(bom: &ohl_bom::Bom, k: usize) -> Vec<Selection> {
    let Some(d) = bom.drums.as_ref().and_then(|p| p.drums.get(k)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in &d.pieces {
        let more = if p.kind == "jumper" {
            vec![Selection::Jumper(p.id.clone())]
        } else {
            // A chain's sections and the jumpers its wire forms.
            let ids = if p.sections.is_empty() {
                std::slice::from_ref(&p.id)
            } else {
                p.sections.as_slice()
            };
            ids.iter()
                .filter_map(|id| bom.sections.iter().position(|s| s.section == *id))
                .flat_map(|i| row_target(bom, i))
                .chain(p.jumpers.iter().map(|j| Selection::Jumper(j.clone())))
                .collect()
        };
        for s in more {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

/// The columns of *Drums*.
fn drum_cols() -> Vec<crate::check_ui::Col> {
    use crate::check_ui::Col;
    vec![
        Col::num("Drum"),
        Col::text("Wire type"),
        Col::num("Drum length [m]").tip("The wire type's maximum length (one piece)"),
        Col::text("On it").tip(
            "The pieces put on it: section (or jumper), wire of its bundle, piece of a wire \
             cut into several; a chain of sections (first–last) with the strain structures it \
             runs through; a jumper's half",
        ),
        Col::num("Used [m]"),
        Col::num("Spare [m]"),
        Col::text("Joint"),
    ]
}

/// The rows of *Drums*: one per drum.
fn drum_rows(p: &ohl_bom::drums::DrumProposal) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::{Cell, Row};
    p.drums
        .iter()
        .map(|d| {
            let joint = d.pieces.iter().any(ohl_bom::drums::DrumPiece::joint);
            Row::new(
                vec![
                    Cell::num(Some(d.number as f64), 0),
                    Cell::text(&d.cable),
                    Cell::num(Some(d.max_length_m), 1),
                    Cell::text(d.contents()),
                    Cell::num(Some(d.used_m), 1),
                    Cell::num(Some(d.spare_m), 1),
                    if joint {
                        Cell::text("joint")
                            .bad(true)
                            .tip("A piece of a wire cut into several: a joint in its section")
                    } else {
                        Cell::text("")
                    },
                ],
                false,
            )
        })
        .collect()
}

/// *Drums*: the table (grouped by wire type), the drum lengths and their
/// sources, the joints and the wire types without a maximum length under
/// it. The row clicked.
fn drum_table(
    ui: &mut egui::Ui,
    e: &CostEstimate,
    p: &ohl_bom::drums::DrumProposal,
    rows: crate::check_ui::KeptRows<'_>,
) -> Option<usize> {
    let lines = p.limits.len()
        + 2 * (p.joints.len() + p.cuts.len())
        + usize::from(!p.without_limit.is_empty());
    let below = UNDER_MIN.max(60.0 + 18.0 * lines as f32).min(UNDER_MAX);
    let clicked = crate::check_ui::ResultTable::new("bom-drums", drum_cols())
        .rows_kept(rows)
        .no_filter()
        .group_by(&[1])
        .csv("bill-of-materials-drums-shown.csv")
        .full_csv(
            "bill-of-materials-drums.csv",
            "One row per piece of wire on a drum (as ohl bom --drums-csv writes them)",
            || p.csv(),
        )
        .below(below)
        .ui(ui);
    under_table(ui, "bom-under-drums", below, |ui| {
        ui.strong("Drum lengths");
        for l in p.limit_lines() {
            ui.label(l);
        }
        for c in &p.cuts {
            ui.label(format!("Cut: {c}"));
        }
        for j in &p.joints {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Joint: {j}"));
        }
        if !p.without_limit.is_empty() {
            ui.label(format!(
                "No maximum length (not on drums): {}",
                p.without_limit.join(", ")
            ));
        }
        for note in std::iter::once(ohl_bom::drums::PROPOSAL_NOTE).chain(p.notes()) {
            let note = format!("{}{}.", note[..1].to_uppercase(), &note[1..]);
            ui.label(egui::RichText::new(note).small().weak());
        }
        cut_lengths_note(ui, &e.bom);
    });
    clicked
}

/// The least and the most room under a table, px.
const UNDER_MIN: f32 = 110.0;
const UNDER_MAX: f32 = 220.0;

/// What is under a table (totals, notes), in a scroll box of `below`
/// less the separator: never taller than the room the table left, so the
/// window does not grow (2026-12-02: wrapped notes grew it at every
/// repaint — a row clicked repaints — until egui moved it up over the
/// menu bar, whose clicks then went to the window).
fn under_table(ui: &mut egui::Ui, id: &str, below: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height((below - 16.0).max(40.0))
        .auto_shrink([false, true])
        .show(ui, add);
}

/// What row `k` of [`section_rows`] is about: a section's spans or a
/// jumper.
pub(crate) fn row_target(bom: &ohl_bom::Bom, k: usize) -> Vec<Selection> {
    match bom.sections.get(k) {
        Some(s) => (0..s.spans_m.len())
            .map(|span| Selection::Span {
                section: s.section.clone(),
                span,
            })
            .collect(),
        None => bom
            .jumpers
            .get(k - bom.sections.len())
            .map(|j| vec![Selection::Jumper(j.jumper.clone())])
            .unwrap_or_default(),
    }
}

/// The columns of *Lengths per section*.
fn section_cols() -> Vec<crate::check_ui::Col> {
    use crate::check_ui::Col;
    vec![
        Col::text("Section"),
        Col::text("From"),
        Col::text("To"),
        Col::text("Wire type"),
        Col::text("Role"),
        Col::num("Spans"),
        Col::num("Wires").tip("Subconductors strung in the section"),
        Col::num("Per wire [m]").tip("Cut length of one wire: the sum of the section's spans"),
        Col::num("Total [m]").tip("Per wire × wires"),
        Col::num("At [°C]").tip("The temperature the cut lengths are at"),
        Col::text("Method"),
        Col::num("Order per wire [m]").tip(ORDER_TIP),
        Col::num("Order total [m]").tip("Order per wire × wires"),
        Col::num("Overlap [m]").tip(
            "A jumper's two halves overlap by this length, where the clamps bind both (the \
             cost file's jumper_overlap); empty: one piece",
        ),
        Col::text("Pieces per wire").tip(
            "A jumper with jumper_overlap: 2 halves of (order per wire) / 2 each, one from \
             each section's side",
        ),
    ]
}

/// The order length columns' tip.
const ORDER_TIP: &str = "The cut length per wire × (1 + percent / 100) + 2 × tail (a jumper: \
the percentage only), by the cost file's stringing allowance ([order]); \"nothing added\": \
none for this wire type";

/// An order length's cell: "nothing added" without an allowance.
fn order_cell(v: Option<f64>) -> crate::check_ui::Cell {
    use crate::check_ui::Cell;
    match v {
        Some(v) => Cell::num(Some(v), 1),
        None => Cell::text("nothing added")
            .tip("No stringing allowance for this wire type in the cost file ([order])"),
    }
}

/// The rows of *Lengths per section*: the sections in the line's order,
/// then the jumpers.
fn section_rows(bom: &ohl_bom::Bom) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::{Cell, Row};
    let mut rows: Vec<Row> = bom
        .sections
        .iter()
        .map(|s| {
            let method = if s.estimate() {
                Cell::text("chord (estimate)")
                    .bad(true)
                    .tip("The section could not be solved: its chords, shorter than the wire")
            } else {
                Cell::text(&s.method)
            };
            Row::new(
                vec![
                    Cell::text(&s.section),
                    Cell::text(&s.from),
                    Cell::text(&s.to),
                    Cell::text(&s.cable),
                    Cell::text(&s.role),
                    Cell::num(Some(s.spans_m.len() as f64), 0),
                    Cell::num(Some(f64::from(s.bundle)), 0),
                    Cell::num(Some(s.length_per_wire_m), 1),
                    Cell::num(Some(s.length_m), 1),
                    Cell::num(Some(s.temperature), 1),
                    method,
                    order_cell(s.order_length_per_wire_m),
                    order_cell(s.order_length_m),
                    Cell::num(None, 2),
                    Cell::text(""),
                ],
                false,
            )
        })
        .collect();
    rows.extend(bom.jumpers.iter().map(|j| {
        Row::new(
            vec![
                Cell::text(format!("jumper {}", j.jumper)),
                Cell::text(&j.from),
                Cell::text(&j.to),
                Cell::text(&j.cable),
                Cell::text("jumper"),
                Cell::num(None, 0),
                Cell::num(Some(f64::from(j.bundle)), 0),
                Cell::num(Some(j.length_per_wire_m), 1),
                Cell::num(Some(j.length_m), 1),
                Cell::num(None, 1),
                Cell::text(&j.method),
                order_cell(j.order_length_per_wire_m),
                order_cell(j.order_length_m),
                Cell::num(j.overlap_m, 2),
                match j.piece_length_m {
                    Some(l) => Cell::text(format!("{} × {l:.2} m", j.pieces)),
                    None => Cell::text("1").tip(ohl_bom::JUMPERS_ONE_PIECE_NOTE),
                },
            ],
            false,
        )
    }));
    rows
}

/// *Lengths per section*: the table (grouped by wire type or role), the
/// totals per wire type and role under it. The row clicked.
fn section_table(
    ui: &mut egui::Ui,
    e: &CostEstimate,
    rows: crate::check_ui::KeptRows<'_>,
) -> Option<usize> {
    let below = UNDER_MIN
        .max(60.0 + 18.0 * e.bom.cables.len() as f32)
        .min(UNDER_MAX);
    let bom = &e.bom;
    let clicked = crate::check_ui::ResultTable::new("bom-sections", section_cols())
        .rows_kept(rows)
        .no_filter()
        .group_by(&[3, 4])
        .csv("bill-of-materials-sections-shown.csv")
        .full_csv(
            "bill-of-materials-wire-sections.csv",
            "Every section and jumper, then the totals per wire type and role (as ohl bom \
             --wires-csv writes them)",
            || bom.wires_csv(),
        )
        .below(below)
        .ui(ui);
    under_table(ui, "bom-under-sections", below, |ui| {
        ui.strong("Totals per wire type and role");
        for c in &e.bom.cables {
            let order = c
                .order_length_m
                .map_or(String::new(), |o| format!("; order length {o:.1} m"));
            ui.label(format!(
                "{} ({}): {:.1} m{order}",
                c.cable, c.role, c.length_m
            ));
        }
        cut_lengths_note(ui, &e.bom);
    });
    clicked
}

/// Under the tables: the lengths are cut lengths, the order lengths
/// beside them with an allowance (2026-12-02).
fn cut_lengths_note(ui: &mut egui::Ui, bom: &ohl_bom::Bom) {
    for note in std::iter::once(bom.lengths_note()).chain(bom.jumper_notes()) {
        let mut text = note[..1].to_uppercase();
        text.push_str(&note[1..]);
        text.push('.');
        ui.label(egui::RichText::new(text).small().weak());
    }
}

/// The table's rows: one per line of the estimate.
fn table_rows(e: &CostEstimate) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::Cell;
    e.lines
        .iter()
        .map(|l| {
            let mut cells = vec![
                Cell::text(&l.category),
                Cell::text(&l.item),
                Cell::num(Some(l.quantity), if l.unit == "m" { 1 } else { 0 }),
                Cell::text(&l.unit),
                if l.unit == "m" {
                    order_cell(l.order_quantity)
                } else {
                    Cell::text("")
                },
            ];
            if e.priced {
                cells.push(match l.unit_price {
                    Some(p) => Cell::num(Some(p), 2),
                    None => Cell::text("no price").bad(true),
                });
                cells.push(Cell::num(l.amount, 2));
            }
            crate::check_ui::Row::new(cells, false)
        })
        .collect()
}

fn table(ui: &mut egui::Ui, e: &CostEstimate, rows: crate::check_ui::KeptRows<'_>) {
    let currency = if e.currency.is_empty() {
        String::new()
    } else {
        format!(" {}", e.currency)
    };
    // The shared results table (decided 2026-10-28): sortable, grouped by
    // category, the currency in the headers, CSV; the totals under it.
    use crate::check_ui::Col;
    let mut cols = vec![
        Col::text("Category"),
        Col::text("Item"),
        Col::num("Quantity"),
        Col::text("Unit"),
        Col::num("Order [m]").tip(ORDER_TIP),
    ];
    if e.priced {
        cols.push(Col::num(format!("Unit price [{}]", currency.trim())));
        cols.push(Col::num(format!("Amount [{}]", currency.trim())));
    }
    crate::check_ui::ResultTable::new("bom-rows", cols)
        .rows_kept(rows)
        .no_filter()
        .group_by(&[0])
        .csv("bill-of-materials-table.csv")
        .below(UNDER_MIN + 20.0)
        .ui(ui);
    under_table(ui, "bom-under-totals", UNDER_MIN + 20.0, |ui| {
        ui.label(format!("Spans between structures: {}", e.bom.spans));
        if e.priced {
            ui.strong(format!("Total: {:.2}{currency}", e.total));
            if !e.missing.is_empty() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!(
                        "{} item(s) without a price in the cost file",
                        e.missing.len()
                    ),
                )
                .on_hover_text(e.missing.join("\n"));
            }
        }
        cut_lengths_note(ui, &e.bom);
        for n in &e.bom.notes {
            ui.label(egui::RichText::new(n).small().weak());
        }
    });
}
