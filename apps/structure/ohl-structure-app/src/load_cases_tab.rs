// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Load cases and Load table panels: the load cases of the structure
//! (`[[load_case]]`), each change one edit of the file, and the load
//! table — first the line's forces at the attachment points (a placed
//! structure: every case the line transmits, as the line computed them),
//! then the recipes evaluated — with values typed over it kept as
//! overrides. The line's cases can be stored in the structure file as
//! cases of given values (the file then needs no line). Recipes are
//! imported and exported as `.ohlslc` or CSV, the table as CSV. The loads
//! of the case shown are drawn as arrows in the view. A status block at
//! the top of the panels (and of Line values) says what the line gave, or
//! why not, and which cases are incomplete (a section or jumper at the
//! structure not solved there: those cases' rows say "incomplete: S12 not
//! solved").
//!
//! Overrides live in the session and are kept beside the structure file
//! as `<stem>.loads.csv` (the table's CSV, typed rows only) when it is
//! saved, and read back when it is opened; for a placed structure (started
//! from the line application with `--structure`) as
//! `<stem>.<structure>.loads.csv`, which the line application keeps in
//! the project with that placed structure.
//!
//! Surface loads take the members' areas from the section library
//! (`--sections`, else `Sections/` beside the file).
//!
//! **The line's cases**: since 2026-11-15 the line sends the placed
//! structure's library cases only (decided: Loads for structures is gone),
//! each rebuilt here as a load case with the member wind
//! ([`library_cases`]). An **older line-values file** may still hold line
//! cases of its own (unfactored weather cases, or cases from before the
//! library cases were rebuilt): they run as before, their wind on the
//! structure body as pressure × factor on every member's area as surface
//! rows of the case ([`line_wind_recipes`]) — no drag coefficient and no
//! shielding, NOT ON THE SAFE SIDE for a lattice body; said in the status
//! block, with Open in OHL-Structure… again to get the library cases.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use eframe::egui;
use ohl_render::Scene;
use ohl_structure_edit::{self as edit, Geometry, StructureFile};
use ohl_structure_link::{SectionAreas, SectionLibrary};
use ohl_structure_loads::{
    At, LineQuantity, LineValues, LoadCaseRecipe, LoadRecipe, LoadRow, LoadTable, MissingWire,
    Override, Pick, PlacedValues, Source, StructureLoadCases, evaluate_with_areas, incomplete_text,
    resolve_line_pressures,
};

use crate::app::{StructureApp, error_label};

/// Colour of the load arrows.
const ARROW: [u8; 4] = [235, 100, 235, 255];

/// Colour of what is incomplete (a line case with wires not solved).
pub(crate) const INCOMPLETE: egui::Color32 = egui::Color32::from_rgb(255, 120, 100);

/// The recipes as read, the table as evaluated and with the overrides.
#[derive(Debug, Clone)]
struct Evaluated {
    key: u64,
    recipes: Result<Vec<LoadCaseRecipe>, String>,
    evaluated: LoadTable,
    table: LoadTable,
    /// The line's cases in the table: (its name in the table, the line's
    /// case).
    line_cases: Vec<(String, String)>,
    /// What a run solves with: the recipes, then the line cases' wind on
    /// the body, every pressure of the line written in
    /// ([`resolve_line_pressures`]).
    run_recipes: Vec<LoadCaseRecipe>,
    /// The placed structure's cases of the line's load case library
    /// ([`library_cases`]).
    library: Vec<LoadCaseRecipe>,
    /// Typed values that land on no row (2026-11-14): not applied, shown
    /// apart to be moved ([`LoadTable::apply_landing`]).
    stray: Vec<Override>,
}

/// The state of the Load cases and Load table panels.
pub struct LoadCasesTab {
    /// "Store in the structure file": the line's cases ticked to store.
    pub store: Option<StoreForm>,
    /// The recipe shown (its place in the file).
    pub recipe: usize,
    /// The case shown in the table and drawn (none: every case, no arrows).
    pub shown: Option<String>,
    /// The line's values at the placed structure (empty: opened alone).
    pub line: LineValues,
    /// The placed structure the loads are of (`--structure`; none: the
    /// structure on its own).
    pub placed: Option<String>,
    /// The line-values file as last read (its line, cases, other places).
    pub info: Option<PlacedValues>,
    /// Why the line-values file did not read.
    pub values_error: Option<String>,
    /// The section library (member areas for surface loads).
    pub sections: SectionLibrary,
    /// Where it came from, or why it did not read (`true`).
    pub sections_note: Option<(String, bool)>,
    /// Values typed over the table (this session; kept beside the file).
    pub overrides: Vec<Override>,
    /// The load cases a design-code plugin made for the placed structure
    /// ([`crate::made_window`]), kept in a file of their own beside the
    /// structure file: they run with the others.
    pub made: Option<ohl_structure_link::made_cases::MadeCases>,
    /// Why the made cases are not those of the line and the structure of
    /// now (none: they are, or are being looked at).
    pub made_problem: Option<String>,
    /// Overrides changed since the file was saved.
    pub overrides_dirty: bool,
    /// Arrows drawn in the view.
    pub arrows: bool,
    /// Arrow length per kN, m.
    pub arrow_scale: f64,
    /// Changes to the overrides (the table is evaluated again).
    generation: u64,
    cache: Option<Evaluated>,
    /// Fields being typed: (value in the file, text typed).
    pub(crate) buffers: HashMap<String, (String, String)>,
}

impl Default for LoadCasesTab {
    fn default() -> Self {
        Self {
            store: None,
            recipe: 0,
            shown: None,
            line: LineValues::default(),
            placed: None,
            info: None,
            values_error: None,
            sections: SectionLibrary::default(),
            sections_note: None,
            overrides: Vec::new(),
            made: None,
            made_problem: None,
            overrides_dirty: false,
            arrows: true,
            arrow_scale: 0.5,
            generation: 0,
            cache: None,
            buffers: HashMap::new(),
        }
    }
}

impl LoadCasesTab {
    /// A file opened: its overrides read from beside it (an error said);
    /// the placed structure, its line values and the section library kept.
    pub fn opened(&mut self, path: &Path) -> Result<(), String> {
        let kept = Self {
            placed: self.placed.take(),
            line: std::mem::take(&mut self.line),
            info: self.info.take(),
            values_error: self.values_error.take(),
            sections: std::mem::take(&mut self.sections),
            sections_note: self.sections_note.take(),
            ..Self::default()
        };
        *self = kept;
        // Before the typed values: an error of theirs is not to lose them.
        if let Some(id) = self.placed.clone() {
            let at = ohl_structure_loads::made_cases_path(path, &id);
            self.made = ohl_structure_link::made_cases::MadeCases::load(&at)?;
        }
        let at = ohl_structure_loads::overrides_path(path, self.placed.as_deref());
        if !at.exists() {
            return Ok(());
        }
        let text = std::fs::read_to_string(&at).map_err(|e| format!("{}: {e}", at.display()))?;
        let table = LoadTable::from_csv(&text).map_err(|e| format!("{}: {e}", at.display()))?;
        self.overrides = table.rows.iter().map(Override::of).collect();
        Ok(())
    }

    /// The file saved to `path`: the overrides written beside it (when
    /// there are some, or a file of them is there already).
    pub fn saved(&mut self, path: &Path) -> Result<(), String> {
        let at = ohl_structure_loads::overrides_path(path, self.placed.as_deref());
        if !self.overrides.is_empty() || at.exists() {
            std::fs::write(&at, Override::table(&self.overrides).to_csv())
                .map_err(|e| format!("{}: {e}", at.display()))?;
        }
        self.overrides_dirty = false;
        Ok(())
    }

    /// Evaluates the recipes again when the file or the overrides changed.
    pub fn refresh(&mut self, f: &StructureFile) {
        let mut h = DefaultHasher::new();
        f.text().hash(&mut h);
        self.generation.hash(&mut h);
        let key = h.finish();
        if self.cache.as_ref().is_some_and(|c| c.key == key) {
            return;
        }
        let t = f.structure();
        let recipes = StructureLoadCases::from_structure(t);
        let cases = recipes.as_deref().unwrap_or(&[]);
        let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
        let order = self.info.as_ref().map_or(&[][..], |i| &i.cases[..]);
        let missing = self.info.as_ref().map_or(&[][..], |i| &i.missing[..]);
        // The placed structure's cases of the line's load case library
        // (decided 2026-11-03: "The library's cases"): its load cases, the
        // structure's own recipes extra; their line cases are taken by
        // them (no rows or body wind of their own).
        let mut library = library_cases(self.info.as_ref(), &names);
        let mut covered: Vec<String> = library
            .iter()
            .flat_map(|c| c.line.iter().map(|l| l.result.clone()))
            .collect();
        // Those the made cases take the place of are not run beside them,
        // unless the made ones are not the line's of now.
        if let Some(m) = self.made.as_ref().filter(|_| self.made_problem.is_none()) {
            library.retain(|c| !takes_place_of(m, c));
            covered.extend(m.replaces.iter().cloned());
        }
        let taken: Vec<String> = names
            .iter()
            .cloned()
            .chain(library.iter().map(|c| c.name.clone()))
            .chain(self.line.values.iter().map(|v| v.case.clone()))
            .collect();
        let made = self
            .made
            .as_ref()
            .map_or_else(Vec::new, |m| m.recipes(&taken));
        let (mut evaluated, mut line_cases) = line_rows(&self.line, order, &names, missing);
        evaluated.rows.retain(|r| !covered.contains(&r.case));
        line_cases.retain(|(_, c)| !covered.contains(c));
        // The line cases' wind on the body: on the members (rows) when
        // there are some, on a pole (the run) in any case.
        let line_wind = line_wind_recipes(&line_cases, &self.line);
        let mut all: Vec<LoadCaseRecipe> = library.clone();
        all.extend(made.iter().cloned());
        all.extend(cases.iter().cloned());
        if !t.members.is_empty() {
            all.extend(line_wind.iter().cloned());
        }
        // Member areas only when a load needs them (the model is built).
        let surface = all.iter().any(ohl_structure_loads::needs_members);
        let of_recipes = if surface {
            let dir = f.path().and_then(Path::parent);
            let areas = SectionAreas::new(t, &f.text(), dir, &self.sections);
            evaluate_with_areas(&all, t, &self.line, &areas)
        } else {
            evaluate_with_areas(&all, t, &self.line, &ohl_structure_loads::NoAreas)
        };
        let run_recipes = resolve_line_pressures(
            &library
                .iter()
                .chain(&made)
                .cloned()
                .chain(cases.iter().cloned())
                .chain(line_wind)
                .collect::<Vec<_>>(),
            &self.line,
        );
        evaluated.rows.extend(of_recipes.rows);
        // The structure's own cases without any load: made to hold typed
        // values (Make it a load case); typed values of another case land
        // on its rows only.
        let typed_cases: Vec<&str> = cases
            .iter()
            .map(|c| c.name.as_str())
            .filter(|n| !evaluated.rows.iter().any(|r| r.case == *n))
            .collect();
        let mut table = evaluated.clone();
        let stray = table.apply_landing(&self.overrides, &typed_cases);
        self.cache = Some(Evaluated {
            key,
            recipes,
            evaluated,
            table,
            line_cases,
            run_recipes,
            library,
            stray,
        });
    }

