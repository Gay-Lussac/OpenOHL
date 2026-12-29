// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What a check's run covers while only some routes are worked on**
//! (Versions › Working on…; decided 2026-12-17: "picking a line to work on
//! limits modifications to this line but also then the computations so
//! that it stays fast overall").
//!
//! - A scope nothing was ticked in covers the routes worked on; what the
//!   user ticks on other routes is run too; **Whole line** covers every
//!   route ([`crate::check_ui::Scope::keeps_on`]).
//! - The wires of other routes a result can depend on are solved too and
//!   read as **targets** ([`Reads`]): a distance between a wire checked
//!   and one of them is in the result, one between two of them is not.
//! - Only the sections checked and read are solved, on the part of the
//!   line their solution reads ([`crate::worked_part::WorkedPart`]): the
//!   same numbers, bit for bit, as on the whole line (tested per check).
//! - The result says first what it covers and what not
//!   ([`RunOn::notes`], [`covered`]), so that nobody takes it for the
//!   whole line.
//!
//! With every route worked on (or no choice) nothing here acts: the whole
//! line is solved and the check is as it was.
//!
//! Method and proofs: docs/theory/scoped-checks.md, "Checks run on the
//! routes worked on".

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use eframe::egui;
use ohl_line::index::{LineIndex, Of};
use ohl_line::solve::SectionShape;
use ohl_line::{Line, Section};

use crate::check_ui::Scope;
use crate::model::{Model, Solved};
use crate::worked_part::WorkedPart;

/// What a check reads besides the sections it checks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reads {
    /// Nothing: each section on its own (tensions, vegetation, ratings…).
    Own,
    /// The sections and jumpers held at the structures of those checked:
    /// the check compares wires hanging at, or between, the same
    /// structures.
    Structures,
    /// Those, and every wire that can come within this distance, m, of one
    /// checked — the largest distance the check looks at.
    Within(f64),
}

/// What a run covers (none of it acts with every route worked on).
#[derive(Debug, Clone, Default)]
pub struct RunOn {
    /// The sections checked; none: every one.
    checked: Option<Arc<BTreeSet<String>>>,
    /// The jumpers checked; none: every one.
    jumpers: Option<Arc<BTreeSet<String>>>,
    /// The structures the sections checked hang at; none: every one.
    at: Option<Arc<BTreeSet<String>>>,
    /// The part solved; none: the whole line.
    part: Option<Arc<WorkedPart>>,
    /// The result says what it covers (only some routes are worked on and
    /// not the whole line is run).
    said: Option<Said>,
    /// The sections read whose circuit is not ticked: compared with
    /// nothing.
    left_out: BTreeSet<String>,
    /// The bounds the other routes' sections were picked by
    /// ([`Reads::Within`]), by section.
    bounds: BTreeMap<String, Vec<ohl_scope::SpanChord>>,
}

/// What [`RunOn::notes`] says.
#[derive(Debug, Clone)]
struct Said {
    covers: String,
    read: String,
}

