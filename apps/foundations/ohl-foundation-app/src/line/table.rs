// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The table drawn: the head line that counts every structure, the filter, the
//! rows in view, the row clicked in full, Run with its estimate.

use eframe::egui;
use ohl_foundation_ui::notes::{self, Tone};
use ohl_foundation_ui::open::clipped;
use ohl_foundation_ui::{Times, about_words};
use ohl_ui::messages::{error_label, message, ok_color};
use ohl_ui::rows;
use ohl_ui::tool_window;

use super::kept::{CameTo, Kept};
use super::look::place_of;
use super::{LineTable, State, Wants};

/// Its page of the user guide.
pub const GUIDE: (&str, &str) = (
    "user-guide/foundations-of-a-line",
    "the-foundations-of-every-structure",
);

const INTRO: &str = "Every structure of the line with what it stands on and how that came out \
     last. Tick structures, then Run: each is worked out as the Foundation panel does.";

const MORE: &str = "OHL-Design wrote these structures with their loads, what they stand on and \
     the terrain there. What a structure stands on, and whether its ground is confirmed, is the \
     line's: changed in OHL-Design, or here for the ticked ones, which OHL-Design then takes. A result counts as long as the loads, the structure, its libraries, \
     the place, the foundation, the ground, the design code and this program are the same as when \
     it was worked out; else the row says what changed and shows neither outcome nor ratio. The \
     results are kept in a file beside the line, not in it. In active development (not approved \
     yet).";

/// The height kept under the rows for the one clicked, px.
const DETAIL: f32 = 150.0;

/// Which rows are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    All,
    NotKept,
    ToRun,
    Open,
    NotSafe,
    NotConfirmed,
    NotReady,
    Kept,
}

impl Show {
    const ALL: [Show; 8] = [
        Show::All,
        Show::NotKept,
        Show::ToRun,
        Show::Open,
        Show::NotSafe,
        Show::NotConfirmed,
        Show::NotReady,
        Show::Kept,
    ];

    fn name(self) -> &'static str {
        match self {
            Show::All => "every structure",
            Show::NotKept => "not kept, or failed",
            Show::ToRun => "not run, or changed since",
            Show::Open => "a limit exceeded, or something not checked",
            Show::NotSafe => "NOT ON THE SAFE SIDE, nothing else open",
            Show::NotConfirmed => "ground not confirmed",
            Show::NotReady => "cannot be run",
            Show::Kept => "kept, nothing open",
        }
    }
}

/// The columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Ticked,
    Structure,
    Type,
    Foundation,
    Ground,
    Confirmed,
    Outcome,
    Open,
    Used,
    Governs,
    Date,
}

const COLUMNS: [(Column, &str, &str); 11] = [
    (Column::Ticked, "\u{2714}", "Ticked: what Run is for"),
    (Column::Structure, "Structure", "The structure in the line"),
    (Column::Type, "Type", "Its structure type (file)"),
    (
        Column::Foundation,
        "Foundation",
        "The foundation the line names for it",
    ),
    (
        Column::Ground,
        "Ground",
        "The ground the line names for it, and how far from the structure it was taken",
    ),
    (
        Column::Confirmed,
        "Confirmed",
        "Whether somebody confirmed in OHL-Design that this ground is the one under this structure",
    ),
    (
        Column::Outcome,
        "Outcome",
        "How it came out; what changed since where that counts no more",
    ),
    (
        Column::Open,
        "Open",
        "What keeps it from passing: the limits exceeded and what is not checked, each different \
         thing counted once; without any, what is NOT ON THE SAFE SIDE",
    ),
    (
        Column::Used,
        "Used",
        "How much of what is allowed the governing part uses. Without a design code: the load over \
         the resistance, no factor on either",
    ),
    (
        Column::Governs,
        "Governs",
        "The foot or part, the clause or method, and its load case",
    ),
    (Column::Date, "Run on", "The day of the last result"),
];

/// The column sorted by, and whether upwards.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Sort(Option<(Column, bool)>);

/// The rows shown and the counts, made once per change.
#[derive(Default)]
pub(super) struct Shown {
    of: Option<(u64, Show, String, Sort, usize)>,
    rows: Vec<usize>,
    counts: Counts,
}

/// Every structure counted once.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Counts {
    of: usize,
    not_kept: usize,
    failed: usize,
    over: usize,
    open: usize,
    not_safe: usize,
    of_methods: usize,
    calculated: usize,
    kept: usize,
    changed: usize,
    not_run: usize,
    not_ready: usize,
    /// Beside these: a ground nobody confirmed.
    not_confirmed: usize,
    /// The largest ratio that counts, its structure and part.
    largest: Option<(f64, String, String)>,
}

