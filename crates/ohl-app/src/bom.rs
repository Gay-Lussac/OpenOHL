// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plans & sheets › Bill of materials › Cables: the wire lengths of each cable and
//! their stringing, priced with a cost file (`.ohlcost`), computed in the
//! background from the model as it is; the model is not changed. CSV
//! export. *Options › Lengths per section* (decided 2026-12-02, for
//! grouping the lengths into drums) shows one row per section and
//! jumper instead, the totals per wire type and role under the table.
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
    /// The table's rows, by the answers taken, the answer's lines and
    /// [`BomWindow::per_section`].
    rows: crate::check_ui::CachedRows<(u64, usize, bool)>,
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
        self.stamp.started(model.revision());
        std::thread::spawn(move || {
            let r = path.as_deref().map(CostData::load).transpose().map(|cost| {
                let hardware = cost
                    .as_ref()
                    .map(|c| c.hardware.clone())
                    .unwrap_or_default();
                let bom = ohl_bom::bill_of_materials(&line, &library, &hardware);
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

    /// What the last answer was computed from that changed since, in
    /// words (`None`: nothing, or no answer): the line and its files
    /// ([`crate::revision`]).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, USES))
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
                ui.checkbox(&mut self.per_section, "Lengths per section")
                    .on_hover_text(PER_SECTION_HELP);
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
                let per_section = self.per_section;
                let key = (self.arrived, e.lines.len(), per_section);
                if per_section {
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
role stay under the table. Cut (unstressed) lengths: add the stringing allowance (tails, \
sag in the blocks, drum spare) for ordering.";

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
    ]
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
    let below = 40.0 + 18.0 * e.bom.cables.len() as f32;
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
    ui.separator();
    ui.strong("Totals per wire type and role");
    for c in &e.bom.cables {
        ui.label(format!("{} ({}): {:.1} m", c.cable, c.role, c.length_m));
    }
    cut_lengths_note(ui);
    clicked
}

/// Under both tables: the lengths are cut lengths (nothing added for
/// stringing; decided 2026-12-02).
fn cut_lengths_note(ui: &mut egui::Ui) {
    let note = ohl_bom::CUT_LENGTHS_NOTE;
    let mut text = note[..1].to_uppercase();
    text.push_str(&note[1..]);
    text.push('.');
    ui.label(egui::RichText::new(text).small().weak());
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
        .below(108.0)
        .ui(ui);
    ui.separator();
    ui.label(format!("Spans between structures: {}", e.bom.spans));
    cut_lengths_note(ui);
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
    for n in &e.bom.notes {
        ui.label(egui::RichText::new(n).small().weak());
    }
}