impl RunOn {
    /// What a run of a check with `scope` covers on `model`, reading
    /// `reads`.
    ///
    /// Expected cost: a pass over the line, and a copy of the part solved
    /// (none of it with every route worked on).
    pub fn of(model: &Model, scope: &Scope, reads: Reads) -> Self {
        let keeps = scope.keeps_on(model);
        let Some(checked) = keeps.filter(|_| model.working_on().is_some()) else {
            // Nothing chosen to work on, or the whole line: as ticked.
            return Self {
                checked: scope.keeps_on(model).map(Arc::new),
                ..Self::default()
            };
        };
        let line = &model.line;
        let index = model.line_index();
        let index: &LineIndex = &index;
        let structures_of = |ids: &BTreeSet<String>| -> BTreeSet<String> {
            ids.iter()
                .filter_map(|id| index.section(line, id))
                .flat_map(|s| s.points.iter().map(|p| p.structure.clone()))
                .collect()
        };
        let at = structures_of(&checked);
        let jumpers_at = |at: &BTreeSet<String>| -> BTreeSet<String> {
            at.iter()
                .flat_map(|t| index.referrers_of(Of::Structure, t, Of::Jumper).cloned())
                .collect()
        };
        // The jumpers checked: those ending at a section checked, and of
        // whole routes every one of theirs.
        let ends_at = |end: &ohl_line::JumperEnd| -> bool {
            match end {
                ohl_line::JumperEnd::Wire(p) => index
                    .at_point(&p.structure, p.set, Of::Section)
                    .any(|s| checked.contains(s)),
                ohl_line::JumperEnd::Tap { tap } => index
                    .tap_section(line, tap, 0)
                    .is_some_and(|s| checked.contains(&s.id)),
            }
        };
        let around = jumpers_at(&at);
        let mut jumpers: BTreeSet<String> = around
            .iter()
            .filter(|id| {
                index
                    .jumper(line, id)
                    .is_some_and(|j| ends_at(&j.from) || ends_at(&j.to))
            })
            .cloned()
            .collect();
        if scope.circuits.is_none()
            && scope.narrowed(model).is_some()
            && let Some(s) = model.scope_kept()
        {
            jumpers.extend(s.jumpers.iter().cloned());
        }
        // What is solved: the sections checked with the jumpers checked,
        // and what the check reads.
        let mut sections = checked.clone();
        let mut needed = jumpers.clone();
        let mut bounds = BTreeMap::new();
        if reads != Reads::Own {
            sections.extend(
                at.iter()
                    .flat_map(|t| index.referrers_of(Of::Structure, t, Of::Section).cloned()),
            );
            needed.extend(around);
        }
        if let Reads::Within(reach) = reads {
            let near = Near::of(
                line,
                &|s: &Section| checked.contains(&s.id),
                &|s: &Section| !checked.contains(&s.id),
            );
            // (The wires' axes; a bundle's subconductors beside them.)
            let (found, b) = near.within(reach + 2.0 * ohl_scope::bound::BUNDLE_ALLOWANCE);
            sections.extend(found);
            bounds = b;
        }
        let left_out: BTreeSet<String> = match &scope.circuits {
            Some(c) => sections
                .difference(&checked)
                .filter(|id| {
                    index
                        .section(line, id)
                        .is_some_and(|s| !c.contains(&s.circuit_name))
                })
                .cloned()
                .collect(),
            None => BTreeSet::new(),
        };
        let others: BTreeSet<&String> = sections
            .difference(&checked)
            .filter(|id| !left_out.contains(*id))
            .collect();
        let wanted = crate::model::Scope {
            structures: BTreeSet::new(),
            sections: sections.clone(),
            jumpers: needed,
        };
        // The part the display solves when it answers for all of it (its
        // drawn cases are then taken as they are), else one of its own.
        let shown = model.worked_part().filter(|p| {
            p.sections.is_superset(&wanted.sections) && p.jumpers.is_superset(&wanted.jumpers)
        });
        let part = match shown {
            Some(p) => Some(p),
            None => model.part_for(index, &wanted).map(Arc::new),
        }
        .and_then(|p| with_potentials(model, index, p, wanted));
        Self {
            said: Some(Said {
                covers: covers_words(model, scope, &checked),
                read: read_words(model, reads, &others),
            }),
            checked: Some(Arc::new(checked)),
            at: Some(Arc::new(at)),
            jumpers: Some(Arc::new(jumpers)),
            part,
            left_out,
            bounds,
        }
    }