/// What a result leaves open, `confirmed`: its ground is. What weighs most
/// counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Leaves {
    /// So many limits exceeded, so many things not checked.
    Keeps(usize, usize),
    /// Neither; so many things NOT ON THE SAFE SIDE there.
    NotSafe(usize),
    /// Only what its methods leave out whatever they calculate.
    OfMethods(usize),
    Nothing,
}

fn leaves(k: &Kept, confirmed: bool) -> Leaves {
    let (over, unchecked) = k.keeps();
    let unchecked = unchecked + usize::from(!confirmed);
    match (over + unchecked, k.not_safe, k.of_methods) {
        (0, 0, 0) => Leaves::Nothing,
        (0, 0, n) => Leaves::OfMethods(n),
        (0, n, _) => Leaves::NotSafe(n),
        _ => Leaves::Keeps(over, unchecked),
    }
}

/// What stands with every result by these methods.
const OF_METHODS: &str = "NOT ON THE SAFE SIDE, whatever is calculated: what its methods leave out \
     for every foundation alike, not because of this one. Open the structure to read it";

/// The ground nobody confirmed, as something not checked.
const NOT_CONFIRMED: &str = "the ground is not confirmed for this structure. What to do: look \
     whether it is the one under it, then confirm it in OHL-Design";

impl Counts {
    pub(super) fn words(&self) -> String {
        let mut out = vec![format!("{} structures", self.of)];
        for (n, what) in [
            (self.not_kept, "NOT KEPT"),
            (self.failed, "not to be calculated"),
            (self.over, "with a limit exceeded"),
            (self.open, "with something not checked"),
            (self.not_safe, "NOT ON THE SAFE SIDE, nothing else open"),
            (
                self.of_methods,
                "NOT ON THE SAFE SIDE by their methods alone",
            ),
            (self.calculated, "calculated, no design code"),
            (self.kept, "kept, nothing open"),
            (self.changed, "changed since their last run"),
            (self.not_run, "not run"),
            (self.not_ready, "that cannot be run"),
        ] {
            if n > 0 {
                out.push(format!("{n} {what}"));
            }
        }
        let head = out.remove(0);
        let confirmed = match self.not_confirmed {
            0 => String::new(),
            n => format!(". Ground not confirmed: {n}"),
        };
        format!("{head}: {}{confirmed}", out.join(", "))
    }
}

/// A result's outcome in a word or two.
fn came_to(k: &Kept) -> &'static str {
    match k.came_to {
        CameTo::Kept if k.not_safe > 0 => "kept, NOT ON THE SAFE SIDE",
        CameTo::Kept if k.of_methods > 0 => "kept, its methods NOT ON THE SAFE SIDE",
        CameTo::Kept => "kept",
        CameTo::NotKept => "NOT KEPT",
        CameTo::Open => "not judged, no pass",
        CameTo::Calculated => "calculated, no design code",
        CameTo::Failed => "not calculated",
    }
}

pub(super) fn used(k: &Kept) -> String {
    match (k.no_resistance, k.ratio) {
        (true, _) => "no resistance".into(),
        (_, Some(r)) => share(r, k.norm.is_some()),
        (_, None) => String::new(),
    }
}

/// What a result uses of what is allowed, 1: all of it; `of_code`: of a design
/// code, in per cent, else as the calculator's ratios.
fn share(r: f64, of_code: bool) -> String {
    match of_code {
        true => format!("{} %", ohl_document::limit::percent(r, 1)),
        false => ohl_document::limit::shown(r, Some(1.0), 2),
    }
}

/// The first of `n` things on hover, each in a line of its own.
fn few(first: &[String], n: usize) -> String {
    let mut out = first.join("\n\n");
    if n > first.len() {
        out += &format!(
            "\n\nand {} more: open the structure and run it",
            n - first.len()
        );
    }
    out
}

impl LineTable {
    pub(super) fn confirmed(&self, k: usize) -> bool {
        let f = self.line().and_then(|f| f.places[k].foundation.as_ref());
        f.is_some_and(|f| f.confirmed && f.ground.is_some())
    }

    /// The last result of structure `k`, where it counts.
    pub fn current(&self, k: usize) -> Option<&Kept> {
        let id = &self.line()?.places[k].structure;
        matches!(self.state(k), State::Current(_)).then(|| &self.kept[id])
    }

    /// What it leaves open, where it counts.
    fn leaves(&self, k: usize) -> Option<Leaves> {
        Some(leaves(self.current(k)?, self.confirmed(k)))
    }

    fn has(&self, k: usize) -> bool {
        let state = self.state(k);
        let current = self.current(k);
        match self.show {
            Show::All => true,
            Show::NotKept => matches!(
                state,
                State::Current(CameTo::NotKept) | State::Current(CameTo::Failed)
            ),
            Show::ToRun => !matches!(state, State::Current(_)),
            Show::Open => matches!(self.leaves(k), Some(Leaves::Keeps(..))),
            Show::NotSafe => matches!(
                self.leaves(k),
                Some(Leaves::NotSafe(_) | Leaves::OfMethods(_))
            ),
            Show::NotConfirmed => !self.confirmed(k),
            Show::NotReady => self.not_ready(k).is_some(),
            Show::Kept => {
                current.is_some_and(|c| c.came_to == CameTo::Kept)
                    && self.leaves(k) == Some(Leaves::Nothing)
            }
        }
    }

