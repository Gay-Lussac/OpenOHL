// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Bill of materials › Parts › **Foundations** (2026-12-24): the concrete,
//! the formwork and the steel of the foundations the line's structures stand
//! on, structure by structure and in all. Counted by the same code as in
//! OHL-Foundations ([`ohl_foundation_link::steel::quantities`]), from the
//! foundation's file, where the structure's legs are, and how the surface
//! falls there. **What is not counted is said**, and a structure whose
//! foundation cannot be counted is named with the reason, never left out in
//! silence. No foundation is calculated here.

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui;
use ohl_bom::parts::quantity_text;
use ohl_core::budget::CancelToken;
use ohl_foundation_link::profiles::profiles;
use ohl_foundation_link::steel::quantities;
use ohl_foundation_model::corner::Corners;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::quantities::Quantities;
use ohl_foundation_model::steel::mm;
use ohl_sections::SectionLibrary;
use ohl_structures::StructureLibrary;
use ohl_terrain::Terrain;

use crate::check_ui::{Cell, Col, Row};
use crate::foundations_under::{Feet, Standing, higher, standing};
use crate::job::Job;
use crate::model::Model;
use crate::revision::{Asked, Uses};
use crate::selection::Selection;
use crate::stands_on::{Library, crs_of, entries_to_confirm};

/// The page and section of the user guide.
pub const HELP: (&str, &str) = ("user-guide/bom-and-cost", "foundations");

/// What it is, over the table.
pub const WHAT: &str = "Concrete, formwork and steel of the foundations the structures stand on, \
     counted from their files as OHL-Foundations counts them. No foundation is calculated here: \
     whether one holds, OHL-Foundations says.";

/// How it counts, on hover and in the user guide.
pub const HOW: &str = "All feet of a structure together. Concrete: its outer volume, the steel in \
     it not taken off. Formwork: every upright face of the concrete, those against the ground too. \
     Bars: the line of their middle. Weights: with the density the foundation's file gives. \
     Footings down a slope have the longer chimneys, by the ground's file, else by the line's \
     terrain. Never counted: excavation, blinding concrete, fill, micropiles.";

/// The foundation of one structure, counted.
#[derive(Debug, Clone)]
pub struct Counted {
    /// The structure.
    pub structure: String,
    /// The id of its foundation.
    pub foundation: String,
    /// What it takes, shared with the structures alike.
    pub takes: Arc<Quantities>,
    /// How its concrete is called: a pad, or the corner of beams.
    pub called: Corners,
    /// What is not in it, in words, beside what that says itself.
    pub said: Vec<String>,
    /// The entries of the library it takes values from (a density, a bar)
    /// that nobody has confirmed, in words.
    pub to_confirm: Option<String>,
}

impl Counted {
    /// Everything that is not in it.
    fn not_counted(&self) -> impl Iterator<Item = String> {
        (self.takes.not_counted.iter().chain(&self.said)).map(|n| self.called.said(n))
    }
}

/// The bill.
#[derive(Debug, Clone, Default)]
pub struct Bill {
    /// Per structure, in line order.
    pub rows: Vec<Counted>,
    /// The structures the line names no foundation for.
    pub none: Vec<String>,
    /// Those whose foundation could not be counted, and why.
    pub open: Vec<(String, String)>,
    /// Of the bill as a whole.
    pub notes: Vec<String>,
}

/// One item of it over its structures.
#[derive(Debug, Clone, PartialEq)]
pub struct Total {
    /// Concrete, formwork, bars, other steel, grout, or the foundations.
    pub kind: &'static str,
    /// Which.
    pub what: String,
    pub quantity: f64,
    pub unit: &'static str,
    /// kg (none: not known of all of it, or no weight at all).
    pub mass: Option<f64>,
    /// Its structures.
    pub structures: Vec<String>,
}

/// The kinds, in the order they are shown.
const KINDS: [&str; 6] = [
    "Foundations",
    "Concrete",
    "Formwork",
    "Bars",
    "Other steel",
    "Grout",
];