    /// The load cases of the table, and how many of them take loads from
    /// a line (as of the last [`LoadCasesTab::refresh`]).
    pub fn case_counts(&self) -> (usize, usize) {
        let Some(c) = &self.cache else {
            return (0, 0);
        };
        let cases: std::collections::BTreeSet<&str> = c.table.cases().into_iter().collect();
        let line = cases
            .iter()
            .filter(|n| {
                c.line_cases.iter().any(|(x, _)| x == *n)
                    || c.table
                        .rows
                        .iter()
                        .any(|r| r.case == **n && r.source == ohl_structure_loads::Source::Line)
            })
            .count();
        (cases.len(), line)
    }

    /// Typed values that land on no row of the table (as of the last
    /// [`LoadCasesTab::refresh`]): a case renamed or gone since they were
    /// typed. Not run; shown apart, to be moved (2026-11-14).
    pub fn stray(&self) -> &[Override] {
        self.cache.as_ref().map_or(&[], |c| &c.stray)
    }

    /// The stray typed values of case `from` ([`LoadCasesTab::stray`])
    /// moved to case `to`: those then typed over one of its rows land
    /// there. How many were moved.
    pub fn move_stray(&mut self, from: &str, to: &str) -> usize {
        let stray: Vec<Override> = self
            .stray()
            .iter()
            .filter(|o| o.case == from)
            .cloned()
            .collect();
        let mut n = 0;
        for o in &mut self.overrides {
            if stray.contains(o) {
                o.case = to.to_owned();
                n += 1;
            }
        }
        if n > 0 {
            self.changed();
        }
        n
    }

    /// The stray typed values of case `case` taken back (deleted).
    pub fn drop_stray(&mut self, case: &str) {
        let stray: Vec<Override> = self
            .stray()
            .iter()
            .filter(|o| o.case == case)
            .cloned()
            .collect();
        self.overrides.retain(|o| !stray.contains(o));
        self.changed();
    }

    /// The placed structure's load cases from the line's load case
    /// library (as of the last [`LoadCasesTab::refresh`]; none: opened
    /// alone, an older line-values file, or a line without a library).
    pub fn library_recipes(&self) -> &[LoadCaseRecipe] {
        self.cache.as_ref().map_or(&[], |c| &c.library)
    }

    /// What a run solves with (as of the last [`LoadCasesTab::refresh`]):
    /// the recipes and the line cases' wind on the body, the line's
    /// pressures written in.
    pub fn run_recipes(&self) -> &[LoadCaseRecipe] {
        self.cache.as_ref().map_or(&[], |c| &c.run_recipes)
    }

    /// The load table (evaluated, the overrides applied), as of the last
    /// [`LoadCasesTab::refresh`].
    pub fn table(&self) -> &LoadTable {
        static EMPTY: LoadTable = LoadTable { rows: Vec::new() };
        self.cache.as_ref().map_or(&EMPTY, |c| &c.table)
    }

    /// The recipes as read (or why they do not read).
    pub fn recipes(&self) -> Result<&[LoadCaseRecipe], &str> {
        match self.cache.as_ref().map(|c| &c.recipes) {
            Some(Ok(r)) => Ok(r),
            Some(Err(e)) => Err(e),
            None => Ok(&[]),
        }
    }

    /// Changes with the file and the overrides: what a result was
    /// computed from.
    pub fn key(&self) -> u64 {
        self.cache.as_ref().map_or(0, |c| c.key)
    }

    /// Types `force` (N) over row `r` (or a row of its own).
    pub fn type_value(&mut self, r: &LoadRow, force: [f64; 3]) {
        match self.overrides.iter_mut().find(|o| o.is_over(r)) {
            Some(o) => o.force = force,
            None => self.overrides.push(Override {
                force,
                ..Override::of(r)
            }),
        }
        self.changed();
    }

    /// Takes back what was typed over row `r`.
    pub fn clear_value(&mut self, r: &LoadRow) {
        self.overrides.retain(|o| !o.is_over(r));
        self.changed();
    }

    /// The made cases (none: taken away) with why they are not the line's
    /// of now, if so.
    pub fn set_made(
        &mut self,
        made: Option<ohl_structure_link::made_cases::MadeCases>,
        problem: Option<String>,
    ) {
        self.made = made;
        self.made_problem = problem;
        self.generation += 1;
    }

    /// The case of `run` that its case `k` repeats with the pulls in another
    /// direction ([`ohl_structure_link::made_cases::MadeCase::twin_of`]).
    pub fn twin_of(&self, run: &ohl_structure_link::StructureRun, k: usize) -> Option<usize> {
        let m = self.made.as_ref()?;
        let of = m.case(&run.cases[k].name)?.twin_of.as_ref()?;
        run.cases
            .iter()
            .position(|c| m.case(&c.name).is_some_and(|x| x.recipe.name == *of))
    }

    /// The made cases are not those of the line and the structure of now.
    pub fn made_not_current(&mut self, why: String) {
        if self.made_problem.as_ref() != Some(&why) {
            self.made_problem = Some(why);
            self.generation += 1;
        }
    }

    /// The made cases are those of the line and the structure of now.
    pub fn made_is_current(&mut self) {
        if self.made_problem.take().is_some() {
            self.generation += 1;
        }
    }

    /// Another after every change of the loads that is not in the file
    /// (values typed, the line's values, the cross-sections).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn changed(&mut self) {
        self.generation += 1;
        self.overrides_dirty = true;
    }

    /// The line's values at the placed structure, read (again) from its
    /// line-values file: the table is evaluated with them.
    pub fn set_line_values(&mut self, v: PlacedValues) {
        if self.placed.is_none() && !v.structure.is_empty() {
            self.placed = Some(v.structure.clone());
        }
        self.line = v.values.clone();
        self.info = Some(v);
        self.values_error = None;
        self.generation += 1;
    }

    /// "loads of T2 in line": whose loads these are (none: the structure
    /// on its own).
    pub fn placed_title(&self) -> Option<String> {
        let id = self
            .placed
            .as_deref()
            .or(self.info.as_ref().map(|i| i.structure.as_str()))?;
        let line = self
            .info
            .as_ref()
            .map(|i| i.line.as_str())
            .filter(|l| !l.is_empty());
        Some(match line {
            Some(line) => format!("loads of {id} in {line}"),
            None => format!("loads of {id}"),
        })
    }

    /// The section library the members' areas come from (`from`: where).
    pub fn set_sections(&mut self, r: Result<SectionLibrary, String>, from: &Path) {
        match r {
            Ok(lib) => {
                self.sections_note = Some((
                    if lib.sections.is_empty() {
                        format!(
                            "no cross-section library at {} (surface loads: no area)",
                            from.display()
                        )
                    } else {
                        format!(
                            "member areas from {} cross-section(s) of {}",
                            lib.sections.len(),
                            from.display()
                        )
                    },
                    false,
                ));
                self.sections = lib;
            }
            Err(e) => {
                self.sections_note = Some((format!("cross-section library: {e}"), true));
                self.sections = SectionLibrary::default();
            }
        }
        self.generation += 1;
    }

    /// Reads a load table (CSV): what it has that the evaluation does not
    /// give becomes the overrides (those typed before are dropped).
    pub fn import_table(&mut self, f: &StructureFile, path: &Path) -> Result<usize, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let table = LoadTable::from_csv(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        self.refresh(f);
        let evaluated = &self.cache.as_ref().expect("refreshed").evaluated;
        self.overrides = table.overrides_over(evaluated);
        self.changed();
        self.refresh(f);
        Ok(self.overrides.len())
    }

    /// Writes the load table as CSV.
    pub fn export_table(&self, path: &Path) -> Result<(), String> {
        std::fs::write(path, self.table().to_csv()).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The arrows of the case shown: each row's force at its point, joint
    /// or member (its middle), `arrow_scale` m per kN; none when every
    /// case is shown or arrows are off. Its key changes with what it shows.
    pub fn overlay(&self, g: &Geometry, drawn: Option<u64>) -> Option<(u64, Option<Scene>)> {
        let case = self
            .shown
            .as_deref()
            .filter(|c| self.arrows && !c.is_empty())?;
        let mut h = DefaultHasher::new();
        (self.key(), case, self.arrow_scale.to_bits(), g.joints.len()).hash(&mut h);
        let key = h.finish();
        // Built only when it changed (every frame it cost a search per
        // row through the joints and members: slow with the line's cases).
        if drawn == Some(key) {
            return Some((key, None));
        }
        use std::collections::HashMap;
        // The first of a label wins (as a search finds it): a point
        // before a wire point.
        let points: HashMap<&str, [f64; 3]> = g
            .wires
            .iter()
            .rev()
            .map(|w| (w.0.as_str(), w.1))
            .chain(g.points.iter().rev().map(|p| (p.0.as_str(), p.1)))
            .collect();
        let joints: HashMap<&str, [f64; 3]> =
            g.joints.iter().rev().map(|j| (j.0.as_str(), j.1)).collect();
        let members: HashMap<&str, [f64; 3]> = g
            .members
            .iter()
            .rev()
            .map(|m| (m.0.as_str(), [0, 1, 2].map(|k| (m.1[k] + m.2[k]) / 2.0)))
            .collect();
        let mut s = Scene::new([0.0; 3]);
        for r in self.table().case(case).filter(|r| r.missing.is_none()) {
            let at = match r.at {
                At::Point => points.get(r.label.as_str()).copied(),
                At::Joint => joints.get(r.label.as_str()).copied(),
                At::Member => members.get(r.label.as_str()).copied(),
            };
            if let Some(p) = at {
                // Table axes (vertical down) → structure axes (z up).
                let v = [r.force[0], r.force[1], -r.force[2]].map(|x| x / 1000.0);
                arrow(&mut s, p, v.map(|x| x * self.arrow_scale), ARROW, true);
            }
        }
        Some((key, Some(s)))
    }
}

