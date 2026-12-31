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
//!
//! *Compared with* another branch or a tag (as built; O31 part 2):
//! each structure's status (new, existing, moved, type changed, removed)
//! and what is done with each part (order, dismantle, re-use, keep),
//! derived each time from the two lines ([`ohl_bom::parts_status`]),
//! never stored; a line that cannot be read is said, never a bill made
//! without it.

use eframe::egui;
use ohl_bom::parts::{PartsBill, PartsLibrary, parts_bill, quantity_text};
use ohl_bom::parts_status::{DifferenceBill, Status, Tolerance, difference};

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
assemblies), added up per structure; else one row per part over the structures of the bill. \
Compared with another line: one row per structure, its status.";

/// What *Compared with* does, on hover and in the user guide.
pub const COMPARED_HELP: &str = "Another branch or a tag, as built: each structure's \
status (new, existing, moved, type changed, removed) and what is done with each part (order, \
dismantle, re-use, keep), from the two lines as they are — nothing stored, no solve \
(milliseconds). Structures matched by id, else by place within the tolerance (Options).";

/// What the place tolerance does, on hover and in the user guide.
pub const TOLERANCE_HELP: &str = "Two structures this close (horizontally) stand at the same \
place: the same id further apart is moved (its parts re-used), a structure whose id the other \
line lacks is matched with the one there (renumbered, said). Larger: more read as existing or \
renumbered; smaller: more as moved, new and removed. No effect on the time.";

/// What the angle tolerance does, on hover and in the user guide.
pub const ANGLE_HELP: &str = "A structure turned by more than this is moved (its parts \
re-used, taken down and put up again); less: existing. No effect on the time.";

/// What *Show: Foundations* does, on hover.
const FOUNDATIONS_HELP: &str = "The concrete, formwork and steel of the foundations the structures \
stand on, from the foundations' files (no parts library needed). Not in the exchange file and not \
compared with another line.";

/// The bills of the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Show {
    /// The parts, from the parts library.
    #[default]
    Parts,
    /// The foundations ([`crate::foundation_bill`]).
    Foundations,
    /// The equipment ([`crate::equipment_bill`]).
    Equipment,
}