/// What one foundation adds to the items: kind, which, how much, unit, kg.
type Adds = (&'static str, String, f64, &'static str, Option<f64>);

fn items(c: &Counted) -> Vec<Adds> {
    let q = &c.takes;
    let mut out: Vec<Adds> = vec![(KINDS[0], c.foundation.clone(), 1.0, "pcs", None)];
    for b in &q.concrete {
        let part = c.called.said(b.part.words());
        out.push((KINDS[1], part.clone(), b.volume, "m³", None));
        if b.formwork > 0.0 {
            out.push((KINDS[2], part, b.formwork, "m²", None));
        }
    }
    for d in q.by_diameter() {
        let what = format!("Ø {} {}", mm(d.diameter), d.grade);
        out.push((KINDS[3], what.trim().to_owned(), d.length, "m", d.mass));
    }
    for p in &q.pieces {
        let what = format!("{} {}", p.what.words(), p.made_of);
        #[allow(clippy::cast_precision_loss)]
        let n = p.number as f64;
        out.push((KINDS[4], what.trim().to_owned(), n, "pcs", p.mass));
    }
    if q.grout > 0.0 {
        out.push((KINDS[5], "under base plates".into(), q.grout, "m³", None));
    }
    out
}

impl Bill {
    /// The part of it for the structures `keep` keeps.
    pub fn only(&self, keep: impl Fn(&str) -> bool) -> Self {
        Self {
            rows: (self.rows.iter())
                .filter(|r| keep(&r.structure))
                .cloned()
                .collect(),
            none: self.none.iter().filter(|s| keep(s)).cloned().collect(),
            open: (self.open.iter())
                .filter(|(s, _)| keep(s))
                .cloned()
                .collect(),
            notes: self.notes.clone(),
        }
    }

    /// Item by item over all of them.
    pub fn totals(&self) -> Vec<Total> {
        let mut out: BTreeMap<(usize, String), Total> = BTreeMap::new();
        for c in &self.rows {
            for (kind, what, quantity, unit, mass) in items(c) {
                let at = KINDS.iter().position(|k| *k == kind).unwrap_or(0);
                match out.get_mut(&(at, what.clone())) {
                    Some(t) => {
                        t.quantity += quantity;
                        t.mass = t.mass.zip(mass).map(|(a, b)| a + b);
                        if t.structures.last() != Some(&c.structure) {
                            t.structures.push(c.structure.clone());
                        }
                    }
                    None => {
                        let t = Total {
                            kind,
                            what: what.clone(),
                            quantity,
                            unit,
                            mass,
                            structures: vec![c.structure.clone()],
                        };
                        out.insert((at, what), t);
                    }
                }
            }
        }
        out.into_values().collect()
    }

    /// All of it in one line.
    pub fn in_all(&self) -> String {
        let of = |f: fn(&Quantities) -> f64| self.rows.iter().map(|r| f(&r.takes)).sum::<f64>();
        // (A weight not known is said, never counted as none.)
        let steel = |words: &str, f: fn(&Quantities) -> Option<f64>| {
            let known: f64 = self.rows.iter().filter_map(|r| f(&r.takes)).sum();
            let without = self.rows.iter().filter(|r| f(&r.takes).is_none()).count();
            let mut out = format!("{words} {:.2} t", known / 1000.0);
            if without > 0 {
                out += &format!(" without {without} foundations whose weight is not known");
            }
            out
        };
        let mut all = vec![
            format!("{} foundations", self.rows.len()),
            format!("concrete {:.1} m³", of(Quantities::volume)),
            format!("formwork {:.1} m²", of(Quantities::formwork)),
        ];
        if self.rows.iter().any(|r| !r.takes.bars.is_empty()) {
            all.push(steel("bars", Quantities::bar_mass));
        }
        if self.rows.iter().any(|r| !r.takes.pieces.is_empty()) {
            all.push(steel("other steel", Quantities::piece_mass));
        }
        let grout = of(|q| q.grout);
        if grout > 0.0 {
            all.push(format!("grout {grout:.3} m³"));
        }
        format!("In all: {}", all.join("; "))
    }