/// An arrow of vector `v` (m) at `p`: ending there (`to`, a load) or
/// starting there (a reaction).
pub(crate) fn arrow(s: &mut Scene, p: [f64; 3], v: [f64; 3], colour: [u8; 4], to: bool) {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1e-6 {
        return;
    }
    let (tail, head) = if to {
        ([0, 1, 2].map(|k| p[k] - v[k]), p)
    } else {
        (p, [0, 1, 2].map(|k| p[k] + v[k]))
    };
    s.polyline(&[tail, head], colour, 2.5);
    // Two barbs, in a plane holding the arrow.
    let d = v.map(|x| x / len);
    let side = if d[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let n = [
        d[1] * side[2] - d[2] * side[1],
        d[2] * side[0] - d[0] * side[2],
        d[0] * side[1] - d[1] * side[0],
    ];
    let b = (len * 0.2).min(0.6);
    for sign in [1.0, -1.0] {
        let q = [0, 1, 2].map(|k| head[k] - d[k] * b + n[k] * b * 0.5 * sign);
        s.polyline(&[q, head], colour, 2.5);
    }
}

/// A text field of the file: written (Some) when left with another text.
pub(crate) fn cell(
    ui: &mut egui::Ui,
    buffers: &mut HashMap<String, (String, String)>,
    key: String,
    current: &str,
    width: f32,
    hint: &str,
) -> Option<String> {
    let e = buffers
        .entry(key)
        .or_insert_with(|| (current.to_owned(), current.to_owned()));
    if e.0 != current {
        *e = (current.to_owned(), current.to_owned());
    }
    let r = ui.add_sized(
        [width, 20.0],
        egui::TextEdit::singleline(&mut e.1).hint_text(hint),
    );
    (r.lost_focus() && e.1 != e.0).then(|| e.1.clone())
}

/// A choice among `options` (the first meaning none): the text chosen
/// when it changed.
fn choice(
    ui: &mut egui::Ui,
    id: (usize, usize, &str),
    current: &str,
    options: &[&str],
) -> Option<String> {
    let shown = if current.is_empty() { "—" } else { current };
    let mut chosen = shown.to_owned();
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(if options.len() > 8 { 150.0 } else { 60.0 })
        .show_ui(ui, |ui| {
            for o in options {
                ui.selectable_value(&mut chosen, (*o).to_owned(), *o);
            }
        });
    (chosen != shown).then(|| {
        if chosen == "—" {
            String::new()
        } else {
            chosen
        }
    })
}

/// A file key as a label: `line_case` reads "Line case" (the file keeps
/// its keys).
pub(crate) fn readable(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map(|f| f.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Hover texts of the load columns.
const LOAD_TIPS: [(&str, &str); 13] = [
    (
        "what",
        "A value the line gives at the point (or none: a value or pressure of the case)",
    ),
    (
        "value",
        "A force of the case itself (2 kN; a plain number is N); needs a direction",
    ),
    (
        "pressure",
        "A pressure on the members' area (0.6 kPa; plain: Pa); needs members",
    ),
    (
        "line_case",
        "The line's load case for this load (default: the case's)",
    ),
    ("factor", "Factor (default 1)"),
    (
        "one_sided",
        "A share on one side only (0.4 or 40 %); needs a side",
    ),
    (
        "side",
        "ahead or back: points pulling to the other side are left out",
    ),
    (
        "direction",
        "Structure axes: x right of the line, y ahead, z up",
    ),
    ("points", "all, or labels (separated by ;)"),
    (
        "sets",
        "Or the points carrying these sets (numbers, separated by ;)",
    ),
    (
        "phases",
        "Or the points carrying these phases (the line's labels)",
    ),
    ("members", "all, or member ids: a surface load"),
    ("note", "Free text"),
];

/// The manual's section of Loads › Store the line's cases… (its window's
/// **user guide ↗**).
pub const STORE_GUIDE: (&str, &str) = ("user-guide/structure-loads", "store-in-the-structure-file");

impl StructureApp {
    /// The case shown and the arrows, at the top of both panels.
    fn loads_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            self.case_choice(ui);
            ui.checkbox(&mut self.loads.arrows, "Arrows")
                .on_hover_text("The loads of the case shown as arrows in the view");
            ui.add(
                egui::Slider::new(&mut self.loads.arrow_scale, 0.01..=5.0)
                    .logarithmic(true)
                    .text("m per kN"),
            );
        });
    }

    /// The Load cases panel ([`crate::case_editor`]).
    pub fn load_recipes_ui(&mut self, ui: &mut egui::Ui) {
        let Some(f) = &self.file else {
            return;
        };
        self.loads.refresh(f);
        self.line_status_ui(ui);
        self.loads_header(ui);
        ui.separator();
        self.recipes_sheet(ui);
    }

    /// The Load table panel.
    pub fn load_table_ui(&mut self, ui: &mut egui::Ui) {
        let Some(f) = &self.file else {
            return;
        };
        self.loads.refresh(f);
        self.line_status_ui(ui);
        self.loads_header(ui);
        ui.separator();
        self.table_sheet(ui);
    }

    /// The case shown (in the table and as arrows), or every case.
    fn case_choice(&mut self, ui: &mut egui::Ui) {
        let cases: Vec<String> = self
            .loads
            .table()
            .cases()
            .into_iter()
            .map(str::to_owned)
            .collect();
        // "": every case, as chosen; a case gone: the first.
        let valid = match self.loads.shown.as_deref() {
            Some("") => true,
            Some(c) => cases.iter().any(|x| x == c),
            None => false,
        };
        if !valid {
            self.loads.shown = Some(cases.first().cloned().unwrap_or_default());
        }
        let text = match self.loads.shown.as_deref() {
            None | Some("") => "every case".to_owned(),
            Some(c) => c.to_owned(),
        };
        let mut chosen = self.loads.shown.clone().unwrap_or_default();
        ui.label("Case:");
        egui::ComboBox::from_id_salt("load-case-shown")
            .selected_text(text)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, String::new(), "every case");
                for c in &cases {
                    ui.selectable_value(&mut chosen, c.clone(), c);
                }
            });
        if Some(&chosen) != self.loads.shown.as_ref() {
            if let Some(k) = self
                .loads
                .recipes()
                .ok()
                .and_then(|r| r.iter().position(|c| c.name == chosen))
            {
                self.loads.recipe = k;
            }
            self.loads.shown = Some(chosen);
        }
    }

    fn recipes_sheet(&mut self, ui: &mut egui::Ui) {
        self.load_cases_window(ui);
    }

    fn table_sheet(&mut self, ui: &mut egui::Ui) {
        let (mut import, mut export, mut store) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !self.loads.line_cases().is_empty(),
                    egui::Button::new("Store in the structure file…"),
                )
                .on_hover_text(
                    "The line's cases (ticked) written into the structure file as cases of \
                     given values: the file then has its forces without the line (exports, \
                     design elsewhere); one undo step",
                )
                .on_disabled_hover_text(format!(
                    "{NO_LINE_VALUES_WHY} Without them there is nothing to store."
                ))
                .clicked()
            {
                store = true;
            }
            if let Some((note, error)) = &self.loads.sections_note {
                let text = egui::RichText::new(note).weak().small();
                if *error {
                    error_label(ui, text);
                } else {
                    ui.label(text);
                }
            }
            if ui
                .button("Import table…")
                .on_hover_text(
                    "A load table (CSV, the columns of Export table): what it has beyond the \
                     evaluation is kept as typed values",
                )
                .clicked()
            {
                import = true;
            }
            if ui
                .button("Export table…")
                .on_hover_text("The load table as CSV (forces in N, vertical down)")
                .clicked()
            {
                export = true;
            }
        });
        if store {
            self.open_store();
        }
        if import {
            self.import_table_dialog();
        }
        if export {
            self.export_table_dialog();
        }
        self.stray_ui(ui);
        let shown = self.loads.shown.clone().filter(|s| !s.is_empty());
        // The rows of the case shown, by place (no copy of the rows: a
        // large tower's table has thousands); only those in view drawn
        // (performance review 2026-10-26).
        let all = &self.loads.table().rows;
        let rows: Vec<usize> = (0..all.len())
            .filter(|&k| shown.as_ref().is_none_or(|c| &all[k].case == c))
            .collect();
        let missing = rows.iter().filter(|&&k| all[k].missing.is_some()).count();
        let line_names: Vec<String> = self.loads.line_table_names();
        // A line case's source: a load case, or a weather case sent on its
        // own.
        let line_from: std::collections::BTreeMap<String, &'static str> = self
            .loads
            .line_cases()
            .into_iter()
            .map(|(shown, case)| {
                let weather = self.loads.info.as_ref().is_some_and(|i| {
                    i.source(&case) == ohl_structure_loads::CaseSource::WeatherCase
                });
                (
                    shown,
                    if weather {
                        "line weather case"
                    } else {
                        "line load case"
                    },
                )
            })
            .collect();
        ui.label(format!(
            "{} row(s), {} typed, {missing} without a value — forces in kN, transverse to the \
             right of the line, longitudinal ahead, vertical down",
            rows.len(),
            rows.iter()
                .filter(|&&k| all[k].source == Source::Typed)
                .count(),
        ));
        let mut typed: Option<(LoadRow, [f64; 3])> = None;
        let mut cleared: Option<LoadRow> = None;
        let overrides = &self.loads.overrides;
        egui::ScrollArea::both()
            .id_salt("load-table")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut table = crate::rows::Table::new(ui, "load-table", 13);
                table.header_cells(ui, |c| {
                    for (h, tip) in [
                        ("case", ""),
                        (
                            "from",
                            "line load case / line weather case (sent on its own, factors 1): \
                             the line's forces as it computed them; recipe: a case of the \
                             structure file",
                        ),
                        (
                            "load",
                            "The recipe's load: an older load (load 2), or an item of a part \
                             (line 1, wind 1, ice 1, point 1); none: a row of its own",
                        ),
                        ("at", "point, member (a surface load, its total) or joint"),
                        ("label", ""),
                        ("transverse [kN]", "To the right of the line"),
                        ("longitudinal [kN]", "Ahead"),
                        ("vertical [kN]", "Down"),
                        (
                            "source",
                            "The part a row comes from: line, wind, ice, point, recipe (an \
                             older load's own value) or typed",
                        ),
                        (
                            "area [m²]",
                            "A surface load: the member's area it acts on (the cross-section \
                             library's profile width for the direction × length)",
                        ),
                        (
                            "evaluated [kN]",
                            "Typed over an evaluated value: the evaluated one",
                        ),
                        ("why none / note", ""),
                        ("", ""),
                    ] {
                        c.cell(|ui| ui.strong(readable(h)).on_hover_text(tip));
                    }
                });
                table.rows(ui, rows.len(), None, |c, i| {
                    let r = &all[rows[i]];
                    c.cell(|ui| ui.label(&r.case));
                    c.cell(|ui| {
                        ui.label(if let Some(from) = line_from.get(&r.case) {
                            *from
                        } else if line_names.contains(&r.case) {
                            "line load case"
                        } else if r.load.is_some() {
                            "recipe"
                        } else {
                            "typed"
                        })
                    });
                    c.cell(|ui| match r.load {
                        Some(l) => ui
                            .label(ohl_structure_loads::Part::row_name(l))
                            .on_hover_text(format!("load {l} in the table's CSV")),
                        None => ui.label(""),
                    });
                    c.cell(|ui| ui.label(r.at.as_str()));
                    c.cell(|ui| ui.label(&r.label));
                    let mut kn = r.force.map(|x| x / 1000.0);
                    let mut changed = false;
                    for v in &mut kn {
                        changed |= c
                            .cell(|ui| {
                                crate::style::field(
                                    ui,
                                    egui::DragValue::new(v).speed(0.01).max_decimals(3),
                                )
                            })
                            .changed();
                    }
                    if changed {
                        typed = Some((r.clone(), kn.map(|x| x * 1000.0)));
                    }
                    let source = egui::RichText::new(if r.missing.is_some() {
                        "—"
                    } else {
                        r.source.as_str()
                    });
                    c.cell(|ui| {
                        ui.label(if r.source == Source::Typed {
                            source.color(ui.visuals().warn_fg_color)
                        } else {
                            source
                        })
                    });
                    c.cell(|ui| {
                        crate::style::num_label(
                            ui,
                            r.area.map_or(String::new(), |a| format!("{a:.4}")),
                        )
                    });
                    c.cell(|ui| {
                        crate::style::num_label(
                            ui,
                            r.evaluated.map_or(String::new(), |e| {
                                format!(
                                    "{:.3}; {:.3}; {:.3}",
                                    e[0] / 1000.0,
                                    e[1] / 1000.0,
                                    e[2] / 1000.0
                                )
                            }),
                        )
                    });
                    c.cell(|ui| match &r.missing {
                        Some(m) => ui.colored_label(ui.visuals().warn_fg_color, m),
                        None if r.note.starts_with("incomplete:") => {
                            ui.colored_label(INCOMPLETE, &r.note).on_hover_text(
                                "A section or jumper at this structure did not solve in \
                                 this case of the line: its forces are missing, the \
                                 values are too low",
                            )
                        }
                        None => ui.label(&r.note),
                    });
                    let is_typed = overrides.iter().any(|o| o.is_over(r));
                    c.cell(|ui| {
                        if is_typed
                            && ui
                                .small_button("⟲")
                                .on_hover_text("Take back the value typed: the evaluated one again")
                                .clicked()
                        {
                            cleared = Some(r.clone());
                        }
                    });
                });
            });
        if let Some((r, force)) = typed {
            self.loads.type_value(&r, force);
        }
        if let Some(r) = cleared {
            self.loads.clear_value(&r);
        }
    }
}

