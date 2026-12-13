// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plans & sheets › Bill of materials › Parts (roadmap O31, 2026-12-13):
//! the bill of parts of the line from the parts library (`.ohlparts`, the
//! project's own, else the files next to the line) — per part over the
//! whole line or a route, or *Options › Per structure* structure by
//! structure, every row traceable (its structures on hover and a click,
//! the full CSV with each row's source). Made from the line as it is (no
//! solve: milliseconds); the line is not changed. Exports: the CSV of
//! every row, the totals CSV, the exchange file (JSON) an ERP connection
//! could read.

use eframe::egui;
use ohl_bom::parts::{PartsBill, PartsLibrary, parts_bill, quantity_text};

use crate::check_help as help;
use crate::library::LibraryKind;
use crate::model::Model;
use crate::selection::Selection;

/// What its results are made from ([`crate::revision`]): the line and
/// the project's library files.
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// The page and section its **Bill of materials: user guide ↗** opens.
pub const HELP: (&str, &str) = ("user-guide/bom-and-cost", "parts");

/// What *Per structure* shows, on hover and in the user guide.
pub const PER_STRUCTURE_HELP: &str = "One row per structure and part: what each structure \
is built from (its type, its extension, its insulator assemblies strung, through their \
assemblies), added up per structure; else one row per part over the structures of the bill.";

/// The Bill of materials: parts window.
#[derive(Default)]
pub struct PartsWindow {
    /// Shown.
    pub open: bool,
    /// The line's bill (or why there is none).
    pub result: Option<Result<PartsBill, String>>,
    /// Where the library was read from, in words.
    pub from: String,
    /// What the library's items refer to that it does not hold.
    pub missing: Vec<String>,
    /// The route the bill is shown for (none: the whole line).
    pub route: Option<String>,
    /// *Options › Per structure*.
    pub per_structure: bool,
    /// The bill shown: the line's, or the route's.
    shown: Option<PartsBill>,
    /// What the last export did.
    status: String,
    /// What the last bill was made from ([`crate::revision`]).
    stamp: crate::revision::Stamp,
    /// Counts the bills made.
    made: u64,
    /// The table's rows, by the bills made, the route and the view.
    rows: crate::check_ui::CachedRows<(u64, Option<String>, bool)>,
}

/// The parts library of `model`: the project's (its working copies),
/// else the `.ohlparts` files next to the line; where from, in words.
pub fn library(model: &Model) -> Result<(PartsLibrary, String), String> {
    let at = LibraryKind::Parts.location(&model.sources);
    let lib = PartsLibrary::load(&at)?;
    let own = model.sources.parts.is_some();
    let from = if lib.files.is_empty() {
        "no parts library".to_owned()
    } else if own {
        format!("{} (the project's)", lib.files.join(", "))
    } else {
        format!("{} (next to the line)", lib.files.join(", "))
    };
    Ok((lib, from))
}

impl PartsWindow {
    /// Opens the window and makes the bill.
    pub fn open(&mut self, model: &Model) {
        self.open = true;
        self.make(model);
    }

    /// Makes the bill of the line as it is now.
    pub fn make(&mut self, model: &Model) {
        self.stamp.started(model.revision());
        self.result = Some(library(model).and_then(|(lib, from)| {
            self.from = from;
            self.missing = lib.missing_references();
            if lib.files.is_empty() {
                return Err(NO_LIBRARY.to_owned());
            }
            Ok(parts_bill(&model.line, &lib))
        }));
        self.stamp.arrived();
        self.made += 1;
        if self
            .route
            .as_ref()
            .is_some_and(|r| !model.line.routes.iter().any(|x| x.id == *r))
        {
            self.route = None;
        }
        self.scope(model);
    }

    /// The bill shown made again for the route chosen.
    fn scope(&mut self, model: &Model) {
        self.shown = match (&self.result, &self.route) {
            (Some(Ok(b)), Some(r)) => Some(b.for_route(&model.line, r)),
            (Some(Ok(b)), None) => Some(b.clone()),
            _ => None,
        };
    }