    /// What is missing in it, each reason once with its structures.
    pub fn missing(&self) -> Vec<String> {
        let mut why: Vec<(String, Vec<&str>)> = Vec::new();
        let not_in = (self.open.iter()).map(|(s, e)| (format!("Not in the bill: {e}"), s));
        let not_counted = (self.rows.iter())
            .flat_map(|r| (r.not_counted()).map(|n| (not_counted(&n), &r.structure)));
        let to_confirm = (self.rows.iter())
            .filter_map(|r| Some((r.to_confirm.as_ref()?, &r.structure)))
            .map(|(e, s)| (format!("Counted with {e}"), s));
        for (text, s) in not_in.chain(not_counted).chain(to_confirm) {
            match why.iter_mut().find(|w| w.0 == text) {
                Some(w) => w.1.push(s),
                None => why.push((text, vec![s])),
            }
        }
        if !self.none.is_empty() {
            let none = self.none.iter().map(String::as_str).collect();
            why.push(("Without a foundation in the line".into(), none));
        }
        let of = |all: &[&str]| match all {
            [one] => format!("structure {one}"),
            all if all.len() <= NAMED => format!("structures {}", all.join(", ")),
            all => format!(
                "{} structures: {} and {} more",
                all.len(),
                all[..NAMED].join(", "),
                all.len() - NAMED
            ),
        };
        (self.notes.iter().cloned())
            .chain(why.iter().map(|(t, all)| format!("{t} [{}]", of(all))))
            .collect()
    }
}

/// `text` as said of a bill (what OHL-Foundations draws as well begins with
/// that it is not drawn).
fn not_counted(text: &str) -> String {
    let what = text
        .strip_prefix("not drawn and not counted")
        .unwrap_or(text);
    format!("Not counted: {}", what.trim_start_matches([':', ',', ' ']))
}

/// How many structures are named before the rest is counted.
const NAMED: usize = 8;

/// What a run is made from: nothing of it is looked at on the window's
/// thread.
pub struct Inputs {
    line: crate::off_thread::Shared<ohl_line::Line>,
    types: Option<StructureLibrary>,
    library: Arc<Library>,
    sections: PathBuf,
    terrain: Option<Arc<Terrain>>,
}

impl Inputs {
    /// Of `model` as it is.
    pub fn of(model: &Model, library: Arc<Library>) -> Self {
        Self {
            line: model.line.clone(),
            types: model.types.as_ref().map(|t| t.0.clone()),
            library,
            sections: model.sections_folder(),
            terrain: model.ground.clone(),
        }
    }

    /// The bill of the whole line; `done`: structures looked at.
    pub fn bill(&self, token: &CancelToken, done: &AtomicUsize) -> Result<Bill, String> {
        let mut out = Bill::default();
        let sections = SectionLibrary::load(&self.sections).unwrap_or_else(|e| {
            out.notes.push(format!(
                "The section library does not read, so nothing cut from a profile is counted: {e}"
            ));
            SectionLibrary::default()
        });
        let versions = ohl_loads::route_types::TypeVersions::of(&self.line);
        let mut stands: HashMap<Standing, Result<(Feet, Profiles), String>> = HashMap::new();
        // (The same foundation under the same feet, each as high above its
        // surface: counted once.)
        let mut alike: HashMap<(Standing, String, Vec<u64>), Arc<Quantities>> = HashMap::new();
        for s in &self.line.structures {
            if token.is_cancelled() {
                return Err("stopped".into());
            }
            done.fetch_add(1, Ordering::Relaxed);
            let under = s.foundation.as_deref();
            let Some(id) = under.and_then(|f| f.foundation_type.as_ref()) else {
                out.none.push(s.id.clone());
                continue;
            };
            let mut counted = || -> Result<Counted, String> {
                let f = self.library.foundation(id)?;
                let of = standing(s, &versions).ok_or("it has no structure type")?;
                let there = (stands.entry(of.clone()))
                    .or_insert_with_key(|of| self.standing(of, &sections))
                    .as_ref();
                let (feet, profiles) = there.map_err(Clone::clone)?;
                let mut said = Vec::new();
                let ground = match under.and_then(|f| f.ground.as_deref()) {
                    None => None,
                    Some(g) => (self.library.ground(g))
                        .map_err(|e| said.push(format!("longer chimneys down a slope: {e}")))
                        .ok(),
                };
                let (higher, level) = higher(
                    s,
                    f,
                    ground,
                    feet,
                    crs_of(&self.line),
                    self.terrain.as_deref(),
                );
                if said.is_empty() {
                    said.extend(level.map(str::to_owned));
                }
                let bits = higher.iter().map(|h| h.to_bits()).collect();
                let takes = (alike.entry((of, id.clone(), bits)))
                    .or_insert_with(|| Arc::new(quantities(f, &feet.at, &higher, profiles)))
                    .clone();
                Ok(Counted {
                    structure: s.id.clone(),
                    foundation: id.clone(),
                    takes,
                    called: Corners::of(f),
                    said,
                    to_confirm: entries_to_confirm(f),
                })
            };
            match counted() {
                Ok(c) => out.rows.push(c),
                Err(e) => out.open.push((s.id.clone(), e)),
            }
        }
        Ok(out)
    }