/// The older loads of case `k` (`case`: as written) as a grid of their
/// fields, each change one edit of `f`; a load deleted likewise. What was
/// written last (its field and whether it read) in `written`.
pub(crate) fn older_loads_table(
    ui: &mut egui::Ui,
    f: &mut StructureFile,
    buffers: &mut HashMap<String, (String, String)>,
    k: usize,
    case: &edit::CaseText,
    written: &mut Option<(String, Result<(), String>)>,
) {
    let mut drop: Option<usize> = None;
    let quantities: Vec<&str> = std::iter::once("—")
        .chain(LineQuantity::ALL.iter().map(|q| q.as_str()))
        .collect();
    egui::ScrollArea::both()
        .id_salt("loads")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("loads").striped(true).show(ui, |ui| {
                ui.strong("#");
                for (h, tip) in LOAD_TIPS {
                    ui.strong(readable(h))
                        .on_hover_text(format!("{tip} (in the file: {h})"));
                }
                ui.end_row();
                for l in 0..case.loads.len() {
                    ui.label(format!("{}", l + 1));
                    for field in edit::LOAD_FIELDS {
                        let current = case.load(l, field);
                        let typed = match field {
                            "what" => choice(ui, (k, l, field), current, &quantities),
                            "side" => choice(ui, (k, l, field), current, &["—", "ahead", "back"]),
                            "direction" => choice(
                                ui,
                                (k, l, field),
                                current,
                                &["—", "x", "-x", "y", "-y", "z", "-z"],
                            ),
                            "note" => cell(
                                ui,
                                buffers,
                                format!("load/{k}/{l}/{field}"),
                                current,
                                160.0,
                                "",
                            ),
                            "factor" => cell(
                                ui,
                                buffers,
                                format!("load/{k}/{l}/{field}"),
                                current,
                                50.0,
                                "1",
                            ),
                            _ => cell(
                                ui,
                                buffers,
                                format!("load/{k}/{l}/{field}"),
                                current,
                                70.0,
                                "",
                            ),
                        };
                        if let Some(typed) = typed {
                            let r = f.edit(
                                &format!("{} of load {} of {}", field, l + 1, case.get("name")),
                                |doc, _| edit::set_load_field(doc, k, l, field, &typed),
                            );
                            *written = Some((field.to_owned(), r));
                        }
                    }
                    if ui
                        .small_button("🗑")
                        .on_hover_text(format!("Delete load {}", l + 1))
                        .clicked()
                    {
                        drop = Some(l);
                    }
                    ui.end_row();
                }
            });
            if case.loads.is_empty() {
                ui.label("No load yet: + Load adds one.");
            }
        });
    if let Some(l) = drop {
        f.edit(
            &format!("delete load {} of {}", l + 1, case.get("name")),
            |doc, _| {
                edit::remove_load(doc, k, l);
            },
        );
    }
}