/// The Bill of materials: parts window.
#[derive(Default)]
pub struct PartsWindow {
    /// Shown.
    pub open: bool,
    /// Which bill is shown.
    pub show: Show,
    /// The foundations' bill.
    pub foundations: crate::foundation_bill::FoundationBill,
    /// The equipment's.
    pub equipment: crate::equipment_bill::EquipmentBill,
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
    /// *Compared with*: a branch or a tag (none: no comparison).
    pub against: Option<String>,
    /// The tolerances the structures are matched by.
    pub tolerance: Tolerance,
    /// The status shown (none: every one).
    pub status: Option<Status>,
    /// The difference with the line compared with (or why there is none).
    pub difference: Option<Result<DifferenceBill, String>>,
    /// What the comparison took from this line's libraries, and its time.
    pub compared_note: String,
    /// The bill shown: the line's, or the route's.
    shown: Option<PartsBill>,
    /// The difference shown: the route's, the status's.
    shown_difference: Option<DifferenceBill>,
    /// What the last export did.
    status_text: String,
    /// What the last bill was made from ([`crate::revision`]).
    stamp: crate::revision::Stamp,
    /// Counts the bills made.
    made: u64,
    /// The table's rows, by the bills made, the route, the view and the
    /// status shown.
    rows: crate::check_ui::CachedRows<(u64, Option<String>, bool, Option<Status>)>,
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

/// The parts library of `model` for the sheets ([`library`]), or why
/// there is none (not read, no file: [`NO_LIBRARY`]).
pub fn library_or_why(model: &Model) -> Result<PartsLibrary, String> {
    let (lib, _) = library(model).map_err(|e| format!("parts library: {e}"))?;
    if lib.files.is_empty() {
        Err(NO_LIBRARY.to_owned())
    } else {
        Ok(lib)
    }
}

/// The line compared with: resolved, its parts library, its name, and
/// what it took from the line worked on's libraries.
pub struct Compared {
    /// Resolved with its own structure types and insulators (else the
    /// line worked on's).
    pub line: ohl_line::Line,
    /// Its own parts library, else the line worked on's.
    pub library: PartsLibrary,
    /// `branch X` or `tag T (abc1234567)`.
    pub name: String,
    /// What it took from the line worked on, in words.
    pub said: Vec<String>,
}

/// The branch or tag `target` of the project open: its line as it
/// is (a branch's working state, a tag's revision), resolved with
/// its own structure types and insulators where it keeps them (else the
/// line worked on's), and its own parts library (else `planned`, said). A
/// revision keeps no route's library release: those the routes hold now are
/// taken, as for the line worked on (2026-12-31).
///
/// Expected cost: a branch in memory; a tag's revision read (one
/// blob per object, about 10 µs each); resolving the structures.
pub fn compared_line(
    model: &Model,
    target: &str,
    planned: &PartsLibrary,
) -> Result<Compared, String> {
    let session = model
        .session()
        .ok_or("compare with a branch: open a project")?;
    let mut said = Vec::new();
    let (line, parts, name) = if session.is_line(target) {
        let stored = session.line_named(target).map_err(|e| e.to_string())?;
        let own = model.line_libraries(target)?;
        let line = match own.types.as_ref().or(model.types.as_ref()) {
            Some((s, i)) => stored.resolve(s, i).map_err(|e| e.to_string())?,
            None => stored.clone(),
        };
        let parts = session
            .line_library_files(target, ohl_bom::parts::KIND)
            .map_err(|e| e.to_string())?;
        (line, parts, format!("branch {target}"))
    } else {
        let id = session
            .resolve_revision(target)
            .map_err(|e| format!("{target}: {e}"))?;
        let state = session.revision_state(&id).map_err(|e| e.to_string())?;
        let entries = session.route_library_entries();
        if ohl_session::libraries::releases_said(&entries) {
            said.push(ohl_session::libraries::RELEASES_NOW.into());
        }
        let own_types = !state.library_files("structures").is_empty();
        let line = if own_types {
            ohl_session::versions::resolved_line_with(&state, &entries)?
        } else {
            let mut stored = state.line().map_err(|e| e.to_string())?;
            if !entries.is_empty() {
                stored.route_libraries =
                    std::sync::Arc::new(ohl_session::route_libraries_from(&entries));
            }
            match &model.types {
                Some((s, i)) if ohl_session::libraries::needed(&stored) => {
                    if stored.structures.iter().any(|x| x.structure_type.is_some()) {
                        said.push("keeps no structure types of its own: this line's used".into());
                    }
                    stored.resolve(s, i).map_err(|e| e.to_string())?
                }
                _ => stored,
            }
        };
        let parts = state
            .library_files(ohl_bom::parts::KIND)
            .into_iter()
            .map(|(n, t)| (n.to_owned(), t.to_owned()))
            .collect();
        let name = format!("tag {target} ({})", ohl_session::versions::short(&id));
        (line, parts, name)
    };
    let library = if parts.is_empty() {
        said.push("keeps no parts library of its own: this line's used".into());
        planned.clone()
    } else {
        PartsLibrary::from_texts(&parts)?
    };
    Ok(Compared {
        line,
        library,
        name,
        said,
    })
}

/// What *Compared with* offers: the branches but the one worked on,
/// then the tags (key, words).
fn offered(model: &Model) -> Vec<(String, String)> {
    let Some(s) = model.session() else {
        return Vec::new();
    };
    let current = s.current_line();
    let mut out: Vec<(String, String)> = s
        .lines()
        .unwrap_or_default()
        .into_iter()
        .filter(|l| l.name != current)
        .map(|l| (l.name.clone(), format!("branch {}", l.name)))
        .collect();
    out.extend(
        s.refs()
            .unwrap_or_default()
            .into_iter()
            .filter(|r| r.kind == ohl_session::versions::RefKind::Tag)
            .map(|r| (r.name.clone(), format!("tag {}", r.name))),
    );
    out
}

impl PartsWindow {
    /// Opens the window and makes the bill.
    pub fn open(&mut self, model: &Model) {
        self.open = true;
        self.make(model);
    }

