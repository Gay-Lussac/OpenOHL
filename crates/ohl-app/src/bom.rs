// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plans & sheets › Bill of materials › Cables: the wire lengths of each cable and
//! their stringing, priced with a cost file (`.ohlcost`), computed in the
//! background from the model as it is; the model is not changed. CSV
//! export. (The bill also counts structures, insulators and hardware;
//! those parts are not offered yet.)

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_bom::{CostData, CostEstimate};

use crate::check_help as help;
use crate::model::Model;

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
    /// The table's rows, by the answers taken and the answer's lines.
    rows: crate::check_ui::CachedRows<(u64, usize)>,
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

    /// The window, when open.
    pub fn show(&mut self, ctx: &egui::Context, model: &Model) {
        if !self.open {
            return;
        }
        self.poll();
        let mut open = true;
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
                crate::check_ui::results_area(ui, "bom-window", |ui| self.ui(ui, model));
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
    }

    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) {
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
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Some(Ok(e)) => {
                // Built once per answer, not every frame.
                let key = (self.arrived, e.lines.len());
                let rows = self.rows.get_or_build(key, || table_rows(e));
                table(ui, e, rows);
            }
        }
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
        .below(90.0)
        .ui(ui);
    ui.separator();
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
    for n in &e.bom.notes {
        ui.label(egui::RichText::new(n).small().weak());
    }
}