    /// A weather case of the model solved already for the display as this
    /// run solves it, sections and jumpers: to take instead of solving it
    /// again.
    pub fn solved<'a>(&self, case: &'a Solved) -> Option<&'a Solved> {
        case.drawn_for(self.part.as_deref()).then_some(case)
    }

    /// The same run at calculation level `level`: with the structures
    /// flexible the whole line is solved, for each structure's move moves
    /// every wire at it, and so the next structure (said in the notes).
    pub fn flexible(mut self, level: ohl_line::solve::flexible::CalculationLevel) -> Self {
        if level.flexible()
            && self.part.take().is_some()
            && let Some(s) = &mut self.said
        {
            s.covers.push_str(&format!(
                " The whole line is solved for it: at calculation level {} a structure's move \
                 moves every wire held there.",
                level.number()
            ));
        }
        self
    }

    /// The line the run solves: the part, else `line` (the model's).
    pub fn line<'a>(&'a self, line: &'a Line) -> &'a Line {
        self.part.as_ref().map_or(line, |p| &p.line)
    }

    /// The part solved (none: the whole line).
    #[cfg(test)]
    pub fn part(&self) -> Option<&Arc<WorkedPart>> {
        self.part.as_ref()
    }

    /// The sections checked; none: every one.
    pub fn checked(&self) -> Option<&BTreeSet<String>> {
        self.checked.as_deref()
    }

    /// Whether jumper `id` is checked.
    pub fn checks_jumper(&self, id: &str) -> bool {
        self.jumpers.as_ref().is_none_or(|j| j.contains(id))
    }

    /// Whether a section checked hangs at structure `id`.
    pub fn checks_at(&self, id: &str) -> bool {
        self.at.as_ref().is_none_or(|a| a.contains(id))
    }

    /// Whether section `id` is checked (else a target only).
    pub fn checks(&self, id: &str) -> bool {
        self.checked.as_ref().is_none_or(|c| c.contains(id))
    }

    /// Whether the other routes' wires are read as targets in this run:
    /// only some routes are worked on and it does not cover the whole line
    /// (without that, a scope ticked compares what is ticked alone, as
    /// before).
    pub fn reads_targets(&self) -> bool {
        self.said.is_some()
    }

    /// The sections read as targets, which the check compares with those
    /// checked as the whole line's run does; none: a run without
    /// ([`RunOn::reads_targets`]).
    pub fn targets(&self, line: &Line) -> Option<BTreeSet<String>> {
        self.reads_targets().then(|| {
            let ids = self.line(line).sections.iter().map(|s| &s.id);
            ids.filter(|id| self.exact(id) && !self.checks(id) && self.takes(id))
                .cloned()
                .collect()
        })
    }

    /// Whether section `id` is compared at all: checked, or a target.
    pub fn takes(&self, id: &str) -> bool {
        if self.reads_targets() {
            !self.left_out.contains(id)
        } else {
            self.checks(id)
        }
    }

    /// The sections of `line` (the one solved) the check looks at, checked or
    /// targets, for the notes on the wires' solve; none: every one.
    pub fn looks_at(&self, line: &Line) -> Option<BTreeSet<String>> {
        (self.part.is_some() || self.checked.is_some()).then(|| {
            let ids = line.sections.iter().map(|s| &s.id);
            ids.filter(|id| self.exact(id) && self.takes(id))
                .cloned()
                .collect()
        })
    }

    /// Whether section `id`'s solution on the line solved is the whole
    /// line's.
    pub fn exact(&self, id: &str) -> bool {
        self.part.as_ref().is_none_or(|p| p.sections.contains(id))
    }

    /// The result's first notes: what it covers and what not, what was
    /// read of the other routes; none with every route worked on.
    pub fn notes(&self) -> Vec<String> {
        self.said
            .iter()
            .flat_map(|s| [s.covers.clone(), s.read.clone()])
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Of `notes` of a solve of `line` (the one solved), without those on
    /// sections solved there only because others read them: not the whole
    /// line's.
    pub fn exact_notes(&self, line: &Line, notes: &mut Vec<String>) {
        if self.part.is_none() {
            return;
        }
        let away: Vec<String> = line
            .sections
            .iter()
            .filter(|s| !self.exact(&s.id))
            .map(|s| format!("section {} not solved", s.id))
            .chain(
                line.jumpers
                    .iter()
                    .filter(|j| !self.exact_jumper(&j.id))
                    .map(|j| format!("jumper {} not solved", j.id)),
            )
            .collect();
        notes.retain(|n| !(n.contains(" not solved") && away.iter().any(|a| n.contains(a))));
    }

    /// Whether jumper `id`'s solution on the line solved is the whole
    /// line's.
    fn exact_jumper(&self, id: &str) -> bool {
        self.part.as_ref().is_none_or(|p| p.jumpers.contains(id))
    }

    /// `line` (the one solved) with the sections checked alone: what the
    /// points along their spans are read by.
    pub fn along(&self, line: &Line) -> Line {
        let mut out = line.clone();
        if self.part.is_some() {
            out.sections.retain(|s| self.checks(&s.id));
        }
        out
    }

    /// `line` (the one solved) with the sections checked alone, also with
    /// every route worked on: what a check of each section by itself reads
    /// the points along ([`RunOn::along`]: then the whole line's).
    pub fn along_checked(&self, line: &Line) -> Line {
        let mut out = line.clone();
        out.sections.retain(|s| self.checks(&s.id));
        out
    }

    /// The first wire outside the bound its section was picked by, in
    /// words ([`outside_bound`]).
    pub fn outside<'a>(
        &self,
        wires: impl IntoIterator<Item = &'a ohl_clearance::Wire>,
    ) -> Option<String> {
        outside_bound(wires, &self.bounds)
    }

    /// The failures of `solved` that are the whole line's: of sections and
    /// jumpers solved with everything they read.
    pub fn failed(&self, solved: &Solved) -> Vec<String> {
        let Some(p) = &self.part else {
            return solved.failed.clone();
        };
        // "id: why", an id may hold ": " itself.
        let ours = |f: &str| {
            f.match_indices(": ")
                .any(|(k, _)| p.sections.contains(&f[..k]) || p.jumpers.contains(&f[..k]))
        };
        solved.failed.iter().filter(|f| ours(f)).cloned().collect()
    }

    /// Only the shapes that are the whole line's, those of sections read
    /// as targets among them.
    pub fn keep_exact(&self, shapes: &mut Vec<SectionShape>) {
        shapes.retain(|s| self.exact(&s.section));
    }

    /// Of `solved`, made on the line this run solves, what is the whole
    /// line's.
    pub fn exact_only(&self, mut solved: Solved) -> Solved {
        if let Some(p) = &self.part {
            solved.failed = self.failed(&solved);
            solved.shapes.retain(|s| p.sections.contains(&s.section));
            solved.jumpers.retain(|j| p.jumpers.contains(&j.jumper));
        }
        solved
    }

    /// The strings the sections checked hang on in `shapes`: (structure,
    /// the string's label). A string two sections share is one of them.
    pub fn strings(&self, line: &Line, shapes: &[SectionShape]) -> HashSet<(String, String)> {
        let by_id: HashMap<&str, &Section> =
            line.sections.iter().map(|s| (s.id.as_str(), s)).collect();
        let mut out = HashSet::new();
        for shape in shapes.iter().filter(|s| self.checks(&s.section)) {
            let Some(section) = by_id.get(shape.section.as_str()) else {
                continue;
            };
            for (p, strings) in section.points.iter().zip(&shape.strings) {
                out.extend(
                    strings
                        .iter()
                        .map(|s| (p.structure.clone(), s.label.clone())),
                );
            }
        }
        out
    }

    /// Only the strings of `shape` (a section of `line`) a section checked
    /// hangs on, `held` ([`RunOn::strings`]): of a target the strings it
    /// shares.
    pub fn keep_strings(
        &self,
        line: &Line,
        shape: &mut SectionShape,
        held: &HashSet<(String, String)>,
    ) {
        if self.checks(&shape.section) {
            return;
        }
        let Some(section) = line.sections.iter().find(|s| s.id == shape.section) else {
            return;
        };
        for (p, strings) in section.points.iter().zip(&mut shape.strings) {
            strings.retain(|s| held.contains(&(p.structure.clone(), s.label.clone())));
        }
    }

    /// Whether fixed post `p` of `line` is checked: a section checked is
    /// held at its top (with jumpers alone there: one hangs at its
    /// structure).
    pub fn checks_post(&self, line: &Line, p: &ohl_line::post::PostLoad) -> bool {
        if !self.checks_at(&p.structure) {
            return false;
        }
        if p.section.is_none() || self.checked.is_none() {
            return true;
        }
        let Some(structure) = line.structure(&p.structure) else {
            return false;
        };
        let Some(post) = structure.string(&p.label) else {
            return false;
        };
        line.sections
            .iter()
            .filter(|s| self.checks(&s.id))
            .flat_map(|s| &s.points)
            .any(|x| {
                x.structure == p.structure
                    && structure
                        .wire_at_set(x.set)
                        .is_some_and(|w| w.label == post.wire)
            })
    }

    /// Takes out of `notes` what the strings check says of hinged posts
    /// holding nothing at structures no section checked hangs at: on the
    /// part solved, what they hold may not be there.
    pub fn drop_free_posts(&self, line: &Line, notes: &mut Vec<String>) {
        if self.at.is_none() || !self.reads_targets() {
            return;
        }
        let away: HashSet<String> = ohl_line::post::free_hinged_posts(line)
            .into_iter()
            .filter(|(s, _)| !self.checks_at(s))
            .map(|(s, p)| ohl_clearance::strings::free_post_note(&s, &p))
            .collect();
        notes.retain(|n| !away.contains(n));
    }

    /// `results` of the sections of `line` (the one solved, in its order):
    /// the shapes that are the whole line's, and the sections of them not
    /// solved, with why.
    pub fn exact_of<'l, E>(
        &self,
        line: &'l Line,
        results: Vec<Result<SectionShape, E>>,
    ) -> (Vec<SectionShape>, Vec<(&'l str, E)>) {
        let mut shapes = Vec::with_capacity(results.len());
        let mut failed = Vec::new();
        for (section, r) in line.sections.iter().zip(results) {
            if !self.exact(&section.id) {
                continue;
            }
            match r {
                Ok(s) => shapes.push(s),
                Err(e) => failed.push((section.id.as_str(), e)),
            }
        }
        (shapes, failed)
    }
}