    pub(super) fn count(&self) -> Counts {
        let Some(f) = self.line() else {
            return Counts::default();
        };
        let mut c = Counts {
            of: f.places.len(),
            ..Counts::default()
        };
        for (k, p) in f.places.iter().enumerate() {
            c.not_confirmed += usize::from(!self.confirmed(k));
            let one = match self.state(k) {
                State::Current(CameTo::NotKept) => &mut c.not_kept,
                State::Current(CameTo::Failed) => &mut c.failed,
                State::Current(came) => match (self.leaves(k), came) {
                    (Some(Leaves::Keeps(1.., _)), _) => &mut c.over,
                    (Some(Leaves::Keeps(..)), _) | (_, CameTo::Open) => &mut c.open,
                    (Some(Leaves::NotSafe(_)), _) => &mut c.not_safe,
                    (Some(Leaves::OfMethods(_)), _) => &mut c.of_methods,
                    (_, CameTo::Kept) => &mut c.kept,
                    _ => &mut c.calculated,
                },
                _ if self.not_ready(k).is_some() => &mut c.not_ready,
                State::Changed(_) => &mut c.changed,
                State::NotRun => &mut c.not_run,
            };
            *one += 1;
            if let Some(kept) = self.current(k)
                && let Some(r) = (kept.no_resistance.then_some(f64::INFINITY)).or(kept.ratio)
                && c.largest.as_ref().is_none_or(|(l, ..)| r > *l)
            {
                c.largest = Some((r, p.structure.clone(), kept.part.clone()));
            }
        }
        c
    }

    /// The rows shown in their order, and the counts, made again when
    /// something changed.
    fn make_shown(&mut self) {
        let of = Some((
            self.changes,
            self.show,
            self.search.clone(),
            self.sort,
            match self.sort.0 {
                Some((Column::Ticked, _)) => self.ticked.len(),
                _ => 0,
            },
        ));
        if self.shown.of == of {
            return;
        }
        let Some(f) = self.line().cloned() else {
            self.shown = Shown {
                of,
                ..Shown::default()
            };
            return;
        };
        let wanted = self.search.trim().to_lowercase();
        let found = |k: usize| {
            let p = &f.places[k];
            let stands = p.foundation.as_ref();
            wanted.is_empty()
                || [Some(&p.structure), Some(&p.structure_type)]
                    .into_iter()
                    .chain([
                        stands.and_then(|s| s.foundation_type.as_ref()),
                        stands.and_then(|s| s.ground.as_ref()),
                        self.current(k).map(|c| &c.part),
                    ])
                    .flatten()
                    .any(|t| t.to_lowercase().contains(&wanted))
        };
        let mut rows: Vec<usize> = (0..f.places.len())
            .filter(|k| self.has(*k) && found(*k))
            .collect();
        if let Some((column, up)) = self.sort.0 {
            let keys: Vec<(f64, String)> =
                (0..f.places.len()).map(|k| self.key(k, column)).collect();
            rows.sort_by(|a, b| {
                let ((x, s), (y, t)) = (&keys[*a], &keys[*b]);
                let o = x
                    .total_cmp(y)
                    .then_with(|| ohl_core::text::natural_cmp(s, t));
                if up { o } else { o.reverse() }
            });
        }
        let counts = self.count();
        self.shown = Shown { of, rows, counts };
    }

    /// What structure `k` is sorted by in `column`.
    fn key(&self, k: usize, column: Column) -> (f64, String) {
        let f = self.line().expect("rows of a line");
        let p = &f.places[k];
        let stands = p.foundation.clone().unwrap_or_default();
        let current = self.current(k);
        let text = |t: String| (0.0, t);
        match column {
            Column::Ticked => {
                let on = self.ticked.contains(&p.structure);
                (f64::from(u8::from(!on)), String::new())
            }
            Column::Structure => text(p.structure.clone()),
            Column::Type => text(p.structure_type.clone()),
            Column::Foundation => text(stands.foundation_type.unwrap_or_default()),
            Column::Ground => text(stands.ground.unwrap_or_default()),
            Column::Confirmed => (f64::from(u8::from(self.confirmed(k))), String::new()),
            // (The worst first.)
            Column::Outcome => {
                let n = match (self.state(k), current) {
                    (State::Current(CameTo::NotKept), _) => 0,
                    (State::Current(CameTo::Failed), _) => 1,
                    (State::Current(CameTo::Open), _) => 2,
                    (State::Changed(_), _) => 6,
                    (State::NotRun, _) => 7,
                    (State::Current(came), _) => match (self.leaves(k), came) {
                        (Some(Leaves::Keeps(..)), _) => 3,
                        (Some(Leaves::NotSafe(_)), _) => 4,
                        (Some(Leaves::OfMethods(_)), _) => 5,
                        (_, CameTo::Calculated) => 8,
                        _ => 9,
                    },
                };
                (f64::from(n), String::new())
            }
            Column::Used => match current {
                Some(c) if c.no_resistance => (f64::INFINITY, String::new()),
                Some(c) => (c.ratio.unwrap_or(-1.0), String::new()),
                None => (-2.0, String::new()),
            },
            Column::Governs => text(current.map_or(String::new(), |c| c.part.clone())),
            Column::Open => (
                match self.leaves(k) {
                    None => -1.0,
                    Some(Leaves::Nothing) => 0.0,
                    Some(Leaves::OfMethods(n)) => n as f64,
                    Some(Leaves::NotSafe(n)) => 1e4 * n as f64,
                    Some(Leaves::Keeps(over, n)) => 1e12 * over as f64 + 1e8 * n as f64,
                },
                String::new(),
            ),
            Column::Date => {
                text((self.kept.get(&p.structure)).map_or(String::new(), |k| k.date.clone()))
            }
        }
    }