    /// What the bill was made from that changed since, in words.
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, USES))
            .flatten()
    }

    /// The bill shown (the line's or a route's).
    #[cfg(test)]
    pub fn shown(&self) -> Option<&PartsBill> {
        self.shown.as_ref()
    }

    /// The window, when open; the structures of a row clicked, to select
    /// and bring the views to.
    pub fn show(&mut self, ctx: &egui::Context, model: &Model) -> Option<Vec<Selection>> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut go = None;
        help::window(
            ctx,
            crate::dockable::Panel::BillOfParts,
            "Bill of materials: parts",
            [1000.0, 700.0],
            &mut open,
            |ui| {
                go = crate::check_ui::results_area(ui, "parts-window", |ui| self.ui(ui, model));
                help::footer(ui, "parts-window", |ui| {
                    let f = crate::check_ui::RunFooter {
                        running: None,
                        hover: "From the line and the parts library as they are now",
                        ..Default::default()
                    };
                    if let crate::check_ui::Action::Run = crate::check_ui::run_footer(ui, f, |_| {})
                    {
                        self.make(model);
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
            ui.label("Parts library:");
            ui.strong(&self.from);
            if ui
                .button("Parts library…")
                .on_hover_text("Libraries › Parts: the parts, assemblies and what the structure types and insulator assemblies are built from")
                .clicked()
            {
                crate::menu::request_page(ui.ctx(), crate::app::Tab::Library(LibraryKind::Parts));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Bill of:");
            let name = |r: &Option<String>| match r {
                None => "the whole line".to_owned(),
                Some(id) => model
                    .line
                    .routes
                    .iter()
                    .find(|x| x.id == *id)
                    .map_or(format!("route {id}"), |x| {
                        format!("route {} — {}", x.id, x.name)
                    }),
            };
            let before = self.route.clone();
            egui::ComboBox::from_id_salt("parts-route")
                .selected_text(name(&self.route))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.route, None, name(&None));
                    for r in &model.line.routes {
                        let v = Some(r.id.clone());
                        let text = name(&v);
                        ui.selectable_value(&mut self.route, v, text);
                    }
                })
                .response
                .on_hover_text(
                    "A route's bill holds the structures on it; a structure on several routes \
                     is in each route's bill, once in the line's",
                );
            if self.route != before {
                self.scope(model);
            }
            ui.separator();
            let bill = self.shown.as_ref();
            for (label, hover, name, text) in [
                (
                    "Totals CSV…",
                    "One row per part: quantity, unit, mass, the structures holding it, its keys",
                    "bill-of-parts-totals.csv",
                    bill.map(PartsBill::totals_csv),
                ),
                (
                    "Exchange file (JSON)…",
                    "The bill for another program (an ERP): format ohl-parts-bill version 1 — \
                     its scope, the line and library it is made from, totals, rows with their \
                     sources, notes",
                    "bill-of-parts.json",
                    bill.and_then(|b| serde_json::to_string_pretty(&b.exchange()).ok()),
                ),
            ] {
                if ui
                    .add_enabled(text.is_some(), egui::Button::new(label))
                    .on_hover_text(hover)
                    .clicked()
                    && let Some(text) = text
                    && let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file()
                {
                    self.status = match std::fs::write(&path, text) {
                        Ok(()) => format!("wrote {}", path.display()),
                        Err(err) => format!("{}: {err}", path.display()),
                    };
                }
            }
            crate::menu::options_menu(ui, "Options", |ui| {
                ui.checkbox(&mut self.per_structure, "Per structure")
                    .on_hover_text(PER_STRUCTURE_HELP);
            });
        });
        if !self.status.is_empty() {
            ui.label(egui::RichText::new(&self.status).small().weak());
        }
        ui.separator();
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, true)
        {
            self.make(model);
        }
        match (&self.result, &self.shown) {
            (None, _) => {
                ui.label("Not made yet: Run.");
                None
            }
            (Some(Err(e)), _) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                None
            }
            (Some(Ok(_)), None) => None,
            (Some(Ok(_)), Some(bill)) => {
                let key = (self.made, self.route.clone(), self.per_structure);
                let below = 70.0 + 18.0 * (bill.notes.len() + self.missing.len()).min(8) as f32;
                let clicked = if self.per_structure {
                    let per = bill.per_structure();
                    let rows = self.rows.get_or_build(key, || structure_rows(&per));
                    crate::check_ui::ResultTable::new("parts-per-structure", structure_cols())
                        .rows_kept(rows)
                        .no_filter()
                        .group_by(&[0])
                        .csv("bill-of-parts-per-structure-shown.csv")
                        .full_csv(
                            "bill-of-parts.csv",
                            "Every row with its source (as ohl parts --csv writes them)",
                            || bill.rows_csv(),
                        )
                        .below(below)
                        .ui(ui)
                        .and_then(|k| per.get(k))
                        .map(|(s, _)| vec![Selection::Structure(s.clone())])
                } else {
                    let rows = self.rows.get_or_build(key, || total_rows(bill));
                    crate::check_ui::ResultTable::new("parts-totals", total_cols())
                        .rows_kept(rows)
                        .no_filter()
                        .csv("bill-of-parts-shown.csv")
                        .full_csv(
                            "bill-of-parts.csv",
                            "Every row with its source (as ohl parts --csv writes them)",
                            || bill.rows_csv(),
                        )
                        .below(below)
                        .ui(ui)
                        .and_then(|k| bill.totals.get(k))
                        .map(|t| {
                            t.structures
                                .iter()
                                .map(|s| Selection::Structure(s.clone()))
                                .collect()
                        })
                };
                under(ui, bill, &self.missing, below);
                clicked
            }
        }
    }
}