    /// The feet of a structure type as it stands, and its legs' profiles.
    fn standing(
        &self,
        of: &Standing,
        sections: &SectionLibrary,
    ) -> Result<(Feet, Profiles), String> {
        let types = self.types.as_ref();
        let feet = Feet::of(types, of)?;
        let (id, extension, legs) = of;
        let file = (types.and_then(|t| t.path(id)))
            .ok_or_else(|| format!("structure type {id}: no file read"))?;
        let text =
            std::fs::read_to_string(file).map_err(|e| format!("structure type {id}: {e}"))?;
        let all = profiles(&text, sections, extension.as_deref(), legs, &feet.at);
        Ok((feet, all))
    }
}

/// What `Revision` leaves out, as no result of the line changes with it: the
/// files of the foundations and grounds, and which structure stands on which.
#[derive(Clone)]
struct StoodOn {
    files: Arc<Library>,
    which: u64,
}

impl StoodOn {
    fn of(model: &Model) -> Self {
        let mut which = std::hash::DefaultHasher::new();
        for s in &model.line.structures {
            let f = s.foundation.as_deref();
            (&s.id, f.map(|f| (&f.foundation_type, &f.ground))).hash(&mut which);
        }
        Self {
            files: model.foundations_read(),
            which: which.finish(),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self.which == other.which && Arc::ptr_eq(&self.files, &other.files)
    }
}

/// The table's part of the window of the bill of parts.
#[derive(Default)]
pub struct FoundationBill {
    /// The run and the line's bill.
    pub job: Job<Bill>,
    done: Arc<AtomicUsize>,
    /// What the bill was made from, and the run under way.
    from: Option<StoodOn>,
    asked: Option<StoodOn>,
    /// The same as it is, by the revisions of the line and the libraries.
    now: Option<([u64; 2], StoodOn)>,
    /// The bill of the route chosen, by the run and the route.
    shown: Option<((u64, Option<String>), Bill)>,
    rows: crate::check_ui::CachedRows<(u64, Option<String>, bool)>,
}

impl FoundationBill {
    /// Counts the line's as they are now, on a thread of its own. Nothing
    /// is set for it: the route and the rows chosen are shown only.
    pub fn run(&mut self, model: &Model, ctx: &egui::Context) {
        if self.job.running() || self.job.must_wait(model) {
            return;
        }
        let on = StoodOn::of(model);
        let inputs = Inputs::of(model, on.files.clone());
        self.asked = Some(on);
        self.done = Arc::default();
        let (token, done) = (self.job.cancel_token(), self.done.clone());
        self.job.run_units = model.line.structures.len();
        let asked = Asked::nothing();
        let ground = crate::check_ground::not_chosen(model);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let mut bill = inputs.bill(&token, &done)?;
            bill.notes.extend(ground);
            Ok(bill)
        });
    }

    /// What it was made from that changed since, in words.
    pub fn out_of_date(&mut self, model: &Model) -> Option<String> {
        let what = self
            .job
            .out_of_date(model, Uses::LINE_GROUND, Asked::nothing);
        let revision = [model.line_version, model.revisions.libraries];
        if self.now.as_ref().is_none_or(|(r, _)| *r != revision) {
            self.now = Some((revision, StoodOn::of(model)));
        }
        let same = match (&self.from, &self.now) {
            (Some(a), Some((_, b))) => a.same(b),
            _ => true,
        };
        what.or_else(|| {
            (!same && matches!(self.job.result, Some(Ok(_))))
                .then(|| "the foundations or grounds".to_owned())
        })
    }

    /// The bill of `route` (none: of the whole line), once made.
    pub fn shown(&mut self, model: &Model, route: Option<&str>) -> Option<&Bill> {
        let Some(Ok(all)) = &self.job.result else {
            return None;
        };
        let key = (self.job.generation, route.map(str::to_owned));
        if self.shown.as_ref().is_none_or(|(k, _)| *k != key) {
            let bill = match route {
                None => all.clone(),
                Some(route) => {
                    let of = model.line.structure_routes();
                    let on = |s: &str| of.get(s).is_some_and(|r| r.iter().any(|r| r == route));
                    all.only(on)
                }
            };
            self.shown = Some((key, bill));
        }
        self.shown.as_ref().map(|s| &s.1)
    }

    /// The footer: Run, or how far it is and Stop.
    pub fn footer(&mut self, ui: &mut egui::Ui, model: &Model) {
        let n = model.line.structures.len();
        let named = (model.line.structures.iter())
            .filter(|s| (s.foundation.as_ref()).is_some_and(|f| f.foundation_type.is_some()))
            .count();
        let done = self.done.load(Ordering::Relaxed);
        let f = crate::check_ui::RunFooter {
            running: (self.job.elapsed()).map(|t| crate::check_ui::Progress::of(t, done, n)),
            why_not: (named == 0).then(|| {
                "no structure of the line has a foundation (its window, Foundation)".to_owned()
            }),
            hover: "Counts the foundations of all structures from their files. The line is not \
                    changed and not solved",
            info: Some(match self.job.took {
                Some(t) => format!(
                    "{named} of {n} structures have a foundation; it took {:.1} s",
                    t.as_secs_f64()
                ),
                None => format!(
                    "{named} of {n} structures have a foundation; well under a second, also for thousands"
                ),
            }),
            ..Default::default()
        };
        match crate::check_ui::run_footer(ui, f, |_| {}) {
            crate::check_ui::Action::Run => self.run(model, ui.ctx()),
            crate::check_ui::Action::Stop => self.job.stop(),
            crate::check_ui::Action::None => {}
        }
    }

    /// The bill; the structures of a row clicked.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        route: Option<&str>,
        per_structure: bool,
    ) -> Option<Vec<Selection>> {
        let before = self.job.generation;
        self.job.poll();
        if self.job.generation != before {
            self.from = self.asked.take();
        }
        ui.weak(WHAT).on_hover_text(HOW);
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, !self.job.running())
        {
            self.run(model, ui.ctx());
        }
        match &self.job.result {
            None => {
                ui.label("Not counted yet: Run.");
                return None;
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                return None;
            }
            Some(Ok(_)) => {}
        }
        let key = (self.job.generation, route.map(str::to_owned), per_structure);
        self.shown(model, route)?;
        let (_, bill) = self.shown.as_ref()?;
        let missing = bill.missing();
        let below = 60.0 + 18.0 * missing.len().min(8) as f32;
        let clicked = if per_structure {
            let rows = self.rows.get_or_build(key, || structure_rows(bill));
            crate::check_ui::ResultTable::new("foundations-per-structure", structure_cols())
                .rows_kept(rows)
                .no_filter()
                .export_cols(7, &["not_counted_words"])
                .csv("bill-of-foundations-per-structure.csv")
                .below(below)
                .ui(ui)
                .and_then(|k| bill.rows.get(k))
                .map(|r| vec![Selection::Structure(r.structure.clone())])
        } else {
            let totals = bill.totals();
            let rows = self.rows.get_or_build(key, || total_rows(&totals));
            crate::check_ui::ResultTable::new("foundations-totals", total_cols())
                .rows_kept(rows)
                .no_filter()
                .group_by(&[0])
                .csv("bill-of-foundations.csv")
                .below(below)
                .ui(ui)
                .and_then(|k| totals.get(k))
                .map(|t| (t.structures.iter().cloned().map(Selection::Structure)).collect())
        };
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("foundations-under")
            .max_height((below - 16.0).max(40.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.strong(bill.in_all());
                for m in &missing {
                    ui.colored_label(ui.visuals().warn_fg_color, m);
                }
            });
        clicked
    }
}