    /// Makes the bill of the line as it is now, and its difference with
    /// the line compared with.
    pub fn make(&mut self, model: &Model) {
        self.stamp.started(model.revision(), self.asked());
        let mut planned = None;
        self.result = Some(library(model).and_then(|(lib, from)| {
            self.from = from;
            self.missing = lib.missing_references();
            if lib.files.is_empty() {
                return Err(NO_LIBRARY.to_owned());
            }
            let bill = parts_bill(&model.line, &lib);
            planned = Some(lib);
            Ok(bill)
        }));
        self.difference = None;
        self.compared_note.clear();
        if let (Some(target), Some(Ok(bill)), Some(lib)) = (&self.against, &self.result, &planned) {
            let started = std::time::Instant::now();
            let tol = self.tolerance;
            let made = tol.check().and_then(|()| {
                let other = compared_line(model, target, lib)?;
                let theirs = parts_bill(&other.line, &other.library);
                let d = difference(&model.line, bill, &other.line, &theirs, &other.name, tol);
                Ok((d, other.name, other.said))
            });
            self.difference = Some(made.map(|(d, name, said)| {
                let mut note = format!(
                    "Compared with {name} in {:.0} ms (read and resolved, no solve)",
                    started.elapsed().as_secs_f64() * 1000.0
                );
                for n in said {
                    note.push_str(&format!("; {name} {n}"));
                }
                self.compared_note = note;
                d
            }));
        }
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

    /// The bill shown made again for the route chosen, and the difference
    /// for the route and the status.
    fn scope(&mut self, model: &Model) {
        self.shown = match (&self.result, &self.route) {
            (Some(Ok(b)), Some(r)) => Some(b.for_route(&model.line, r)),
            (Some(Ok(b)), None) => Some(b.clone()),
            _ => None,
        };
        self.shown_difference = match &self.difference {
            Some(Ok(d)) => {
                let d = match &self.route {
                    Some(r) => d.for_route(r),
                    None => d.clone(),
                };
                Some(match self.status {
                    Some(st) => d.only_statuses(&[st]),
                    None => d,
                })
            }
            _ => None,
        };
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    /// The route, the status and **Per structure** choose among
    /// the rows made.
    fn asked(&self) -> crate::revision::Asked {
        crate::revision::Asked::nothing().the(
            "the line compared with",
            &(&self.against, self.against.as_ref().map(|_| self.tolerance)),
        )
    }

    /// What the bill was made from that changed since, in words.
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, USES, || self.asked()))
            .flatten()
    }

    /// The bill shown (the line's or a route's).
    #[cfg(test)]
    pub fn shown(&self) -> Option<&PartsBill> {
        self.shown.as_ref()
    }