/// Without a parts library.
pub const NO_LIBRARY: &str = "No parts library: make one in Libraries › Parts (it is kept \
in the project), or put a .ohlparts file next to the line.";

/// The mass, the notes and the library's missing references under the
/// table.
fn under(ui: &mut egui::Ui, bill: &PartsBill, missing: &[String], below: f32) {
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("parts-under")
        .max_height((below - 16.0).max(40.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let (kg, without) = bill.mass();
            let mut mass = format!("Mass: {:.1} t", kg / 1000.0);
            if !without.is_empty() {
                mass.push_str(&format!(
                    " — without {} (no mass given)",
                    without.join(", ")
                ));
            }
            ui.strong(mass);
            for n in &bill.notes {
                ui.colored_label(ui.visuals().warn_fg_color, &n.text);
            }
            for m in missing {
                ui.colored_label(ui.visuals().warn_fg_color, format!("Parts library: {m}"));
            }
        });
}

/// The columns of the totals.
fn total_cols() -> Vec<crate::check_ui::Col> {
    use crate::check_ui::Col;
    vec![
        Col::text("Part"),
        Col::text("Description"),
        Col::num("Quantity").tip("In the part's unit, over the structures of the bill"),
        Col::text("Unit"),
        Col::num("Mass [kg]").tip("Quantity × the part's mass per unit; empty: none given"),
        Col::num("Structures").tip("How many structures hold it (a click selects them)"),
        Col::text("Keys").tip("The part's free keys (the ERP's item number, a supplier's code …)"),
    ]
}

/// The columns of *Per structure*.
fn structure_cols() -> Vec<crate::check_ui::Col> {
    use crate::check_ui::Col;
    vec![
        Col::text("Structure"),
        Col::text("Part"),
        Col::text("Description"),
        Col::num("Quantity").tip("In the part's unit"),
        Col::text("Unit"),
        Col::num("Mass [kg]").tip("Quantity × the part's mass per unit; empty: none given"),
    ]
}

/// A quantity cell: as the exports write it, sorted by its value.
fn quantity_cell(q: f64) -> crate::check_ui::Cell {
    crate::check_ui::Cell::sorted(quantity_text(q), q)
}

/// The description of a part: in the error colour when not in the
/// library.
fn description_cell(t: &ohl_bom::parts::PartTotal) -> crate::check_ui::Cell {
    crate::check_ui::Cell::text(&t.description)
        .bad(t.missing)
        .tip(if t.missing {
            "An assembly or a list refers to it, and the parts library does not hold it"
        } else {
            ""
        })
}

fn total_rows(bill: &PartsBill) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::{Cell, Row};
    bill.totals
        .iter()
        .map(|t| {
            let keys: Vec<String> = t.keys.iter().map(|(k, v)| format!("{k}={v}")).collect();
            Row::new(
                vec![
                    Cell::text(&t.part),
                    description_cell(t),
                    quantity_cell(t.quantity),
                    Cell::text(&t.unit),
                    Cell::num(t.mass_kg, 1),
                    Cell::num(Some(t.structures.len() as f64), 0).tip(t.structures.join(", ")),
                    Cell::text(keys.join("; ")),
                ],
                t.missing,
            )
        })
        .collect()
}

fn structure_rows(per: &[(String, ohl_bom::parts::PartTotal)]) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::{Cell, Row};
    per.iter()
        .map(|(s, t)| {
            Row::new(
                vec![
                    Cell::text(s),
                    Cell::text(&t.part),
                    description_cell(t),
                    quantity_cell(t.quantity),
                    Cell::text(&t.unit),
                    Cell::num(t.mass_kg, 1),
                ],
                t.missing,
            )
        })
        .collect()
}