/// `part` when its exact sections' systems and phases are the whole
/// line's, else one that also holds the sections giving them: a section
/// may take its system from another one of its conductor path
/// ([`Line::section_phases`]), which a part need not hold — its wire would
/// be read as earthed there, with a smaller distance required. None (the
/// whole line solved) where that does not do it.
fn with_potentials(
    model: &Model,
    index: &LineIndex,
    part: Arc<WorkedPart>,
    mut wanted: crate::model::Scope,
) -> Option<Arc<WorkedPart>> {
    let facts = model.panel_facts();
    let whole = facts.phases(&model.line);
    let other = |p: &WorkedPart| -> Option<BTreeSet<String>> {
        let own = p.line.section_phases().ok()?;
        Some(
            p.sections
                .iter()
                .filter(|id| own.get(*id).copied().flatten() != whole.get(*id).copied().flatten())
                .cloned()
                .collect(),
        )
    };
    let missing = other(&part)?;
    if missing.is_empty() {
        return Some(part);
    }
    for path in ohl_line::electrical::conductor_paths(&model.line) {
        if path.iter().any(|id| missing.contains(id)) {
            wanted.sections.extend(path);
        }
    }
    let part = model.part_for(index, &wanted)?;
    other(&part)?.is_empty().then(|| Arc::new(part))
}