    /// The difference shown (the route's, the status's).
    #[cfg(test)]
    pub fn shown_difference(&self) -> Option<&DifferenceBill> {
        self.shown_difference.as_ref()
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
                    match self.show {
                        Show::Foundations => return self.foundations.footer(ui, model),
                        Show::Equipment => {
                            ui.weak("Counted at once from the line as it is: nothing to run");
                            return;
                        }
                        Show::Parts => {}
                    }
                    let f = crate::check_ui::RunFooter {
                        running: None,
                        hover: "From the line, the parts library and the line compared with \
                                as they are now",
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

    /// The route the bill is of.
    fn route_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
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
        let rows = model.object_rows(crate::object_list::Kind::Routes);
        let how = crate::object_list::Choose {
            current: Some(self.route.as_deref().unwrap_or("")),
            first: &[("", "the whole line")],
            ..Default::default()
        };
        let text = name(&self.route);
        let (picked, r) = crate::object_list::combo(ui, "parts-route", &rows, text, None, how);
        if let Some(id) = picked {
            self.route = (!id.is_empty()).then_some(id);
        }
        r.on_hover_text(
            "A route's bill holds the structures on it; a structure on several routes \
                     is in each route's bill, once in the line's",
        );
        if self.route != before {
            self.scope(model);
        }
    }

    /// The choices: the library, the scope, the line compared with, the
    /// status shown, the exports and the options.
    fn choices(&mut self, ui: &mut egui::Ui, model: &Model) {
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
            self.route_ui(ui, model);
            ui.separator();
            ui.label("Compared with:");
            let offered = offered(model);
            let words = |a: &Option<String>| match a {
                None => "nothing (this line's bill)".to_owned(),
                Some(k) => offered
                    .iter()
                    .find(|(key, _)| key == k)
                    .map_or(format!("{k} (not in the project)"), |(_, w)| w.clone()),
            };
            let before = self.against.clone();
            ui.add_enabled_ui(model.session().is_some(), |ui| {
                egui::ComboBox::from_id_salt("parts-against")
                    .selected_text(words(&self.against))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.against, None, words(&None));
                        for (key, w) in &offered {
                            ui.selectable_value(&mut self.against, Some(key.clone()), w);
                        }
                    })
                    .response
                    .on_hover_text(COMPARED_HELP)
                    .on_disabled_hover_text("Open a project: its branches and tags");
            });
            if self.against != before {
                self.status = None;
                self.make(model);
            }
            if self.against.is_some() {
                ui.label("Show:");
                let before = self.status;
                let words = |s: Option<Status>| s.map_or("every status", Status::words);
                egui::ComboBox::from_id_salt("parts-status")
                    .selected_text(words(self.status))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.status, None, words(None));
                        for s in Status::ALL {
                            ui.selectable_value(&mut self.status, Some(s), s.words());
                        }
                    })
                    .response
                    .on_hover_text(
                        "A bill per status: the structures of that status, their parts and \
                         what is done with them",
                    );
                if self.status != before {
                    self.scope(model);
                }
            }
        });
        ui.horizontal(|ui| self.exports(ui, model));
        if !self.status_text.is_empty() {
            ui.label(egui::RichText::new(&self.status_text).small().weak());
        }
    }

    /// The export buttons and the options.
    fn exports(&mut self, ui: &mut egui::Ui, model: &Model) {
        let bill = self.shown.as_ref();
        let diff = self.shown_difference.as_ref();
        let all = match &self.difference {
            Some(Ok(d)) => Some(match &self.route {
                Some(r) => d.for_route(r),
                None => d.clone(),
            }),
            _ => None,
        };
        let compared = self.against.is_some();
        let mut files = vec![
            (
                "Totals CSV…",
                if compared {
                    "One row per action (order, dismantle, re-use, keep) and part: quantity, \
                     unit, mass, the structures, its keys — of the statuses shown"
                } else {
                    "One row per part: quantity, unit, mass, the structures holding it, its keys"
                },
                "bill-of-parts-totals.csv",
                if compared {
                    diff.map(DifferenceBill::totals_csv)
                } else {
                    bill.map(PartsBill::totals_csv)
                },
            ),
            (
                "Exchange file (JSON)…",
                "The bill for another program (an ERP): format ohl-parts-bill version 2 — its \
                 scope, the line and library it is made from, totals, rows with their sources, \
                 notes; compared with another line, each structure's status and each part's \
                 action beside them (every status)",
                "bill-of-parts.json",
                bill.and_then(|b| {
                    serde_json::to_string_pretty(&b.exchange_with(all.as_ref())).ok()
                }),
            ),
        ];
        if compared {
            files.push((
                "Statuses CSV…",
                "One row per structure: its status, how it was matched, how far it moved and \
                 turned, its type before and after, its routes",
                "structure-statuses.csv",
                diff.map(DifferenceBill::structures_csv),
            ));
        }
        for (label, hover, name, text) in files {
            if ui
                .add_enabled(text.is_some(), egui::Button::new(label))
                .on_hover_text(hover)
                .clicked()
                && let Some(text) = text
                && let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file()
            {
                self.status_text = match std::fs::write(&path, text) {
                    Ok(()) => format!("wrote {}", path.display()),
                    Err(err) => format!("{}: {err}", path.display()),
                };
            }
        }
        let mut again = false;
        crate::menu::options_menu(ui, "Options", |ui| {
            ui.checkbox(&mut self.per_structure, "Per structure")
                .on_hover_text(PER_STRUCTURE_HELP);
            ui.add_enabled_ui(compared, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Same place within");
                    again |= ui
                        .add(
                            egui::DragValue::new(&mut self.tolerance.place_m)
                                .range(0.0..=100.0)
                                .speed(0.05)
                                .suffix(" m"),
                        )
                        .on_hover_text(TOLERANCE_HELP)
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Turned by more than");
                    again |= ui
                        .add(
                            egui::DragValue::new(&mut self.tolerance.angle_deg)
                                .range(0.0..=180.0)
                                .speed(0.1)
                                .suffix("°"),
                        )
                        .on_hover_text(ANGLE_HELP)
                        .changed();
                    ui.label("is moved");
                });
            });
        });
        if again {
            self.make(model);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Option<Vec<Selection>> {
        let guide = match self.show {
            Show::Parts => HELP,
            Show::Foundations => crate::foundation_bill::HELP,
            Show::Equipment => crate::equipment_bill::HELP,
        };
        crate::help::guide_button(ui, "Bill of materials", guide);
        ui.horizontal(|ui| {
            ui.label("Show:");
            ui.radio_value(&mut self.show, Show::Parts, "Parts");
            ui.radio_value(&mut self.show, Show::Foundations, "Foundations")
                .on_hover_text(FOUNDATIONS_HELP);
            ui.radio_value(&mut self.show, Show::Equipment, "Equipment")
                .on_hover_text(crate::equipment_bill::HOW);
        });
        if self.show != Show::Parts {
            ui.horizontal(|ui| {
                self.route_ui(ui, model);
                ui.separator();
                ui.checkbox(&mut self.per_structure, "Per structure")
                    .on_hover_text("One row per structure; else one per item over all of them");
            });
            ui.separator();
            let route = self.route.clone();
            let (route, each) = (route.as_deref(), self.per_structure);
            return if self.show == Show::Equipment {
                self.equipment.ui(ui, model, route, each)
            } else {
                self.foundations.ui(ui, model, route, each)
            };
        }
        self.choices(ui, model);
        ui.separator();
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, true)
        {
            self.make(model);
        }
        if let Some(Err(e)) = &self.difference {
            ui.colored_label(ui.visuals().error_fg_color, format!("Not compared: {e}"));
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
                let key = (
                    self.made,
                    self.route.clone(),
                    self.per_structure,
                    self.status,
                );
                if self.against.is_some() {
                    // Not compared (said above): nothing shown as if it were.
                    let d = self.shown_difference.as_ref()?;
                    return difference_ui(
                        ui,
                        d,
                        &self.compared_note,
                        self.per_structure,
                        key,
                        &mut self.rows,
                    );
                }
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

/// The difference: per action and part (or per structure, its status),
/// the counts, masses and notes under it; the structures of a row
/// clicked (the removed ones are not in this line: not selected).
fn difference_ui(
    ui: &mut egui::Ui,
    d: &DifferenceBill,
    note: &str,
    per_structure: bool,
    key: (u64, Option<String>, bool, Option<Status>),
    cache: &mut crate::check_ui::CachedRows<(u64, Option<String>, bool, Option<Status>)>,
) -> Option<Vec<Selection>> {
    let below = 110.0 + 18.0 * d.notes.len().min(8) as f32;
    let removed: std::collections::BTreeSet<&str> = d
        .structures
        .iter()
        .filter(|s| s.status == Status::Removed)
        .map(|s| s.structure.as_str())
        .collect();
    let select = |ids: &[String]| -> Option<Vec<Selection>> {
        let ids: Vec<Selection> = ids
            .iter()
            .filter(|s| !removed.contains(s.as_str()))
            .map(|s| Selection::Structure(s.clone()))
            .collect();
        (!ids.is_empty()).then_some(ids)
    };
    let clicked = if per_structure {
        let rows = cache.get_or_build(key, || status_rows(d));
        crate::check_ui::ResultTable::new("parts-statuses", status_cols())
            .rows_kept(rows)
            .no_filter()
            .csv("structure-statuses-shown.csv")
            .full_csv(
                "bill-of-parts-difference.csv",
                "Every row with its status, action and source (as ohl parts --against --csv \
                 writes them)",
                || d.rows_csv(),
            )
            .below(below)
            .ui(ui)
            .and_then(|k| d.structures.get(k))
            .and_then(|s| select(std::slice::from_ref(&s.structure)))
    } else {
        let rows = cache.get_or_build(key, || action_rows(d));
        crate::check_ui::ResultTable::new("parts-actions", action_cols())
            .rows_kept(rows)
            .no_filter()
            .group_by(&[0])
            .csv("bill-of-parts-difference-shown.csv")
            .full_csv(
                "bill-of-parts-difference.csv",
                "Every row with its status, action and source (as ohl parts --against --csv \
                 writes them)",
                || d.rows_csv(),
            )
            .below(below)
            .ui(ui)
            .and_then(|k| d.totals.get(k))
            .and_then(|t| select(&t.structures))
    };
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("parts-difference-under")
        .max_height((below - 16.0).max(40.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.strong(d.counts_text());
            let masses: Vec<String> = d
                .masses()
                .into_iter()
                .filter(|(a, kg, without)| {
                    *kg > 0.0 || !without.is_empty() || d.totals.iter().any(|t| t.action == *a)
                })
                .map(|(a, kg, without)| {
                    let mut m = format!("{} {:.1} t", a.words(), kg / 1000.0);
                    if !without.is_empty() {
                        m.push_str(&format!(" (without {}: no mass given)", without.join(", ")));
                    }
                    m
                })
                .collect();
            if !masses.is_empty() {
                ui.label(format!("Mass: {}", masses.join("; ")));
            }
            if !note.is_empty() {
                ui.label(egui::RichText::new(note).small().weak());
            }
            let notes = d.notes.iter().map(|n| &n.text);
            let warning = crate::check_help::Tone::Warning;
            crate::check_help::told(ui, "parts-of-notes", 160.0, notes, warning);
        });
    clicked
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
            let missing = missing.iter().map(|m| format!("Parts library: {m}"));
            let notes = bill.notes.iter().map(|n| n.text.clone()).chain(missing);
            let warning = crate::check_help::Tone::Warning;
            crate::check_help::told(ui, "parts-notes", 160.0, notes, warning);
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

/// The columns of the difference per action.
fn action_cols() -> Vec<crate::check_ui::Col> {
    use crate::check_ui::Col;
    let mut cols = vec![Col::text("Action").tip(
        "order: in the planned line only; dismantle: in the line compared with only; \
         re-use: on a moved structure, taken down and put up again; keep: stays",
    )];
    cols.extend(total_cols());
    cols
}

/// The columns of the statuses.
fn status_cols() -> Vec<crate::check_ui::Col> {
    use crate::check_ui::Col;
    vec![
        Col::text("Structure"),
        Col::text("Status"),
        Col::text("Matched by").tip(
            "id: the same id in both lines; place: another id, the one structure within the \
             tolerance (renumbered); empty: new or removed",
        ),
        Col::text("Was").tip("Its id in the line compared with, when another"),
        Col::text("Before").tip("Its type and extension in the line compared with"),
        Col::text("After").tip("Its type and extension in this line"),
        Col::num("Moved [m]").tip("Horizontally, between its two places"),
        Col::num("Turned [°]"),
        Col::text("Routes"),
    ]
}

/// A quantity cell: as the exports write it, sorted by its value.
fn quantity_cell(q: f64) -> crate::check_ui::Cell {
    crate::check_ui::Cell::sorted(quantity_text(q), q)
}

/// The description of a part: in the error colour when not in the
/// library.
fn description_cell(description: &str, missing: bool) -> crate::check_ui::Cell {
    crate::check_ui::Cell::text(description)
        .bad(missing)
        .tip(if missing {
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
                    description_cell(&t.description, t.missing),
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
                    description_cell(&t.description, t.missing),
                    quantity_cell(t.quantity),
                    Cell::text(&t.unit),
                    Cell::num(t.mass_kg, 1),
                ],
                t.missing,
            )
        })
        .collect()
}

fn action_rows(d: &DifferenceBill) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::{Cell, Row};
    d.totals
        .iter()
        .map(|t| {
            let keys: Vec<String> = t.keys.iter().map(|(k, v)| format!("{k}={v}")).collect();
            Row::new(
                vec![
                    Cell::text(t.action.words()),
                    Cell::text(&t.part),
                    description_cell(&t.description, t.missing),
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

fn status_rows(d: &DifferenceBill) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::{Cell, Row};
    use ohl_bom::parts_status::MatchedBy;
    d.structures
        .iter()
        .map(|s| {
            let removed = s.status == Status::Removed;
            Row::new(
                vec![
                    Cell::text(&s.structure).tip(if removed { REMOVED_HOVER } else { "" }),
                    Cell::text(s.status.words()).tip(s.words(d.tolerance)),
                    Cell::text(match s.matched_by {
                        Some(MatchedBy::Id) => "id",
                        Some(MatchedBy::Place) => "place",
                        None => "",
                    }),
                    Cell::text(s.compared.as_deref().unwrap_or("")),
                    Cell::text(s.before.as_deref().unwrap_or("")),
                    Cell::text(s.after.as_deref().unwrap_or("")),
                    Cell::num(s.moved_m, 2),
                    Cell::num(s.turned_deg, 1),
                    Cell::text(s.routes.join(", ")),
                ],
                false,
            )
        })
        .collect()
}

/// A removed structure's row: it is not in this line.
const REMOVED_HOVER: &str = "Removed: in the line compared with only (a click selects nothing)";