    /// The table, all of it.
    pub fn ui(&mut self, ui: &mut egui::Ui, times: &Times) -> Option<Wants> {
        self.make_shown();
        tool_window::intro(ui, INTRO, MORE, "line-table", || {
            crate::help::open_section(GUIDE)
        });
        match &self.file {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reading the structures of the line");
                });
                return None;
            }
            Some(Err(e)) => {
                error_label(ui, e.as_str());
                return None;
            }
            Some(Ok(_)) => {}
        }
        self.head_ui(ui);
        self.asked_ui(ui);
        self.pick_ui(ui);
        self.choose_ui(ui);
        let footer = 2.0 * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y) + 20.0;
        let height = (ui.available_height() - DETAIL - footer).max(120.0);
        let mut wants = self.rows_ui(ui, height);
        self.detail_ui(ui, &mut wants);
        self.run_ui(ui, times);
        self.report_ui(ui, times);
        wants
    }

    /// What it is of, and what counts for all rows.
    fn head_ui(&mut self, ui: &mut egui::Ui) {
        let Some(f) = self.line().cloned() else {
            return;
        };
        let warn = ui.visuals().warn_fg_color;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{}: {}", f.head.line, f.head.of))
                .on_hover_text(f.head.source.display().to_string());
            ui.weak(format!("as OHL-Design wrote it, {}", f.head.written))
                .on_hover_text(f.head.notes.join("\n"));
        });
        if let Some(why) = &self.older {
            ui.colored_label(
                warn,
                format!(
                    "The line changed since ({}): no result counts. Open the table from \
                     OHL-Design again",
                    why
                ),
            );
        }
        if let Some(e) = &self.kept_problem {
            error_label(
                ui,
                format!(
                    "The results kept are not taken: {e}. A run writes a new file; this one is \
                     put aside, not deleted"
                ),
            );
        }
        let c = &self.shown.counts;
        let colour = if c.not_kept + c.failed > 0 {
            ui.visuals().error_fg_color
        } else if c.kept == c.of && c.not_confirmed == 0 {
            ok_color(ui)
        } else {
            warn
        };
        ui.colored_label(colour, egui::RichText::new(c.words()).strong());
        if let Some((r, id, part)) = &c.largest {
            let r = match r.is_infinite() {
                true => "no resistance".to_owned(),
                false => share(*r, self.asked.norm.is_some()),
            };
            ui.label(format!("The most used: {id}, {r}, {part}"));
        }
    }

    /// 1: what every structure is asked.
    fn asked_ui(&mut self, ui: &mut egui::Ui) {
        let free = !self.running();
        ui.horizontal_wrapped(|ui| {
            tool_window::label(
                ui,
                "1 Design code",
                "Every structure run is checked by it. None: the foundations are calculated, and \
                 nothing judges them. A result by another one counts no more",
            );
            const NONE: &str = "None: calculate only";
            let name = |asked: &Option<String>| match asked {
                None => NONE.to_owned(),
                Some(a) => (self.norms.iter().find(|n| n.asked == *a))
                    .map_or(format!("{a} (not found)"), |n| n.title.clone()),
            };
            let mut norm = self.asked.norm.clone();
            ohl_ui::in_row::whole_enabled(ui, "norm", free, |ui| {
                egui::ComboBox::from_id_salt("line-norm")
                    .selected_text(name(&norm))
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut norm, None, NONE);
                        for n in &self.norms {
                            ui.selectable_value(&mut norm, Some(n.asked.clone()), &n.title);
                        }
                    });
            });
            self.asked.norm = norm;
            ui.add_enabled(
                free,
                egui::Checkbox::new(&mut self.asked.feet_give, "The feet give"),
            );
            tool_window::question(
                ui,
                "Every load case is solved on the foundation giving in its ground too, as with the \
                 same tick of the Foundation panel: a result can only get worse. Many times the \
                 time (see the estimate); on a slab, which gives as one body, about twice",
            );
            ui.add_enabled(
                free,
                egui::Checkbox::new(&mut self.asked.slope, "The slope as a whole"),
            );
            tool_window::question(
                ui,
                "The body of ground that slides first, with the foundation on it or right beside \
                 it, under every load case, as with the same tick of the Foundation panel; F, how many times stronger \
                 the ground is than it needs, stands beside the outcome. It takes seconds to \
                 minutes a structure (see the estimate), 10 min at most each",
            );
        });
        let problems = &self.norm_problems;
        notes::show(ui, "line-norm-problems", 90.0, problems, Tone::Warning);
    }

    /// 2: the filter and the ticks.
    fn pick_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            tool_window::label(
                ui,
                "2 Structures",
                "Filter and search choose what is shown; Run is for the ticked ones, shown or not",
            );
            egui::ComboBox::from_id_salt("line-show")
                .selected_text(self.show.name())
                .width(230.0)
                .show_ui(ui, |ui| {
                    for s in Show::ALL {
                        ui.selectable_value(&mut self.show, s, s.name());
                    }
                });
            let label = ui.label("Search");
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("structure, type, foundation, ground")
                    .desired_width(190.0),
            )
            .labelled_by(label.id);
            let n = self.line().map_or(0, |f| f.places.len());
            ui.weak(format!("{} of {n} shown", self.shown.rows.len()));
            ui.separator();
            let tick = |all: bool, t: &Self| -> Vec<String> {
                let f = t.line().expect("rows of a line");
                (t.shown.rows.iter())
                    .filter(|k| all || !matches!(t.state(**k), State::Current(_)))
                    .map(|k| f.places[*k].structure.clone())
                    .collect()
            };
            if ui
                .button("Tick those shown")
                .on_hover_text("Ticks every row shown, those out of sight too")
                .clicked()
            {
                let all = tick(true, self);
                self.ticked.extend(all);
            }
            if ui
                .button("Tick those to run")
                .on_hover_text("Of the rows shown, those not run yet or changed since")
                .clicked()
            {
                let some = tick(false, self);
                self.ticked.extend(some);
            }
            if ui
                .add_enabled(!self.ticked.is_empty(), egui::Button::new("Untick all"))
                .clicked()
            {
                self.ticked.clear();
            }
        });
    }

    fn header(&mut self, table: &mut rows::Table, ui: &mut egui::Ui) {
        table.header_cells(ui, |c| {
            for (column, head, tip) in COLUMNS {
                c.cell(|ui| {
                    let arrow = match self.sort.0 {
                        Some((s, true)) if s == column => " \u{23f6}",
                        Some((s, false)) if s == column => " \u{23f7}",
                        _ => "",
                    };
                    let text = egui::RichText::new(format!("{head}{arrow}")).strong();
                    let r = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
                    let tip =
                        format!("{tip}\n\nClick to sort by this column (again: the other way)");
                    if r.on_hover_text(tip).clicked() {
                        self.sort.0 = match self.sort.0 {
                            Some((s, true)) if s == column => Some((column, false)),
                            Some((s, false)) if s == column => None,
                            _ => Some((column, true)),
                        };
                    }
                });
            }
        });
    }

    /// The rows, those in view drawn.
    fn rows_ui(&mut self, ui: &mut egui::Ui, height: f32) -> Option<Wants> {
        let f = self.line()?.clone();
        let mut wants = None;
        let (mut tick, mut clicked) = (None, None);
        egui::ScrollArea::both()
            .id_salt("line-table")
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                let mut table =
                    rows::Table::new(ui, "line-table", COLUMNS.len()).resizable(ui, "line-table");
                self.header(&mut table, ui);
                let shown = &self.shown.rows;
                table.rows(ui, shown.len(), None, |c, i| {
                    let k = shown[i];
                    let p = &f.places[k];
                    if self.picked.as_ref() == Some(&p.structure) {
                        let fill = c.ui.visuals().selection.bg_fill.gamma_multiply(0.4);
                        c.ui.painter().rect_filled(c.ui.max_rect(), 2.0, fill);
                    }
                    let mut on = self.ticked.contains(&p.structure);
                    let r = c.cell(|ui| {
                        ui.checkbox(&mut on, "")
                            .on_hover_text(format!("Run {} too", p.structure))
                    });
                    if r.changed() {
                        tick = Some((p.structure.clone(), on));
                    }
                    for (text, colour, hover) in self.cells(k, c.ui) {
                        let mut t = egui::RichText::new(text);
                        if let Some(x) = colour {
                            t = t.color(x);
                        }
                        let r = c.cell(|ui| {
                            ui.add(egui::Label::new(t).sense(egui::Sense::click()))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                        });
                        let hover = match hover.is_empty() {
                            true => CLICK.to_owned(),
                            false => format!("{hover}\n\n{CLICK}"),
                        };
                        let r = r.on_hover_text(hover);
                        if r.double_clicked() {
                            wants = place_of(&f, p).map(Wants::Open);
                        }
                        if r.clicked() {
                            clicked = Some(p.structure.clone());
                        }
                    }
                });
            });
        if let Some((id, on)) = tick {
            if on {
                self.ticked.insert(id);
            } else {
                self.ticked.remove(&id);
            }
        }
        if clicked.is_some() {
            self.picked = clicked;
        }
        wants
    }

    /// The cells of row `k` after its tick: text, colour, words on hover.
    fn cells(&self, k: usize, ui: &egui::Ui) -> [(String, Option<egui::Color32>, String); 10] {
        let (warn, bad) = (ui.visuals().warn_fg_color, ui.visuals().error_fg_color);
        let f = self.line().expect("rows of a line");
        let (p, now) = (&f.places[k], &self.now[k]);
        let stands = p.foundation.clone().unwrap_or_default();
        let plain = |t: &str| (t.to_owned(), None, String::new());
        let file = |id: &Option<String>,
                    found: &Option<Result<std::path::PathBuf, String>>,
                    more: &str| match (id, found) {
            (None, _) => ("none".to_owned(), Some(warn), String::new()),
            (Some(id), Some(Err(e))) => (format!("{id}: no file"), Some(warn), e.clone()),
            (Some(id), found) => {
                let at = found.iter().flatten().next();
                let at = at.map_or(String::new(), |f| f.display().to_string());
                (format!("{id}{more}"), None, at)
            }
        };
        let away = match now.away.as_str() {
            "" => String::new(),
            // (Why the distance is not known: on the row clicked.)
            a if a.starts_with("not known") => ", distance not known".to_owned(),
            a => format!(", {a} away"),
        };
        let kept = self.kept.get(&p.structure);
        let current = self.current(k);
        let confirmed = match (self.confirmed(k), stands.ground.is_some()) {
            (true, _) => plain("yes"),
            (false, true) => ("NOT CONFIRMED".into(), Some(warn), String::new()),
            (false, false) => plain(""),
        };
        let outcome = match (self.state(k), current) {
            (State::Current(_), Some(c)) => (
                match c.slope_wrong() {
                    true => format!("{}; see the slope", came_to(c)),
                    false => came_to(c).to_owned(),
                },
                match c.came_to {
                    CameTo::NotKept | CameTo::Failed => Some(bad),
                    _ if c.slope_wrong() => Some(warn),
                    CameTo::Kept if self.leaves(k) == Some(Leaves::Nothing) => Some(ok_color(ui)),
                    CameTo::Calculated if self.leaves(k) == Some(Leaves::Nothing) => None,
                    _ => Some(notes::colour(ui, came_to(c))),
                },
                c.said(),
            ),
            (State::Changed(what), _) => {
                let what = what.join(", ");
                (
                    format!("changed since: {}", clipped(&what, 46)),
                    Some(warn),
                    format!("Another one than on the last run: {what}. Run it again"),
                )
            }
            _ => match &now.not_ready {
                Some(why) => (
                    format!("cannot be run: {}", clipped(why, 46)),
                    Some(warn),
                    why.clone(),
                ),
                None => plain("not run"),
            },
        };
        let governs = current.map_or(plain(""), |c| {
            let case = match c.case.is_empty() {
                true => String::new(),
                false => format!(", {}", c.case),
            };
            let all = format!("{}{case}", c.part);
            (clipped(&all, 70), None, all)
        });
        let open = match (self.leaves(k), current) {
            (Some(Leaves::Keeps(over, unchecked)), Some(c)) => {
                let (first, hover) = match c.settle.first() {
                    Some(_) => (c.first.as_str(), few(&c.settle, c.to_settle)),
                    None => ("the ground is not confirmed", NOT_CONFIRMED.to_owned()),
                };
                let n = match (over, unchecked) {
                    (0, n) => format!("{n} not checked"),
                    (n, 0) => format!("{n} over a limit"),
                    (n, m) => format!("{n} over a limit, {m} not checked"),
                };
                let text = format!("{n}: {}", clipped(first, 60));
                (text, Some(bad), hover)
            }
            (Some(Leaves::NotSafe(n)), Some(c)) => {
                let text = format!("{n} NOT ON THE SAFE SIDE");
                (text, Some(bad), few(&c.not_safe_first, n))
            }
            (Some(Leaves::OfMethods(n)), _) => (
                format!("{n} of its methods alone"),
                None,
                OF_METHODS.to_owned(),
            ),
            _ => plain(""),
        };
        [
            plain(&p.structure),
            plain(&p.structure_type),
            file(&stands.foundation_type, &now.foundation, ""),
            file(&stands.ground, &now.ground, &away),
            confirmed,
            outcome,
            open,
            (
                current.map_or(String::new(), used),
                current
                    .filter(|c| c.no_resistance || c.came_to == CameTo::NotKept)
                    .map(|_| bad),
                String::new(),
            ),
            governs,
            plain(kept.map_or("", |k| &k.date)),
        ]
    }

    /// The row clicked, in full.
    fn detail_ui(&mut self, ui: &mut egui::Ui, wants: &mut Option<Wants>) {
        ui.separator();
        let at = self.picked.as_deref().and_then(|id| self.line()?.find(id));
        let warn = ui.visuals().warn_fg_color;
        egui::ScrollArea::vertical()
            .id_salt("line-detail")
            .auto_shrink([false, false])
            .max_height(DETAIL - 16.0)
            .show(ui, |ui| {
                let Some((k, f)) = at.zip(self.line().cloned()) else {
                    ui.weak("Click a row for all that is said of it.");
                    return;
                };
                let p = &f.places[k];
                ui.horizontal(|ui| {
                    ui.strong(format!("{}, {}", p.structure, p.structure_type));
                    let place = place_of(&f, p);
                    let b = egui::Button::new("Open this structure");
                    if ui
                        .add_enabled(place.is_some(), b)
                        .on_hover_text(
                            "Its foundation and ground in the Foundation panel, in 3D and in the \
                             Section, with its loads",
                        )
                        .clicked()
                    {
                        *wants = place.map(Wants::Open);
                    }
                });
                if !self.now[k].away.is_empty() {
                    let away = &self.now[k].away;
                    let words = match away.starts_with("not known") {
                        true => format!("How far away the ground was taken is {away}"),
                        false => format!("The ground was taken {away} away"),
                    };
                    ui.label(format!(
                        "{words}; {}",
                        match self.confirmed(k) {
                            true => "confirmed for this structure",
                            false =>
                                "NOT CONFIRMED for this structure: in OHL-Design, in its window",
                        }
                    ));
                }
                if let Some(why) = self.not_ready(k) {
                    ui.colored_label(warn, format!("It cannot be run: {why}"));
                }
                let Some(c) = self.kept.get(&p.structure) else {
                    return;
                };
                let by = c.norm.as_deref().unwrap_or("no design code");
                let give = if c.feet_give {
                    ", on giving feet too"
                } else {
                    ""
                };
                if let State::Changed(what) = self.state(k) {
                    ui.colored_label(
                        warn,
                        format!(
                            "The run of {} ({by}{give}) counts no more. Another one since: {}",
                            c.date,
                            what.join(", ")
                        ),
                    );
                    return;
                }
                notes::label(
                    ui,
                    &format!("Run on {} by {by}{give}: {}", c.date, c.said()),
                );
                if !c.part.is_empty() {
                    ui.label(format!("Governs: {}, {} {}", c.part, used(c), c.case));
                }
                let (over, mut unchecked) = c.keeps();
                // (The limits exceeded weigh most: they are the first of them.)
                let (exceeded, first) = c.settle.split_at(over.min(c.settle.len()));
                let mut first = first.to_vec();
                if !self.confirmed(k) {
                    first.push(NOT_CONFIRMED.to_owned());
                    unchecked += 1;
                }
                if over + unchecked == 0 {
                    ui.label("Nothing is left open.");
                }
                for (title, n, first) in [
                    ("Limits exceeded", over, exceeded),
                    ("Not checked", unchecked, &first[..]),
                    ("NOT ON THE SAFE SIDE here", c.not_safe, &c.not_safe_first),
                ] {
                    if n == 0 {
                        continue;
                    }
                    let plain = ui.visuals().text_color();
                    let of_all = notes::red_or(ui, title, plain);
                    let colour = ui.visuals().error_fg_color;
                    let title = egui::RichText::new(format!("{title}: {n}")).strong();
                    ui.label(title.color(colour));
                    for t in first {
                        let colour = notes::red_or(ui, t, of_all);
                        ui.colored_label(colour, format!("\u{2022} {t}"));
                    }
                    if n > first.len() {
                        let more = n - first.len();
                        ui.weak(format!("and {more} more: open the structure"));
                    }
                }
                if c.of_methods > 0 {
                    notes::label(ui, &format!("{}: {OF_METHODS}", c.of_methods));
                }
            });
    }

    /// 3: Run with its estimate, or Stop with how far it is.
    fn run_ui(&mut self, ui: &mut egui::Ui, times: &Times) {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if let Some(r) = &self.running {
                let now = r.progress.now();
                let (share, slopes) = r.how_far();
                ui.add(
                    egui::ProgressBar::new(share as f32)
                        .desired_width(200.0)
                        .show_percentage(),
                );
                let left = match share > 0.0 {
                    true => {
                        let seconds = now.seconds * (1.0 - share) / share;
                        format!(", {} left", about_words(seconds))
                    }
                    false => String::new(),
                };
                ui.label(format!("{} of {} structures{left}", now.done, now.of));
                if !slopes.is_empty() {
                    ui.weak(slopes.join("; "));
                }
                let stopped = r.progress.stopped();
                let b = egui::Button::new(if stopped { "Stopping" } else { "Stop" });
                if ui
                    .add_enabled(!stopped, b)
                    .on_hover_text("What is done stays; the others stay as they were")
                    .clicked()
                {
                    self.stop();
                }
                return;
            }
            let (which, not) = self.to_run();
            // (A report being made is of the results as they are.)
            let looked = self.is_looked() && !self.report.is_going_on();
            let b = egui::Button::new(format!("3 Run ({})", which.len()));
            let run = ui
                .add_enabled(!which.is_empty() && looked, b)
                .on_hover_text(
                    "Works out the ticked structures. Their results are kept beside the line; one \
                     run again replaces its last one",
                )
                .on_disabled_hover_text(match looked {
                    true => "Tick structures that can be run first",
                    false => "The files are being looked at, or a report is being made",
                })
                .clicked();
            if !which.is_empty() && looked {
                let (seconds, bytes) = self.estimate(&which, times);
                let memory = match bytes > 0.0 {
                    true => format!(", up to {:.1} GB of memory", bytes / 1e9),
                    false => String::new(),
                };
                ui.weak(format!("{}{memory}", about_words(seconds)));
            }
            if not > 0 {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("{not} ticked cannot be run"),
                )
                .on_hover_text("Their rows say why");
            }
            if let Some((text, error)) = &self.status {
                if *error {
                    error_label(ui, text.as_str());
                } else {
                    message(ui, egui::RichText::new(text).weak(), None);
                }
            }
            if run {
                self.run(&which, times, ui.ctx());
            }
        });
    }

    /// The structures of the rows shown, in their order.
    #[cfg(test)]
    pub fn shown_ids(&mut self) -> Vec<String> {
        self.make_shown();
        let f = self.line().unwrap();
        (self.shown.rows.iter())
            .map(|k| f.places[*k].structure.clone())
            .collect()
    }

    /// The head line.
    #[cfg(test)]
    pub fn counted(&mut self) -> String {
        self.make_shown();
        self.shown.counts.words()
    }
}