const NOT_KNOWN: &str = "Not known: the density of the steel or the area of a profile is not given";

/// A weight, kg; one that is not known empty, and that said.
fn mass_cell(kg: Option<f64>) -> Cell {
    Cell::num(kg, 1).tip(if kg.is_some() { "" } else { NOT_KNOWN })
}

fn total_cols() -> Vec<Col> {
    vec![
        Col::text("Item"),
        Col::text("Which").tip("The part of the foundation, the bars' diameter and grade"),
        Col::num("Quantity").tip("In its unit, over the structures of the bill"),
        Col::text("Unit"),
        Col::num("Mass [kg]").tip("Of the steel; -: not known of all of it"),
        Col::num("Structures").tip("How many have it (a click selects them)"),
    ]
}

fn total_rows(totals: &[Total]) -> Vec<Row> {
    (totals.iter())
        .map(|t| {
            let steel = t.kind == KINDS[3] || t.kind == KINDS[4];
            #[allow(clippy::cast_precision_loss)]
            let n = t.structures.len() as f64;
            let cells = vec![
                Cell::text(t.kind),
                Cell::text(&t.what),
                Cell::sorted(rounded(t.quantity), t.quantity),
                Cell::text(t.unit),
                if steel {
                    mass_cell(t.mass)
                } else {
                    Cell::text("")
                },
                Cell::num(Some(n), 0).tip(t.structures.join(", ")),
            ];
            Row::new(cells, false)
        })
        .collect()
}