/// Takes the recipes of a `.ohlslc` (or CSV) file into the structure: one
/// undo step. How many cases were added and replaced.
pub fn import_recipes(f: &mut StructureFile, path: &Path) -> Result<(usize, usize), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let toml = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
    {
        let cases = StructureLoadCases::cases_from_csv(&text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        StructureLoadCases::new("", cases).to_toml()
    } else {
        StructureLoadCases::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        text
    };
    f.edit("import load cases", |doc, _| {
        edit::merge_load_cases(doc, &toml)
    })
}

/// Writes the recipes as a `.ohlslc` file, or CSV (by the extension).
pub fn export_recipes(f: &StructureFile, path: &Path) -> Result<(), String> {
    let t = f.structure();
    let cases = StructureLoadCases::from_structure(t)
        .map_err(|e| format!("the load cases do not read: {e}"))?;
    let text = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
    {
        StructureLoadCases::cases_to_csv(&cases)?
    } else {
        StructureLoadCases::new(&format!("{} load cases", t.name), cases).to_toml()
    };
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub use ohl_structure_loads::STORED_FROM_LINE;

/// The line's forces as rows of the load table: per line case (in the
/// line's order, then any other) and attachment point, the transverse,
/// longitudinal and vertical forces as the line computed them — factored
/// where the line factors the case. A line case with the name of a
/// recipe (`recipes`) is called "NAME (line)". A case with wires at the
/// structure not solved (`missing`) has its rows' note start with
/// `incomplete: S12 not solved` (its forces lack theirs). The rows and
/// the line's cases as (name in the table, line case).
pub fn line_rows(
    line: &LineValues,
    order: &[String],
    recipes: &[String],
    missing: &[MissingWire],
) -> (LoadTable, Vec<(String, String)>) {
    let mut cases: Vec<String> = order
        .iter()
        .filter(|c| line.values.iter().any(|v| &v.case == *c))
        .cloned()
        .collect();
    for v in &line.values {
        if !cases.contains(&v.case) {
            cases.push(v.case.clone());
        }
    }
    let mut table = LoadTable::default();
    let mut names = Vec::new();
    for c in cases {
        let name = if recipes.contains(&c) {
            format!("{c} (line)")
        } else {
            c.clone()
        };
        for p in &line.points {
            let get = |q| line.get(&c, &p.label, &p.sets, q);
            let factored = [
                LineQuantity::TransverseFactored,
                LineQuantity::LongitudinalFactored,
                LineQuantity::VerticalFactored,
            ]
            .map(get);
            let plain = [
                LineQuantity::Transverse,
                LineQuantity::Longitudinal,
                LineQuantity::Vertical,
            ]
            .map(get);
            let is_factored = factored.iter().any(Option::is_some);
            let force = if is_factored { factored } else { plain };
            if force.iter().all(Option::is_none) {
                continue;
            }
            let mut note = Vec::new();
            if let Some(i) = incomplete_text(missing, &c) {
                note.push(i);
            }
            if !p.sets.is_empty() {
                note.push(format!(
                    "sets {}",
                    p.sets
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if !p.phases.is_empty() {
                note.push(format!("phases {}", p.phases.join(", ")));
            }
            if is_factored {
                if plain.iter().any(Option::is_some) {
                    note.push(format!(
                        "factored (unfactored {} kN)",
                        plain
                            .map(|v| v.map_or("—".into(), |v| format!("{:.3}", v / 1000.0)))
                            .join("; ")
                    ));
                } else {
                    note.push("factored".into());
                }
            } else {
                note.push("unfactored".into());
            }
            table.rows.push(LoadRow {
                case: name.clone(),
                load: None,
                at: At::Point,
                label: p.label.clone(),
                force: force.map(|v| v.unwrap_or(0.0)),
                source: Source::Line,
                evaluated: None,
                missing: None,
                note: note.join("; "),
                area: None,
                moment: [0.0; 3],
            });
        }
        names.push((name, c));
    }
    (table, names)
}

/// The placed structure's load cases from the line's load case library
/// ([`PlacedValues::library_cases`], decided 2026-11-03: "The library's
/// cases"), each renamed `<name> (library)` when one of the structure's
/// own recipes (`own`, its extra cases) has its name.
pub fn library_cases(info: Option<&PlacedValues>, own: &[String]) -> Vec<LoadCaseRecipe> {
    info.map_or_else(Vec::new, |i| {
        i.library_cases
            .iter()
            .map(|c| {
                let mut c = c.clone();
                if own.contains(&c.name) {
                    c.name = format!("{} (library)", c.name);
                }
                c
            })
            .collect()
    })
}

/// Whether library case `c` is one the made cases `m` take the place of: it
/// is the line's case of that name, or only takes that one's forces.
fn takes_place_of(m: &ohl_structure_link::made_cases::MadeCases, c: &LoadCaseRecipe) -> bool {
    !c.line.is_empty() && c.line.iter().all(|l| m.replaces.contains(&l.result))
}

/// The note of the line cases' wind rows.
pub const LINE_WIND_NOTE: &str = "the line case's wind on the structure body";

/// The line cases' wind on the structure body as recipes of their own:
/// per line case in the table (`line_cases`: its name there, the line's
/// case) whose wind on the body ([`LineValues::structure_wind`]) has a
/// pressure, a case of that name taking `structure_wind_factored` on
/// every member (strength and self-weight factors 1, as the line's cases
/// in the table). Evaluated, its rows join the line's forces of the case;
/// in a run, its pressure is also the wind on a pole.
pub fn line_wind_recipes(
    line_cases: &[(String, String)],
    line: &LineValues,
) -> Vec<LoadCaseRecipe> {
    line_cases
        .iter()
        .filter(|(_, case)| {
            line.structure_wind(case)
                .is_some_and(|w| w.pressure * w.factor != 0.0)
        })
        .map(|(name, case)| {
            let mut r = LoadCaseRecipe::new(name);
            r.description = LINE_WIND_NOTE.to_owned();
            r.line_case = Some(case.clone());
            r.loads.push(LoadRecipe {
                what: Some(LineQuantity::StructureWindFactored),
                members: Some(Pick::All),
                note: LINE_WIND_NOTE.to_owned(),
                ..LoadRecipe::default()
            });
            r
        })
        .collect()
}

/// The status line of a placed structure `id` whose legs `legs` (in
/// words) are chosen one by one in the line (decided 2026-12-13): the
/// Results model them as the line's checks do.
pub fn legs_chosen_here(id: &str, legs: &str) -> String {
    format!(
        "Legs chosen one by one at {id}: {legs}. The Results model them as the line's checks \
         do: each chosen leg's support lower along its leg member, the attachment points where \
         they were (a type whose model is a separate file cannot take them: its Results say \
         NOT ON THE SAFE SIDE)."
    )
}

/// The date of `secs` since 1970 (UTC), as YYYY-MM-DD.
fn date(secs: i64) -> String {
    // Days to the civil date (Howard Hinnant's algorithm).
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The short words of the load panels when there are no line values.
pub const NO_LINE_VALUES: &str = "No line values";

/// Why there are no line values, and how to get them.
pub const NO_LINE_VALUES_WHY: &str = "No line values: open this from a placed structure (select \
     it in the line, Properties › Open in OHL-Structure…) to get its forces.";

/// "Store in the structure file": the line's cases, each ticked or not.
#[derive(Debug, Clone, Default)]
pub struct StoreForm {
    /// (name in the table, line case, ticked).
    pub cases: Vec<(String, String, bool)>,
    /// Stored cases of these names are there: replace them (asked).
    pub replace: Vec<String>,
}

/// How a status reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Values there.
    Good,
    /// Nothing wrong, nothing there.
    Info,
    /// Something to do.
    Warn,
}

impl LoadCasesTab {
    /// The line's cases with values, in the table: (name in the table,
    /// line case).
    pub fn line_cases(&self) -> Vec<(String, String)> {
        self.cache
            .as_ref()
            .map(|c| c.line_cases.clone())
            .unwrap_or_default()
    }

    /// The names of the line's cases in the table.
    pub fn line_table_names(&self) -> Vec<String> {
        self.line_cases().into_iter().map(|(n, _)| n).collect()
    }

    /// `incomplete: S12 not solved, …` when case `case` of the table (its
    /// name there) is a line case whose values lack a wire not solved at
    /// the structure (none: complete, or not a line case).
    pub fn incomplete(&self, case: &str) -> Option<String> {
        let info = self.info.as_ref()?;
        let line_case = self
            .line_cases()
            .into_iter()
            .find(|(n, _)| n == case)
            .map_or_else(|| case.to_owned(), |(_, c)| c);
        info.incomplete(&line_case)
    }

    /// What the line gave, or why not, in plain words (each line a
    /// sentence), and how it reads.
    pub fn line_status(&self) -> Vec<(String, Tone)> {
        let id = self
            .placed
            .clone()
            .or(self.info.as_ref().map(|i| i.structure.clone()))
            .unwrap_or_default();
        if let Some(e) = &self.values_error {
            return vec![(
                format!(
                    "The line's values for {id} do not read: {e}. Edit… on the placed structure \
                     in OHL-Design writes them again."
                ),
                Tone::Warn,
            )];
        }
        let Some(info) = &self.info else {
            return vec![if id.is_empty() {
                (NO_LINE_VALUES_WHY.to_owned(), Tone::Info)
            } else {
                (
                    format!(
                        "Waiting for the line's values of {id}: OHL-Design writes \
                         them when it has solved the line."
                    ),
                    Tone::Info,
                )
            }];
        };
        let values = &info.values;
        if values.values.is_empty() {
            let note = info.note.clone().unwrap_or_default();
            if note.contains("being computed") {
                return vec![(
                    format!("The line's values for {id} are being computed…"),
                    Tone::Info,
                )];
            }
            let why = note
                .strip_prefix("no values from the line: ")
                .unwrap_or(&note)
                .to_owned();
            let text = if why.starts_with(ohl_structure_loads::NO_LOAD_CASE_FILE) {
                format!(
                    "The line gives no values for {id}: the project has no load cases. Add \
                     them in OHL-Design (Project › Structures › Load cases…, or a design-code \
                     plugin); the values come here when the line is solved again."
                )
            } else if !why.is_empty() {
                format!("The line gives no values for {id}: {why}")
            } else if values.points.is_empty() {
                format!("The line gives no values for {id}: no wire hangs on it.")
            } else {
                format!("The line gives no values for {id}.")
            };
            return vec![(text, Tone::Warn)];
        }
        let line = self.line_cases();
        let mut out = vec![(
            format!(
                "The line gives the forces at {} point(s) of {id} in {} case(s): {} — the load \
                 table's first cases.",
                values.points.len(),
                line.len(),
                line.iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Tone::Good,
        )];
        // The calculation level the line solved its cases at (line-values
        // version 10; plan of 2026-11-15, phase 5).
        let at_three = info.levels.iter().filter(|l| **l == 3).count();
        let at_four = info.levels.iter().filter(|l| **l == 4).count();
        out.push(if at_four > 0 {
            (
                format!(
                    "Line forces from a level 4 solve (calculation level 4, in active \
                     development: each structure with a model solved in full with the wires, \
                     P-Delta and tension-only members included): {at_four} case(s) from the \
                     level-4 solve, each beside the same case from the rigid solve — check both, \
                     the worse governs (never less safe than rigid)."
                ),
                Tone::Info,
            )
        } else if at_three > 0 {
            (
                format!(
                    "Line forces from a level 3 solve (calculation level 3, in active \
                     development: each structure with a model a linear stiffness at its \
                     attachment points): {at_three} case(s) from the level-3 solve, each beside \
                     the same case from the rigid solve — check both, the worse governs (never \
                     less safe than rigid)."
                ),
                Tone::Info,
            )
        } else {
            (
                "Line forces from a level 2 solve (structures rigid).".to_owned(),
                Tone::Info,
            )
        });
        // The placed structure's measured foot movements (line-values
        // version 11, decided 2026-11-16): shown, and the results solve it on
        // its moved feet.
        if let Some(f) = &info.feet {
            out.push((
                format!(
                    "Foot movements measured at {id}: {} — {}. The structure is modelled from \
                     its plans and solved on its moved feet: each member's larger usage of with \
                     and without them (Results; a pole's tilted base leans it).",
                    f.summary(),
                    f.feet
                        .iter()
                        .map(ohl_structure_loads::PlacedFoot::describe)
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                Tone::Info,
            ));
        }
        // The placed structure's legs chosen one by one (line-values
        // version 12, decided 2026-12-13): the Results model them, as the
        // line's checks do.
        if let Some(legs) = info.legs_note() {
            out.push((legs_chosen_here(&id, &legs), Tone::Info));
        }
        // What the line says is not sent or not checked (2026-11-14: a
        // library case that does not compute, cases of the groups not in
        // the library), its groups and the local conditions: each a line
        // of its own, never only in the note.
        for part in info.note.as_deref().unwrap_or("").split(" · ") {
            if part.starts_with("NOT ") {
                out.push((part.to_owned(), Tone::Warn));
            } else if part.starts_with(ohl_structure_link::GROUPS)
                || part.starts_with(ohl_structure_link::WITH_LOCAL)
                || part.starts_with("RENAMED")
            {
                out.push((part.to_owned(), Tone::Info));
            }
        }
        // An extra case taking the line forces of a case the line does not
        // send (2026-11-15: a weather case once sent on its own, a library
        // case its groups do not take): said, never run silently without
        // them.
        out.extend(
            self.unsent_line_forces()
                .into_iter()
                .map(|t| (t, Tone::Warn)),
        );
        // An older line-values file with unfactored weather cases run as
        // cases of their own: said (the line no longer sends them).
        let weather: Vec<&str> = info
            .cases
            .iter()
            .filter(|c| info.source(c) == ohl_structure_loads::CaseSource::WeatherCase)
            .map(String::as_str)
            .collect();
        if !weather.is_empty() {
            out.push((
                format!(
                    "Older line values: {} unfactored weather case(s) sent on their own ({}) run \
                     as cases, every factor 1 — not a design check, their wind on the body \
                     without drag or shielding: NOT ON THE SAFE SIDE. The line no longer sends \
                     them (2026-11-15): open {id} again from OHL-Design (Open in \
                     OHL-Structure…) to get its library cases.",
                    weather.len(),
                    weather.join(", ")
                ),
                Tone::Warn,
            ));
        }
        // Typed values on no row: not run.
        let stray = self.stray();
        if !stray.is_empty() {
            let mut cases: Vec<&str> = Vec::new();
            for o in stray {
                if !cases.contains(&o.case.as_str()) {
                    cases.push(&o.case);
                }
            }
            out.push((
                format!(
                    "{} typed value(s) of case(s) {} on no row of the table: NOT RUN — move them \
                     to their case (Load table).",
                    stray.len(),
                    cases.join(", ")
                ),
                Tone::Warn,
            ));
        }
        let without: Vec<&str> = info
            .cases
            .iter()
            .filter(|c| !values.values.iter().any(|v| &v.case == *c))
            .map(String::as_str)
            .collect();
        if !without.is_empty() {
            out.push((
                format!(
                    "No values in case(s) {}: the line's sections there are not solved in that \
                     case (solve the line again in OHL-Design).",
                    without.join(", ")
                ),
                Tone::Warn,
            ));
        }
        // Cases whose values lack a wire not solved: incomplete.
        for case in info.incomplete_cases() {
            let wires: Vec<String> = info
                .missing_in(case)
                .map(ohl_structure_loads::MissingWire::describe)
                .collect();
            out.push((
                format!(
                    "Case {case} incomplete: {} — the line's forces at {id} lack its wires, \
                     the values (and the results of the case) are too low; not checked.",
                    wires.join("; ")
                ),
                Tone::Warn,
            ));
        }
        out
    }
}

impl LoadCasesTab {
    /// The structure's own load cases taking the line forces of a case
    /// the line does not send (none: opened alone, nothing sent), each in
    /// words: since 2026-11-15 the line sends the structure's library
    /// cases only (the weather cases once sent on their own are gone).
    /// Such line forces get no value: their rows are left out of the run,
    /// NOT ON THE SAFE SIDE — said in the status block.
    pub fn unsent_line_forces(&self) -> Vec<String> {
        let Some(info) = &self.info else {
            return Vec::new();
        };
        if info.values.values.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for r in self.recipes().unwrap_or(&[]) {
            let mut gone: Vec<&str> = Vec::new();
            for l in &r.line {
                if !l.result.is_empty()
                    && !info.cases.contains(&l.result)
                    && !gone.contains(&l.result.as_str())
                {
                    gone.push(&l.result);
                }
            }
            if !gone.is_empty() {
                out.push(format!(
                    "Case {} takes the line forces of {}, which the line does not send: their \
                     rows have no value and are left out of the run — NOT ON THE SAFE SIDE: \
                     their loads are missing, so the usage is too low. \
                     Since 2026-11-15 the line sends this structure's library cases only (the \
                     weather cases once sent on their own are gone): pick one of them in its 1. \
                     line forces ({}).",
                    r.name,
                    gone.iter()
                        .map(|g| format!("\"{g}\""))
                        .collect::<Vec<_>>()
                        .join(", "),
                    if info.cases.is_empty() {
                        "none is sent".to_owned()
                    } else {
                        info.cases.join(", ")
                    }
                ));
            }
        }
        out
    }
}

impl StructureApp {
    /// The status block at the top of the load panels: what the line gave
    /// or why not; the cases stored from the line.
    pub fn line_status_ui(&mut self, ui: &mut egui::Ui) {
        let mut lines = self.loads.line_status();
        // Opened on its own: one short line that may be closed (its ×),
        // the whole sentence on hover (UI review step 1,
        // 2026-10-26).
        if let [(text, Tone::Info)] = lines.as_slice()
            && text.starts_with(NO_LINE_VALUES)
        {
            let text = text.clone();
            lines.clear();
            if !self.line_notice_closed {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{NO_LINE_VALUES} (opened on its own)")).weak(),
                    )
                    .on_hover_text(&text);
                    if ui
                        .small_button("\u{00d7}")
                        .on_hover_text(
                            "Hide this line (Store in the structure file… still says why on \
                             hover)",
                        )
                        .clicked()
                    {
                        self.line_notice_closed = true;
                    }
                });
            }
        }
        if let Some(f) = &self.file {
            let stored: Vec<String> = edit::load_cases(f.doc())
                .iter()
                .filter(|c| c.get("description").starts_with(STORED_FROM_LINE))
                .map(|c| c.get("name").to_owned())
                .collect();
            if !stored.is_empty() {
                lines.push((
                    format!(
                        "Stored in this file from the line: {} (as they were when stored).",
                        stored.join(", ")
                    ),
                    Tone::Info,
                ));
            }
        }
        if lines.is_empty() {
            return;
        }
        let worst = if lines.iter().any(|l| l.1 == Tone::Warn) {
            Tone::Warn
        } else if lines.iter().any(|l| l.1 == Tone::Good) {
            Tone::Good
        } else {
            Tone::Info
        };
        let stroke = match worst {
            Tone::Warn => egui::Color32::from_rgb(255, 170, 60),
            Tone::Good => egui::Color32::from_rgb(110, 200, 120),
            Tone::Info => ui.visuals().widgets.noninteractive.bg_stroke.color,
        };
        egui::Frame::group(ui.style())
            .stroke(egui::Stroke::new(1.5, stroke))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (text, tone) in lines {
                    let t = egui::RichText::new(text).strong();
                    match tone {
                        Tone::Warn => ui.colored_label(ui.visuals().warn_fg_color, t),
                        _ => ui.label(t),
                    };
                }
            });
    }

    /// Loads › Add a load case (+ Case).
    /// Typed values that land on no row (2026-11-14): said in the warning
    /// colour, per case, each with **Move to** a case of the table, **Make
    /// it a load case** (a case of that name holding only typed values) and
    /// **Take back**. Not run until moved.
    fn stray_ui(&mut self, ui: &mut egui::Ui) {
        let stray = self.loads.stray().to_vec();
        if stray.is_empty() {
            return;
        }
        let table: Vec<String> = self
            .loads
            .table()
            .cases()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let mut cases: Vec<&str> = Vec::new();
        for o in &stray {
            if !cases.contains(&o.case.as_str()) {
                cases.push(&o.case);
            }
        }
        let (mut moved, mut made, mut dropped) = (None, None, None);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "{} typed value(s) on no row of the table — NOT RUN. Their case was renamed \
                     or is gone since they were typed (renamed in the line's library, or called \
                     \"<name> (library)\" since an extra case took its name): move them to the \
                     case they belong to.",
                    stray.len()
                ),
            );
            for c in &cases {
                let of: Vec<&Override> = stray.iter().filter(|o| o.case == *c).collect();
                let mut places: Vec<&str> = of.iter().map(|o| o.label.as_str()).collect();
                places.dedup();
                let more = places.len() > 6;
                places.truncate(6);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{c}: {} value(s) at {}{}",
                        of.len(),
                        places.join(", "),
                        if more { ", …" } else { "" }
                    ));
                    let key = egui::Id::new(("stray-move-to", *c));
                    let mut to: String = ui
                        .data(|d| d.get_temp::<String>(key))
                        .filter(|t| table.contains(t))
                        .unwrap_or_else(|| table.first().cloned().unwrap_or_default());
                    egui::ComboBox::from_id_salt(("stray-to", *c))
                        .selected_text(to.clone())
                        .show_ui(ui, |ui| {
                            for t in &table {
                                ui.selectable_value(&mut to, t.clone(), t);
                            }
                        });
                    ui.data_mut(|d| d.insert_temp(key, to.clone()));
                    if ui
                        .add_enabled(!to.is_empty(), egui::Button::new("Move"))
                        .on_hover_text(
                            "These typed values to the case chosen: those typed over one of its \
                             rows replace it (saved with the typed values)",
                        )
                        .clicked()
                    {
                        moved = Some(((*c).to_owned(), to.clone()));
                    }
                    if !table.iter().any(|t| t == c)
                        && ui
                            .button("Make it a load case")
                            .on_hover_text(
                                "A load case of this name in the structure file, holding only \
                                 these typed values (e.g. a client's load tree); one undo step",
                            )
                            .clicked()
                    {
                        made = Some((*c).to_owned());
                    }
                    if ui
                        .button("Take back")
                        .on_hover_text("Delete these typed values")
                        .clicked()
                    {
                        dropped = Some((*c).to_owned());
                    }
                });
            }
        });
        if let Some((from, to)) = moved {
            let n = self.loads.move_stray(&from, &to);
            self.message = Some((
                format!("{n} typed value(s) moved from \"{from}\" to \"{to}\""),
                false,
            ));
        }
        if let Some(c) = made
            && let Some(f) = &mut self.file
        {
            f.edit(&format!("add load case {c}"), |doc, _| {
                edit::add_load_case(doc, &c)
            });
            self.message = Some((
                format!("load case \"{c}\" added for its typed values"),
                false,
            ));
        }
        if let Some(c) = dropped {
            self.loads.drop_stray(&c);
            self.message = Some((format!("typed values of \"{c}\" taken back"), false));
        }
    }

    pub fn add_case(&mut self) {
        let Some(f) = &mut self.file else {
            return;
        };
        let (k, name) = f.edit("add load case", |doc, _| edit::add_load_case(doc, "case 1"));
        self.loads.recipe = k;
        self.loads.shown = Some(name.clone());
        self.message = Some((format!("added load case \"{name}\""), false));
    }

    /// Loads › Take the line's load cases: one load case
    /// per line result (a case of that name there already is left as it
    /// is), its line forces at every point, every factor 1, and, on a
    /// structure with members, the wind on the body at the pressure of
    /// the result's weather case from its side, factor 1, when it has
    /// wind (one edit).
    pub fn take_line_cases(&mut self) {
        let results: Vec<String> = self.loads.line_cases().into_iter().map(|c| c.1).collect();
        let Some(f) = &mut self.file else {
            return;
        };
        if results.is_empty() {
            self.message = Some(("the line gives no line result".into(), true));
            return;
        }
        let members = !f.structure().members.is_empty() || f.structure().model.is_some();
        let taken: Vec<String> = edit::load_cases(f.doc())
            .iter()
            .map(|c| c.get("name").to_owned())
            .collect();
        let mut cases = Vec::new();
        for r in results.iter().filter(|r| !taken.contains(r)) {
            let mut c = LoadCaseRecipe::new(r);
            c.description = format!("the line result {r} as it is, every factor 1");
            c.line.push(ohl_structure_loads::LineForces::new(r));
            if let Some(w) = self.loads.line.structure_wind(r)
                && members
                && w.pressure > 0.0
            {
                c.structure = Some(ohl_structure_loads::OwnLoads {
                    wind: vec![ohl_structure_loads::BodyWindLoad {
                        // Blowing to the right: from the left.
                        from: if w.towards == ohl_structure_loads::Direction::Right {
                            ohl_structure_loads::WindFrom::Left
                        } else {
                            ohl_structure_loads::WindFrom::Right
                        },
                        pressure: None,
                        pressure_of: Some(r.clone()),
                        factor: 1.0,
                        ..ohl_structure_loads::BodyWindLoad::new(
                            ohl_structure_loads::WindFrom::Left,
                        )
                    }],
                    ..Default::default()
                });
            }
            cases.push(c);
        }
        let written: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
        if !cases.is_empty() {
            let text = StructureLoadCases::new("", cases).to_toml();
            if let Err(e) = f.edit("take the line's load cases", |doc, _| {
                edit::merge_load_cases(doc, &text)
            }) {
                self.message = Some((e, true));
                return;
            }
        }
        self.message = Some(if written.is_empty() {
            (
                "every line result has a load case of its name already".into(),
                true,
            )
        } else {
            (
                format!("load cases taken from the line: {}", written.join(", ")),
                false,
            )
        });
    }

    /// Import recipes…: a file chosen.
    pub fn import_recipes_dialog(&mut self) {
        let Some(f) = &mut self.file else {
            return;
        };
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Structure load cases", &["ohlslc", "csv"])
            .pick_file()
        {
            self.message = Some(match import_recipes(f, &p) {
                Ok((a, r)) => (
                    format!("imported {a} new and {r} replaced load case(s)"),
                    false,
                ),
                Err(e) => (e, true),
            });
        }
    }

    /// Export recipes…: where chosen.
    pub fn export_recipes_dialog(&mut self) {
        let Some(f) = &self.file else {
            return;
        };
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Structure load cases", &["ohlslc"])
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("{}.ohlslc", f.structure().id))
            .save_file()
        {
            self.message = Some(match export_recipes(f, &p) {
                Ok(()) => (format!("written {}", p.display()), false),
                Err(e) => (e, true),
            });
        }
    }

    /// Import table…: a CSV chosen.
    pub fn import_table_dialog(&mut self) {
        let Some(f) = &self.file else {
            return;
        };
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .pick_file()
        {
            self.message = Some(match self.loads.import_table(f, &p) {
                Ok(n) => (
                    format!("imported {}: {n} typed value(s)", p.display()),
                    false,
                ),
                Err(e) => (e, true),
            });
        }
    }

    /// Export table…: where chosen.
    pub fn export_table_dialog(&mut self) {
        let Some(f) = &self.file else {
            return;
        };
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("{}-loads.csv", f.structure().id))
            .save_file()
        {
            self.message = Some(match self.loads.export_table(&p) {
                Ok(()) => (format!("written {}", p.display()), false),
                Err(e) => (e, true),
            });
        }
    }

    /// Store in the structure file…: the window, every line case ticked.
    pub fn open_store(&mut self) {
        if let Some(f) = &self.file {
            self.loads.refresh(f);
        }
        self.loads.store = Some(StoreForm {
            cases: self
                .loads
                .line_cases()
                .into_iter()
                .map(|(n, c)| (n, c, true))
                .collect(),
            replace: Vec::new(),
        });
    }

    /// Stores the line's cases `chosen` (line case names) in the
    /// structure file as cases of given values: the table's forces of
    /// each (values typed over them included), a case of the same name
    /// replaced (one edit). How many were added and replaced.
    pub fn store_line_cases(&mut self, chosen: &[String]) -> Result<(usize, usize), String> {
        let Some(f) = &mut self.file else {
            return Err("no structure open".into());
        };
        self.loads.refresh(f);
        let line = self
            .loads
            .info
            .as_ref()
            .map(|i| i.line.clone())
            .unwrap_or_default();
        let place = self.loads.placed.clone().unwrap_or_default();
        let today = date(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64),
        );
        let cases: Vec<edit::GivenCase> = self
            .loads
            .line_cases()
            .into_iter()
            .filter(|(_, c)| chosen.contains(c))
            .map(|(name, c)| edit::GivenCase {
                name: c.clone(),
                line_case: c.clone(),
                description: format!(
                    "{STORED_FROM_LINE} {line}, placed structure {place}, on {today}: its \
                     forces at each point (as the line computed them)"
                ),
                forces: self
                    .loads
                    .table()
                    .case(&name)
                    .filter(|r| r.load.is_none() && r.at == At::Point && r.missing.is_none())
                    .map(|r| (r.label.clone(), r.force))
                    .collect(),
                // The line case's wind on the body, as the run takes it.
                wind: self
                    .loads
                    .run_recipes()
                    .iter()
                    .filter(|r| r.name == name && r.description == LINE_WIND_NOTE)
                    .flat_map(|r| &r.loads)
                    .find_map(|l| Some((l.pressure?, l.direction?.as_str().to_owned()))),
            })
            .collect();
        if cases.is_empty() {
            return Err("no line case chosen".into());
        }
        let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
        let r = f.edit(
            &format!("store {} from the line", names.join(", ")),
            |doc, _| edit::store_given_cases(doc, &cases),
        );
        self.message = Some(match &r {
            Ok((a, rep)) => (
                format!(
                    "stored in the structure file: {} ({a} new, {rep} replaced) — save to keep \
                     them",
                    names.join(", ")
                ),
                false,
            ),
            Err(e) => (e.clone(), true),
        });
        r
    }

    /// The "Store in the structure file" window: a tick per line case,
    /// Store (a stored case of the same name: asks first).
    pub(crate) fn store_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.loads.store.take() else {
            return;
        };
        let existing: Vec<String> = self
            .file
            .as_ref()
            .map(|f| {
                edit::load_cases(f.doc())
                    .iter()
                    .map(|c| c.get("name").to_owned())
                    .collect()
            })
            .unwrap_or_default();
        let mut open = true;
        let mut store: Option<Vec<String>> = None;
        egui::Window::new("Store in the structure file")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Store in the structure file", STORE_GUIDE);
                ui.label(
                    "The line's cases ticked are written into the structure file as load cases \
                     of given values (a value and direction per point and component): the file \
                     then has these forces without the line. One undo step; Save keeps them.",
                );
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .id_salt("store-cases")
                    .show(ui, |ui| {
                        for (name, case, on) in &mut form.cases {
                            let label = if existing.contains(case) {
                                format!("{name} (replaces the case {case} of the file)")
                            } else {
                                name.clone()
                            };
                            ui.checkbox(on, label);
                        }
                    });
                let chosen: Vec<String> = form
                    .cases
                    .iter()
                    .filter(|c| c.2)
                    .map(|c| c.1.clone())
                    .collect();
                let replaced: Vec<String> = chosen
                    .iter()
                    .filter(|c| existing.contains(c))
                    .cloned()
                    .collect();
                if !form.replace.is_empty() && form.replace != replaced {
                    form.replace.clear();
                }
                if form.replace.is_empty() {
                    if ui
                        .add_enabled(!chosen.is_empty(), egui::Button::new("Store"))
                        .on_disabled_hover_text("Tick a case")
                        .clicked()
                    {
                        if replaced.is_empty() {
                            store = Some(chosen);
                        } else {
                            form.replace = replaced;
                        }
                    }
                } else {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!(
                            "The file has cases of these names: {}. Replace them?",
                            form.replace.join(", ")
                        ),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Replace and store").clicked() {
                            store = Some(chosen.clone());
                        }
                        if ui.button("Cancel").clicked() {
                            form.replace.clear();
                        }
                    });
                }
            });
        if let Some(chosen) = store {
            let _ = self.store_line_cases(&chosen);
            return;
        }
        if open {
            self.loads.store = Some(form);
        }
    }
}