/// What every result kept to routes says first starts with this.
pub const KEPT_TO: &str = "Kept to ";

/// `routes` in words, the first ones by name.
fn routes_list(routes: &[String]) -> String {
    const MOST: usize = 6;
    let mut out = routes
        .iter()
        .take(MOST)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if routes.len() > MOST {
        out.push_str(&format!(" and {} more", routes.len() - MOST));
    }
    format!(
        "{} {out}",
        if routes.len() == 1 { "route" } else { "routes" }
    )
}

/// Which routes a run of the sections `checked` covers, and how many not.
fn covers_words(model: &Model, scope: &Scope, checked: &BTreeSet<String>) -> String {
    let thousands = crate::object_list::thousands;
    let total = model.line.routes.len();
    let n = format!(
        "{} of {} sections checked",
        thousands(checked.len()),
        thousands(model.line.sections.len())
    );
    let rest = |others: usize| match others {
        0 => "this is not the whole line".to_owned(),
        1 => "1 other route not checked".to_owned(),
        k => format!("{} other routes not checked", thousands(k)),
    };
    let on: Vec<String> = model.working_on().into_iter().flatten().cloned().collect();
    if scope.narrowed(model).is_some() {
        let circuits = match &scope.circuits {
            Some(c) => format!(
                " (the {} ticked)",
                crate::check_ui::count(c.len(), "circuit")
            ),
            None => String::new(),
        };
        return format!(
            "{KEPT_TO}{}{circuits}: {n}; {}.",
            routes_list(&on),
            rest(total.saturating_sub(on.len()))
        );
    }
    // Ticked: the routes whole, those in part.
    let of = model.routes_of();
    let mut all: HashMap<&str, [usize; 2]> = HashMap::new();
    for (id, rs) in &of.sections {
        let taken = usize::from(checked.contains(id));
        for r in rs {
            let k = all.entry(r.as_str()).or_default();
            k[0] += taken;
            k[1] += 1;
        }
    }
    let with = |f: &dyn Fn([usize; 2]) -> bool| -> Vec<String> {
        model
            .line
            .routes
            .iter()
            .filter(|r| all.get(r.id.as_str()).is_some_and(|k| f(*k)))
            .map(|r| r.id.clone())
            .collect()
    };
    let whole = with(&|k| k[0] == k[1] && k[0] > 0);
    let part = with(&|k| k[0] > 0 && k[0] < k[1]);
    let mut words = Vec::new();
    if !whole.is_empty() {
        words.push(routes_list(&whole));
    }
    if !part.is_empty() {
        words.push(format!("a part of {}", routes_list(&part)));
    }
    format!(
        "{KEPT_TO}what is ticked, {}: {n}; {}.",
        words.join(" and "),
        rest(total.saturating_sub(whole.len() + part.len()))
    )
}