/// To a thousandth.
fn rounded(q: f64) -> String {
    quantity_text((q * 1000.0).round() / 1000.0)
}

fn structure_cols() -> Vec<Col> {
    vec![
        Col::text("Structure"),
        Col::text("Foundation"),
        Col::num("Concrete [m³]").tip("Its outer volume, the steel in it not taken off"),
        Col::num("Formwork [m²]").tip("Every upright face of the concrete"),
        Col::num("Bars [kg]"),
        Col::num("Other steel [kg]").tip("Stubs, cleats, plates, anchor bolts"),
        Col::num("Grout [m³]"),
        Col::text("Not counted").tip("How much is not in the row: on hover"),
    ]
}

fn structure_rows(bill: &Bill) -> Vec<Row> {
    (bill.rows.iter())
        .map(|r| {
            let q = &r.takes;
            let not: Vec<String> = r.not_counted().collect();
            let cells = vec![
                Cell::text(&r.structure),
                Cell::text(&r.foundation),
                Cell::num(Some(q.volume()), 2),
                Cell::num(Some(q.formwork()), 2),
                mass_cell(q.bar_mass()),
                mass_cell(q.piece_mass()),
                Cell::num(Some(q.grout), 3),
                Cell::text(match not.len() {
                    0 => String::new(),
                    1 => "1 thing".into(),
                    n => format!("{n} things"),
                })
                .tip(not.join("\n")),
            ];
            // (The table counts them, the file names them.)
            Row::new(cells, false).export([not.join("; ")])
        })
        .collect()
}