#[cfg(test)]
mod line_rows_tests {
    use ohl_structure_loads::{LinePoint, LineValue};

    use super::*;

    /// Two line cases at two points: a row each, factored where the line
    /// factors; a line case named as a recipe is called "(line)"; a case
    /// with a wire not solved is marked incomplete on its rows.
    #[test]
    fn the_line_forces_are_rows() {
        let mut line = LineValues::default();
        for (label, set) in [("A1", 1), ("A11", 11)] {
            line.points.push(LinePoint {
                label: label.into(),
                sets: vec![set],
                phases: vec!["L1".into()],
            });
            for (case, q, v) in [
                ("wind", LineQuantity::TransverseFactored, 1500.0),
                ("wind", LineQuantity::Transverse, 1000.0),
                ("ice", LineQuantity::Vertical, 8000.0),
            ] {
                line.values.push(LineValue {
                    case: case.into(),
                    point: Some(label.into()),
                    set: None,
                    quantity: q,
                    value: v,
                });
            }
        }
        let order = ["ice".to_owned(), "wind".to_owned(), "none".to_owned()];
        let missing = [MissingWire {
            case: "ice".into(),
            kind: "section".into(),
            id: "S12".into(),
            reason: "did not converge".into(),
        }];
        let (t, names) = line_rows(&line, &order, &["wind".to_owned()], &missing);
        assert_eq!(
            names,
            [
                ("ice".to_owned(), "ice".to_owned()),
                ("wind (line)".to_owned(), "wind".to_owned())
            ]
        );
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.rows[0].force, [0.0, 0.0, 8000.0]);
        assert_eq!(t.rows[0].source, Source::Line);
        assert!(t.rows[0].note.contains("unfactored"), "{}", t.rows[0].note);
        // The ice case lacks S12: its rows say so first; wind's not.
        assert!(
            t.rows[0].note.starts_with("incomplete: S12 not solved; "),
            "{}",
            t.rows[0].note
        );
        assert!(!t.rows[3].note.contains("incomplete"));
        assert_eq!(t.rows[3].case, "wind (line)");
        assert_eq!(t.rows[3].label, "A11");
        assert_eq!(t.rows[3].force, [1500.0, 0.0, 0.0]);
        assert!(t.rows[3].note.contains("sets 11; phases L1; factored"));
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_792_195_200), "2026-10-17");
    }

    /// The line cases' wind on the body (invented: wind 600 Pa × 1.4 to
    /// −x, still air 0 Pa): a recipe for the windy case only, under its
    /// name in the table, taking `structure_wind_factored` on every
    /// member; resolved for a run, its pressure is 600 × 1.4 = 840 Pa to
    /// −x.
    /// The line's calculation level said (plan of 2026-11-15, phase 5):
    /// "Line forces from a level 3 solve" when a case of the file was
    /// solved at level 3, else from a level 2 solve (rigid).
    #[test]
    fn the_line_status_says_the_calculation_level() {
        let mut v = PlacedValues::pending("T2", "line", "type-02", "");
        v.note = None;
        v.values.points.push(LinePoint {
            label: "A1".into(),
            sets: vec![1],
            phases: vec!["L1".into()],
        });
        for case in ["wind (rigid)", "wind (level 3)"] {
            v.cases.push(case.into());
            v.values.values.push(LineValue {
                case: case.into(),
                point: Some("A1".into()),
                set: None,
                quantity: LineQuantity::Transverse,
                value: 1000.0,
            });
        }
        let said = |v: &PlacedValues| {
            let mut tab = LoadCasesTab::default();
            tab.set_line_values(v.clone());
            tab.line_status()
                .into_iter()
                .map(|(t, _)| t)
                .collect::<Vec<_>>()
                .join("\n")
        };
        let rigid = said(&v);
        assert!(
            rigid.contains("Line forces from a level 2 solve"),
            "{rigid}"
        );
        v.levels = vec![2, 3];
        let three = said(&v);
        assert!(
            three.contains("Line forces from a level 3 solve"),
            "{three}"
        );
        assert!(
            three.contains("1 case(s) from the level-3 solve"),
            "{three}"
        );
        v.levels = vec![2, 4];
        let four = said(&v);
        assert!(
            four.contains("Line forces from a level 4 solve")
                && four.contains("1 case(s) from the level-4 solve"),
            "{four}"
        );
    }

    #[test]
    fn the_line_cases_wind_on_the_body_is_a_case_of_its_own() {
        use ohl_structure_loads::{CaseWind, Direction};
        let mut line = LineValues::default();
        for (case, pressure) in [("wind", 600.0), ("everyday", 0.0)] {
            line.structure_wind.push(CaseWind {
                case: case.into(),
                pressure,
                factor: 1.4,
                towards: Direction::Left,
                origin: String::new(),
                from_deg: None,
            });
        }
        let cases = [
            ("wind (line)".to_owned(), "wind".to_owned()),
            ("everyday".to_owned(), "everyday".to_owned()),
        ];
        let r = line_wind_recipes(&cases, &line);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].name, "wind (line)");
        assert_eq!(r[0].line_case.as_deref(), Some("wind"));
        assert_eq!((r[0].strength, r[0].self_weight), (1.0, 1.0));
        let l = &r[0].loads[0];
        assert_eq!(l.what, Some(LineQuantity::StructureWindFactored));
        assert_eq!(l.members, Some(Pick::All));
        let resolved = resolve_line_pressures(&r, &line);
        let l = &resolved[0].loads[0];
        assert!((l.pressure.unwrap() - 840.0).abs() < 1e-9);
        assert_eq!(l.direction, Some(Direction::Left));
    }
}