/// What [`RunOn::notes`] says a run with `scope` covers, of a check that
/// reads no other section ([`Reads::Own`]), without preparing the run.
pub fn covers(model: &Model, scope: &Scope) -> Vec<String> {
    let checked = scope.keeps_on(model);
    checked
        .filter(|_| model.working_on().is_some())
        .map(|c| covers_words(model, scope, &c))
        .into_iter()
        .collect()
}

/// What was read of the other sections.
fn read_words(model: &Model, reads: Reads, others: &BTreeSet<&String>) -> String {
    let within = match reads {
        Reads::Own => return String::new(),
        Reads::Structures => "held at the same structures".to_owned(),
        Reads::Within(d) => format!(
            "held at the same structures or able to come within {d:.1} m of a wire checked (the \
             largest distance this check looks at, between the widest swing and sag each wire \
             can take)"
        ),
    };
    if others.is_empty() {
        return format!("No wire of another route is {within}: none read.");
    }
    let of = model.routes_of();
    let routes: BTreeSet<String> = others
        .iter()
        .flat_map(|s| of.sections.get(*s).into_iter().flatten().cloned())
        .collect();
    let routes: Vec<String> = routes.into_iter().collect();
    format!(
        "Read as targets, {within}: {} of {}; what is found between two of them is not listed.",
        crate::check_ui::count(others.len(), "section"),
        if routes.is_empty() {
            "no route".to_owned()
        } else {
            routes_list(&routes)
        }
    )
}

/// What a result kept to routes covers, from its notes (none: the whole
/// line, or no choice of routes).
pub fn covered(notes: &[String]) -> Option<&str> {
    notes
        .iter()
        .find(|n| n.starts_with(KEPT_TO))
        .map(String::as_str)
}

/// What a saved run's summary says after it: " — kept to route A…".
pub fn after_summary(notes: &[String]) -> String {
    covered(notes).map_or(String::new(), |w| {
        format!(" — k{}", w.trim_start_matches('K').trim_end_matches('.'))
    })
}