/// What a click on a row does.
const CLICK: &str = "Click: all that is said of it, below. Double-click: opens it";

#[cfg(test)]
mod tests {
    use super::super::kept::Prints;
    use super::*;

    #[test]
    fn what_weighs_most_is_said_and_nothing_becomes_a_pass() {
        let kept = |to_settle, not_safe, of_methods| -> Kept {
            serde_json::from_value(serde_json::json!({
                "date": "", "program": "", "came_to": "kept", "words": "", "of": Prints::default(),
                "to_settle": to_settle, "not_safe": not_safe, "of_methods": of_methods,
            }))
            .unwrap()
        };
        for (k, confirmed, says) in [
            (kept(0, 0, 0), true, Leaves::Nothing),
            (kept(0, 0, 5), true, Leaves::OfMethods(5)),
            (kept(0, 2, 5), true, Leaves::NotSafe(2)),
            (kept(3, 2, 5), true, Leaves::Keeps(0, 3)),
            // A ground nobody confirmed is one more, whatever came out.
            (kept(0, 0, 0), false, Leaves::Keeps(0, 1)),
            (kept(3, 2, 5), false, Leaves::Keeps(0, 4)),
        ] {
            assert_eq!(leaves(&k, confirmed), says);
            assert_eq!(k.came_to, CameTo::Kept);
        }
        // A load above what holds it is a limit exceeded: never counted among
        // what is not checked.
        let mut k = kept(3, 2, 5);
        k.open.gaps = ["above", "clause", "missing"]
            .map(|lack| {
                let p = serde_json::json!({"text": lack, "lack": lack, "key": ""});
                serde_json::from_value(p).unwrap()
            })
            .to_vec();
        assert_eq!(leaves(&k, true), Leaves::Keeps(1, 2));
        assert_eq!(leaves(&k, false), Leaves::Keeps(1, 3));
    }

    #[test]
    fn the_first_few_and_how_many_more() {
        let first = ["a".to_owned(), "b".to_owned()];
        assert_eq!(few(&first, 2), "a\n\nb");
        assert!(few(&first, 5).ends_with("b\n\nand 3 more: open the structure and run it"));
    }

    #[test]
    fn a_result_just_over_never_reads_as_all_of_it() {
        let of = |r| [true, false].map(|code| share(r, code));
        assert_eq!(of(0.9999), ["100.0 %", "1.00"]);
        assert_eq!(of(1.0), ["100.0 %", "1.00"]);
        assert_eq!(of(1.0002), ["100.02 %", "1.0002"]);
    }
}