/// What a result covers, over its table: never folded.
pub fn line_over_results(ui: &mut egui::Ui, notes: &[String]) {
    if let Some(w) = covered(notes) {
        ui.label(egui::RichText::new(w).strong()).on_hover_text(
            "Versions › Working on…: a check nothing is ticked in covers the routes worked on. \
             Tick Whole line in its scope (2 Scope) to run it on every route.",
        );
    }
}

/// A cell of the grid the other routes' sections are looked up in, m.
const CHORD_CELL: f64 = 500.0;

/// The sections that can come near those checked, by the bounds of their
/// spans before they are solved ([`ohl_scope::bound`]: a wire within its
/// margin of its chord, however it swings and sags).
pub struct Near {
    grid: ohl_scope::bound::SegmentGrid,
    /// The largest margin of a checked span.
    margin: f64,
    /// The highest a wire of any of them can be, m.
    pub top: f64,
    checked: BTreeMap<String, Vec<ohl_scope::SpanChord>>,
    others: Vec<(String, Vec<ohl_scope::SpanChord>)>,
}

impl Near {
    /// Those of `line`: the sections `checked`, and the `others` looked
    /// for.
    pub fn of(
        line: &Line,
        checked: &dyn Fn(&Section) -> bool,
        others: &dyn Fn(&Section) -> bool,
    ) -> Self {
        let by_id: HashMap<&str, &ohl_line::Structure> =
            line.structures.iter().map(|s| (s.id.as_str(), s)).collect();
        let chords = |s: &Section| ohl_scope::bound::chords_of(s, |id| by_id.get(id).copied());
        let mut out = Self {
            grid: ohl_scope::bound::SegmentGrid::new(CHORD_CELL),
            margin: 0.0,
            top: 0.0,
            checked: BTreeMap::new(),
            others: Vec::new(),
        };
        for s in line.sections.iter().filter(|s| checked(s)) {
            let cs = chords(s);
            for c in &cs {
                out.grid.add(c.a, c.b);
                out.margin = out.margin.max(c.margin);
                out.top = out.top.max(c.top);
            }
            out.checked.insert(s.id.clone(), cs);
        }
        for s in line.sections.iter().filter(|s| others(s)) {
            let cs = chords(s);
            out.top = cs.iter().map(|c| c.top).fold(out.top, f64::max);
            out.others.push((s.id.clone(), cs));
        }
        out
    }

    /// The others with a wire that can come within `reach`, m, of one
    /// checked; and the bounds of the sections checked and found.
    pub fn within(
        mut self,
        reach: f64,
    ) -> (
        BTreeSet<String>,
        BTreeMap<String, Vec<ohl_scope::SpanChord>>,
    ) {
        let mut found = BTreeSet::new();
        for (id, cs) in self.others {
            // Any point of either wire lies within its margin of its chord.
            if cs.iter().any(|c| {
                self.grid
                    .nearest(c.a, c.b, reach + c.margin + self.margin)
                    .is_some()
            }) {
                found.insert(id.clone());
                self.checked.insert(id, cs);
            }
        }
        (found, self.checked)
    }
}

/// The first wire of `wires` outside its span's bound (`bounds`), in
/// words: the candidates were picked by those bounds, so a wire farther
/// away may have been left out (NOT ON THE SAFE SIDE, said).
pub fn outside_bound<'a>(
    wires: impl IntoIterator<Item = &'a ohl_clearance::Wire>,
    bounds: &BTreeMap<String, Vec<ohl_scope::SpanChord>>,
) -> Option<String> {
    wires.into_iter().find_map(|w| {
        let c = bounds.get(&w.section)?.iter().find(|c| c.span == w.span)?;
        (!c.holds(&w.points)).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: section {} span {}: its wire lies outside its assumed \
                 bound (a wire at most {} times its ends' distance), by which the other routes' \
                 sections were picked as targets — a wire of another route farther away may have \
                 been left out, so a distance can be smaller than shown. What makes it safe: \
                 every route ticked (Versions › Working on… › All), the whole line checked.",
                w.section,
                w.span + 1,
                ohl_scope::bound::WIRE_LENGTH_FACTOR
            )
        })
    })
}
