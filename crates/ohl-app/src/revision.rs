// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Results out of date: what a result computed on demand (vegetation and
//! danger trees, as-built wires, vertical and radial clearances,
//! galloping, distance between conductors, structure loads, thermal
//! rating, costs, spotting) was computed from, compared with the model
//! now.
//!
//! A [`Revision`] names the state of what results are computed from:
//!
//! - **the line**: a hash of the line as solved (structures with their
//!   types, sections, wires, jumpers, settings — the calculation option
//!   of the ice and wind per stretched or unstretched metre apart, named
//!   on its own when it changes), the wire library, the
//!   weather cases (the wind side shown left out: a view setting) and the
//!   project's library files (rules, galloping and phase distance files,
//!   costs, structure and section libraries …) — not what the structures
//!   stand on, their foundations and grounds: no result here is computed
//!   from them;
//! - **the points**: a hash of the cloud's points as a set (the sum of a
//!   hash of each stored point: a change adds the new point's and takes
//!   off the old one's), and what their classes mean (the roles and
//!   survey codes of the class scheme in use);
//! - **the ground**: the ground surface (a new number whenever another
//!   surface is used; of a ground made from the cloud the hash of its
//!   ground points and which classes are the ground). It is that of the
//!   ground the model is to have: a result is out of date from the change
//!   of the points on, not only once their ground is made (2026-12-28).
//!
//! The revision is a hash of content, not a count of edits: an undo back
//! to the state a result was computed from gives the same revision, and
//! the result is no longer out of date (it is exactly what a new run would
//! give). A view setting (camera, layers, weather case or wind side shown,
//! classes hidden) changes none of them.
//!
//! Besides the model a result is computed from what its window was set to
//! ([`Asked`], 2026-12-24): the rules, the scope, the weather cases, the
//! limits typed. A setting that changes only what is shown is not in it.
//!
//! Each result keeps the revision it was computed from and what it was
//! asked ([`Stamp`]); its window compares both with the model's
//! ([`Model::revision`]) and its own as it is drawn and shows a banner with
//! **Run again** ([`banner`]); layers drawn from it are dimmed. Nothing is
//! run again by itself and no result is dropped.

use std::cell::Cell;
use std::hash::{Hash, Hasher};

use eframe::egui;

use crate::model::Model;

/// The state of what results are computed from (hashes; see the module).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Revision {
    /// The line, its weather cases and library files.
    pub line: u64,
    /// The point cloud's points.
    pub points: u64,
    /// What the classes of the points mean: their roles in the class
    /// scheme and the survey codes mapped to them (2026-12-24). Not their
    /// names and colours.
    pub classes: u64,
    /// The ground surface.
    pub ground: u64,
    /// Per what metre the ice and wind were carried (Project › Criteria ›
    /// Calculation options, 2026-10-21): part of the line, said on its own.
    pub loads_per: ohl_line::LoadsPer,
}

/// What a result is computed from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Uses {
    /// The line.
    pub line: bool,
    /// The point cloud.
    pub points: bool,
    /// The ground surface.
    pub ground: bool,
}

impl Uses {
    /// The line only.
    pub const LINE: Uses = Uses {
        line: true,
        points: false,
        ground: false,
    };
    /// The line and the ground.
    pub const LINE_GROUND: Uses = Uses {
        line: true,
        points: false,
        ground: true,
    };
    /// The line and the points.
    pub const LINE_POINTS: Uses = Uses {
        line: true,
        points: true,
        ground: false,
    };
    /// The line, the points and the ground.
    pub const ALL: Uses = Uses {
        line: true,
        points: true,
        ground: true,
    };
}

impl Revision {
    /// What of `uses` differs in `now`, in words ("the line and the LiDAR
    /// points"); `None`: nothing.
    pub fn changed(&self, now: &Revision, uses: Uses) -> Option<String> {
        in_words(self.changes(now, uses))
    }

    /// What of `uses` differs in `now`, each in words.
    fn changes(&self, now: &Revision, uses: Uses) -> Vec<String> {
        let mut what = Vec::new();
        if uses.line && self.line != now.line {
            what.push("the line".to_owned());
        }
        if uses.line && self.loads_per != now.loads_per {
            what.push(format!(
                "the calculation options (now {})",
                now.loads_per.describe()
            ));
        }
        if uses.points && self.points != now.points {
            what.push("the LiDAR points".to_owned());
        }
        if uses.points && self.classes != now.classes {
            what.push("the classes of the points".to_owned());
        }
        if uses.ground && self.ground != now.ground {
            what.push("the ground".to_owned());
        }
        what
    }
}

/// "a", "a and b", "a, b and c"; none of nothing.
pub(crate) fn in_words(what: Vec<String>) -> Option<String> {
    match what.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        [first @ .., last] => Some(format!("{} and {last}", first.join(", "))),
    }
}

/// What a run was asked besides the model: each setting of its window that
/// the result depends on, by its words ("the rules") and a hash of its
/// value. A window writes it in one function (`asked`), taken when a run
/// starts and again as the result is shown.
///
/// - A setting left out makes a result look current that is not. Where it
///   is not clear whether a setting changes the result, it is in.
/// - A setting that changes only what is shown (a column, a colour, the
///   row picked) is left out, which is said at the field.
/// - A weather case goes in by its name: its place in the list changes
///   with the list, its content is the line's.
/// - The routes worked on are not in it: every result says itself which
///   part of the line it covers ([`crate::run_on`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked(Vec<(&'static str, Part)>);

/// One setting of an [`Asked`].
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    /// Another value: another result.
    Same(u64),
    /// Each of these was asked: with fewer of them now, the result still
    /// holds them all.
    Among(std::collections::BTreeSet<u64>),
}

impl Part {
    /// Whether a result made with `self` answers what `now` asks.
    fn answers(&self, now: &Part) -> bool {
        match (self, now) {
            (Part::Among(was), Part::Among(now)) => now.is_subset(was),
            _ => self == now,
        }
    }
}

impl Asked {
    /// Nothing but the model: a window with nothing to set.
    pub fn nothing() -> Self {
        Self::default()
    }

    /// And `value`, called `what` in "Out of date: `what` changed".
    pub fn the(mut self, what: &'static str, value: &impl std::fmt::Debug) -> Self {
        debug_assert!(
            self.0.iter().all(|p| p.0 != what),
            "\"{what}\" twice: the second would not be compared"
        );
        self.0.push((what, Part::Same(hash_debug(value))));
        self
    }

    /// And each of `values` (the levels drawn): one taken out leaves the
    /// result as it is, another one needs a run.
    pub fn each_of<T: std::fmt::Debug>(
        mut self,
        what: &'static str,
        values: impl IntoIterator<Item = T>,
    ) -> Self {
        let set = values.into_iter().map(|v| hash_debug(&v)).collect();
        self.0.push((what, Part::Among(set)));
        self
    }

    /// What `now` asks that a result made with `self` does not answer,
    /// each in words: another value, or asked in only one of the two.
    pub(crate) fn changes(&self, now: &Asked) -> Vec<String> {
        let of = |a: &Asked, what: &str| a.0.iter().find(|p| p.0 == what).map(|p| p.1.clone());
        let mut what: Vec<String> = Vec::new();
        for (w, _) in now.0.iter().chain(&self.0) {
            let same = match (of(self, w), of(now, w)) {
                (Some(was), Some(now)) => was.answers(&now),
                _ => false,
            };
            if !same && !what.iter().any(|x| x == w) {
                what.push((*w).to_owned());
            }
        }
        what
    }
}

/// The names of the weather cases `cases` (indices of the model's), for
/// [`Asked::the`].
pub fn case_names(model: &Model, cases: impl IntoIterator<Item = usize>) -> Vec<String> {
    let mut names: Vec<String> = cases
        .into_iter()
        .map(|k| {
            model
                .cases
                .get(k)
                .map_or_else(|| format!("no case {k}"), |c| c.case.name.clone())
        })
        .collect();
    // (The order they were ticked in changes nothing.)
    names.sort();
    names
}

/// The revision a result was computed from and what it was asked: taken
/// when its run starts, kept with the result when it arrives.
///
/// Saved results record the calculation option of the ice and wind
/// ([`Stamp::loads_per`]) with their parameters (`loads_per`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stamp {
    pending: Option<(Revision, Asked)>,
    from: Option<(Revision, Asked)>,
}

impl Stamp {
    /// A run starts on the model at revision `now`, its window set to
    /// `asked`.
    pub fn started(&mut self, now: Revision, asked: Asked) {
        self.pending = Some((now, asked));
    }

    /// Its result arrived: it was computed from what there was at the start.
    pub fn arrived(&mut self) {
        if let Some(p) = self.pending.take() {
            self.from = Some(p);
        }
    }

    /// The result shown was computed at revision `now` with `asked` (a
    /// saved one read unchanged since: tracked from now on).
    pub fn set(&mut self, now: Revision, asked: Asked) {
        self.pending = None;
        self.from = Some((now, asked));
    }

    /// The revision the result shown was computed from.
    #[cfg(test)]
    pub fn from(&self) -> Option<Revision> {
        self.from.as_ref().map(|f| f.0)
    }

    /// Per what metre the ice and wind were carried in the run shown: its
    /// revision's, else (a saved report read back) the line's now.
    pub fn loads_per(&self, model: &Model) -> ohl_line::LoadsPer {
        self.from
            .as_ref()
            .map_or(model.line.solver.loads_per, |r| r.0.loads_per)
    }

    /// What of `uses`, or of what the window is set to (`asked`, taken
    /// only with a result), changed since the result was computed
    /// (`None`: nothing, or no result).
    pub fn out_of_date(
        &self,
        model: &Model,
        uses: Uses,
        asked: impl FnOnce() -> Asked,
    ) -> Option<String> {
        let (from, was) = self.from.as_ref()?;
        let mut what = from.changes(&model.revision(), uses);
        what.extend(was.changes(&asked()));
        in_words(what)
    }
}

/// The revision a saved run shown is tracked from: the model's now, with
/// the run's own calculation option of the ice and wind when it recorded
/// one (`loads_per`, 2026-10-21) — so that it is saved again as it was
/// computed.
pub fn saved_revision(parameters: &serde_json::Value, model: &Model) -> Revision {
    let mut now = model.revision();
    if let Some(p) = parameters
        .get("loads_per")
        .and_then(serde_json::Value::as_str)
        .and_then(ohl_line::LoadsPer::parse)
    {
        now.loads_per = p;
    }
    now
}

/// A saved run's calculation option of the ice and wind (its parameter
/// `loads_per`, 2026-10-21) when it differs from the line's now, in words
/// as [`Revision::changed`] says it; `None` when the same, or not
/// recorded (runs saved before).
pub fn saved_loads_per_changed(parameters: &serde_json::Value, model: &Model) -> Option<String> {
    let saved = parameters
        .get("loads_per")
        .and_then(serde_json::Value::as_str)
        .and_then(ohl_line::LoadsPer::parse)?;
    let now = model.line.solver.loads_per;
    (saved != now).then(|| format!("the calculation options (now {})", now.describe()))
}

/// A run out of date is not kept in the performed checks: it would be
/// saved with the state of the line and the settings of now, and read back
/// as if it had been computed from them.
pub fn refuse_to_save(out_of_date: Option<String>) -> Result<(), String> {
    match out_of_date {
        Some(what) => Err(format!(
            "not saved: {what} changed since this run; run it again first"
        )),
        None => Ok(()),
    }
}

/// The banner of a result out of date: what changed since it was computed,
/// and **Run again** (greyed while `can_run` is false, e.g. a run under
/// way, and while the ground is still being made, with the reason beside
/// it: [`crate::check_ui::ground_waits`]). True when Run again was clicked.
pub fn banner(ui: &mut egui::Ui, what: &str, can_run: bool) -> bool {
    let ground = crate::check_ui::ground_waits(ui.ctx());
    let warn = ui.visuals().warn_fg_color;
    let mut again = false;
    egui::Frame::new()
        .fill(warn.gamma_multiply(0.12))
        .stroke(egui::Stroke::new(1.0, warn.gamma_multiply(0.6)))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .corner_radius(3.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    warn,
                    egui::RichText::new(format!(
                        "Out of date: {what} changed since this run. The results below are \
                         those of the run (layers drawn from them are dimmed)."
                    ))
                    .strong(),
                );
                again = ui
                    .add_enabled(can_run && ground.is_none(), egui::Button::new("Run again"))
                    .on_hover_text("Compute it again from the model as it is now")
                    .clicked();
                if let Some(why) = &ground {
                    ui.colored_label(
                        warn,
                        egui::RichText::new(format!("Before Run again: {why}")).small(),
                    );
                }
            });
        });
    again
}

/// A colour of a layer drawn from a result out of date: greyed and
/// faded (unchanged when `stale` is false).
pub fn dimmed(c: [u8; 4], stale: bool) -> [u8; 4] {
    if !stale {
        return c;
    }
    let grey = |v: u8| ((u16::from(v) + 140) / 2) as u8;
    [
        grey(c[0]),
        grey(c[1]),
        grey(c[2]),
        (u16::from(c[3]) * 2 / 5) as u8,
    ]
}

/// [`dimmed`] for egui.
pub fn dimmed32(c: egui::Color32, stale: bool) -> egui::Color32 {
    let [r, g, b, a] = dimmed([c.r(), c.g(), c.b(), c.a()], stale);
    egui::Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Every frame: the layers drawn from results (vegetation and danger
/// trees with the isoclearance lines, the clearance violations of a
/// clearance window or of the Clearances window, the pairs of the distances
/// between conductors, the structures by usage) dimmed or marked while their
/// result is out of date.
pub fn frame(r: &mut crate::app::Ready) {
    use crate::scene::Layer;
    let veg = r.vegetation.out_of_date(&r.model).is_some();
    if r.view3d.vegetation.stale != veg {
        r.view3d.vegetation.stale = veg;
        r.plan.vegetation.stale = veg;
        r.profile.vegetation.stale = veg;
        r.view3d.dirty.extend(crate::vegetation::LAYERS);
    }
    let safety = r.safety_volume.out_of_date(&r.model).is_some();
    if r.view3d.safety_volume.stale != safety {
        r.view3d.safety_volume.stale = safety;
        r.plan.safety_volume.stale = safety;
        r.view3d.dirty.insert(Layer::SafetyVolume);
    }
    let marks = match r.marks_from {
        crate::app::MarksFrom::Clearances => {
            r.clearances.stale && !r.clearances.running() && r.clearances.report.is_some()
        }
        crate::app::MarksFrom::Zone(ohl_clearance::Measure::Vertical) => {
            r.vertical_clearances.out_of_date(&r.model).is_some()
        }
        crate::app::MarksFrom::Zone(ohl_clearance::Measure::Radial) => {
            r.radial_clearances.out_of_date(&r.model).is_some()
        }
        crate::app::MarksFrom::Tensions => r.wire_tensions.out_of_date(&r.model).is_some(),
        crate::app::MarksFrom::Strings => r.string_checks.out_of_date(&r.model).is_some(),
        crate::app::MarksFrom::Internal => r.internal_clearances.out_of_date(&r.model).is_some(),
        crate::app::MarksFrom::Thermal => r.thermal.out_of_date(&r.model).is_some(),
    };
    if r.view3d.marks_stale != marks {
        r.view3d.marks_stale = marks;
        r.plan.marks_stale = marks;
        r.profile.marks_stale = marks;
        r.view3d.dirty.insert(Layer::Clearances);
    }
    // (Drawn over the 3D view each frame: nothing to build again.)
    r.view3d.measure_stale =
        [&r.phase_distance, &r.unequal_wind].map(|w| w.pairs_out_of_date(&r.model));
    r.model.usage_out_of_date =
        !r.model.usage_marks.is_empty() && r.loads.out_of_date(&r.model).is_some();
}

/// A hasher fed by `Debug` formatting.
struct HashWriter<'a>(&'a mut std::collections::hash_map::DefaultHasher);

impl std::fmt::Write for HashWriter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}

/// A hash of `value` as `Debug` writes it (every field; maps in their
/// order), the same in every run of the program.
pub fn hash_debug(value: &impl std::fmt::Debug) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let _ = std::fmt::write(&mut HashWriter(&mut h), format_args!("{value:?}"));
    h.finish()
}

/// A hash of `value` by its own `Hash`: for a long list of spans or a
/// file's text among what a run was asked, compared in every frame.
pub fn hashed(value: &(impl Hash + ?Sized)) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// A hash of `value` written as JSON (what it holds, as [`hash_debug`]
/// hashes it, faster for a whole line).
pub fn hash_json(value: &(impl serde::Serialize + std::fmt::Debug)) -> u64 {
    struct W(std::collections::hash_map::DefaultHasher);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            std::hash::Hasher::write(&mut self.0, b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut w = W(Default::default());
    // (A value that cannot be written: its Debug text instead.)
    if serde_json::to_writer(&mut w, value).is_err() {
        return hash_debug(value);
    }
    std::hash::Hasher::finish(&w.0)
}

/// Structures or sections hashed in one part ([`line_hash`]): fixed, so
/// that the hash is the same on every machine.
const PER_PART: usize = 512;

/// A hash of `line` as it is stored (what is not stored left out), its
/// calculation option of the ice and wind left out too (said on its own,
/// [`Revision::loads_per`]): its parts as JSON ([`hash_json`]), the
/// structures and sections by parts of [`PER_PART`], on every core
/// (2026-12-20: the whole line copied, then written out on one core,
/// 830 ms on a country's network). A structure's foundation and ground are
/// left out ([`ohl_line::Structure::foundation`]). Every field is named: a field added to
/// the line is not left out unseen (the program does not build).
pub fn line_hash(line: &ohl_line::Line) -> u64 {
    let ohl_line::Line {
        format,
        version,
        name,
        crs,
        height_datum,
        alignment,
        routes,
        alignments,
        alignment_points,
        structures,
        sections,
        jumpers,
        spacers,
        systems,
        circuits,
        display,
        creep_stretch,
        bimetallic,
        solver,
        defaults,
        circuit_starts,
        structure_loads,
        structure_groups,
        electrical,
        reference,
        // Not stored: given by the program.
        feet_state: _,
        condition_cases: _,
        route_libraries: _,
    } = line;
    let solver = ohl_line::SolverOptions {
        loads_per: ohl_line::LoadsPer::default(),
        ..*solver
    };
    type Part<'a> = Box<dyn Fn() -> u64 + Send + Sync + 'a>;
    let mut parts: Vec<Part<'_>> = vec![
        Box::new(|| {
            hash_json(&(
                (format, version, name, crs, height_datum, alignment, routes),
                (alignments, jumpers, spacers, systems, circuits, display),
                (creep_stretch, bimetallic, &solver, defaults, circuit_starts),
                (structure_loads, structure_groups, electrical),
            ))
        }),
        Box::new(|| hash_json(alignment_points)),
        Box::new(|| hash_json(reference)),
    ];
    for p in structures.chunks(PER_PART) {
        parts.push(Box::new(move || {
            // Without what they stand on (no calculation of the line reads
            // it): a part without any hashes as before.
            if p.iter().any(|s| s.foundation.is_some()) {
                let bare: Vec<_> = p.iter().map(|s| s.without_foundation()).collect();
                return hash_json(&bare);
            }
            hash_json(&p)
        }));
    }
    for p in sections.chunks(PER_PART) {
        parts.push(Box::new(move || hash_json(&p)));
    }
    // (How many of each: a structure moved into the sections' parts
    // hashes otherwise.)
    let counts = (structures.len(), sections.len());
    hash_debug(&(counts, on_every_core(&parts)))
}

/// The values of `parts`, in their order, made on every core.
fn on_every_core<'a>(parts: &[Box<dyn Fn() -> u64 + Send + Sync + 'a>]) -> Vec<u64> {
    if parts.len() < 2 || ohl_core::parallel::count() < 2 {
        return parts.iter().map(|p| p()).collect();
    }
    ohl_core::parallel::each_part(parts, |p| p())
}

/// A hash of a stored point of cloud `cloud` (its part of the cloud's
/// hash).
pub fn point_hash(cloud: &str, p: &ohl_pointcloud::edit::StoredPoint) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cloud.hash(&mut h);
    p.hash(&mut h);
    h.finish()
}

/// When a file named in a window was written and how long it is (none: it
/// is not there), so that one written again is another one
/// ([`Asked::the`]).
pub fn file_time(file: &std::path::Path) -> Option<(std::time::SystemTime, u64)> {
    std::fs::metadata(file)
        .and_then(|m| Ok((m.modified()?, m.len())))
        .ok()
}

/// A hash of what a class scheme makes of the points: each class's roles,
/// each survey code with its class and height, in their order (the first
/// that matches counts).
pub fn scheme_hash(scheme: &ohl_lidar::ClassScheme) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for c in scheme.classes.iter().filter(|c| !c.roles.is_empty()) {
        (c.code, &c.roles).hash(&mut h);
    }
    for c in &scheme.survey_codes {
        (&c.code, c.class, c.height.to_bits()).hash(&mut h);
    }
    h.finish()
}

/// A number no hash of ground points gives in practice: another ground
/// surface used.
pub fn fresh() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(1);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ("another surface", N.fetch_add(1, Ordering::Relaxed)).hash(&mut h);
    h.finish()
}

/// The revisions a model keeps ([`Model::revision`]).
#[derive(Debug)]
pub struct Revisions {
    /// The point cloud's points (a sum of point hashes, wrapping; 0: as
    /// opened).
    pub points: u64,
    /// The same of the points of the ground classes.
    pub ground_points: u64,
    /// The ground surface used, but for changes of the points one is made
    /// from ([`Model::revision`]).
    pub ground: u64,
    /// The ground made last from the points: what shows the ground that is
    /// there goes by it ([`Revisions::ground_there`]).
    pub ground_made: u64,
    /// Counts the times the library files may have changed (the hash of
    /// their texts is taken again then), from a number no other model had:
    /// what is kept by it is never taken for the same project closed,
    /// changed elsewhere and opened again (2026-12-24).
    pub libraries: u64,
    /// The line's hash, by the line's version.
    line_cache: Cell<Option<(u64, u64)>>,
    /// The library files' hash, by `libraries`.
    library_cache: Cell<Option<(u64, u64)>>,
}

impl Default for Revisions {
    fn default() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static OPENED: AtomicU64 = AtomicU64::new(1);
        Self {
            points: 0,
            ground_points: 0,
            ground: 0,
            ground_made: 0,
            libraries: OPENED.fetch_add(1, Ordering::Relaxed) << 32,
            line_cache: Cell::default(),
            library_cache: Cell::default(),
        }
    }
}

impl Revisions {
    /// The same revisions ([`crate::model::Model::shared_copy`]).
    pub fn copy(&self) -> Self {
        Self {
            points: self.points,
            ground_points: self.ground_points,
            ground: self.ground,
            ground_made: self.ground_made,
            libraries: self.libraries,
            line_cache: Cell::new(self.line_cache.get()),
            library_cache: Cell::new(self.library_cache.get()),
        }
    }

    /// The ground there is now (the lists, the values handed to
    /// OHL-Structure), for keys.
    pub fn ground_there(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.ground, self.ground_made).hash(&mut h);
        h.finish()
    }

    /// Points of cloud `cloud` changed: `from` became `to` (`ground`: a
    /// class has the role ground). A withheld point is no ground point
    /// (O41): withheld, the ground points change; restored, they are as
    /// before.
    pub fn point_changed(
        &mut self,
        cloud: &str,
        from: &ohl_pointcloud::edit::StoredPoint,
        to: &ohl_pointcloud::edit::StoredPoint,
        ground: impl Fn(u8) -> bool,
    ) {
        let (a, b) = (point_hash(cloud, from), point_hash(cloud, to));
        self.points = self.points.wrapping_sub(a).wrapping_add(b);
        if ground(from.class) && !from.withheld {
            self.ground_points = self.ground_points.wrapping_sub(a);
        }
        if ground(to.class) && !to.withheld {
            self.ground_points = self.ground_points.wrapping_add(b);
        }
    }
}

impl Model {
    /// The revision of what results are computed from, now. Cost: a hash
    /// of the line when it changed since the last call (a few ms for a
    /// long line), of the library files when they may have changed.
    pub fn revision(&self) -> Revision {
        let r = &self.revisions;
        let line = match r.line_cache.get() {
            Some((v, h)) if v == self.line_version => h,
            _ => {
                // The wind side shown is a view setting.
                let cases: Vec<_> = self
                    .cases
                    .iter()
                    .map(|c| {
                        // (A wind at an angle as in its file.)
                        let mut case =
                            crate::model::side_shown(c.case.clone(), ohl_weather::WindSide::Right);
                        case.wind_from = ohl_weather::WindSide::Left;
                        case
                    })
                    .collect();
                // The line as stored (its structures' types are in the
                // library files, hashed with them below): the same
                // content as the line resolved, much less to write out.
                // As JSON (written out faster than as text: no field
                // names twice, numbers by the fast writer), by parts on
                // every core; the wire library and the cases as text.
                let _s = crate::perf::span("the line's revision");
                let l = self.stored_line().unwrap_or(&self.line);
                let lh = line_hash(l);
                drop(_s);
                let _s = crate::perf::span("revision: wire library and cases");
                let h = hash_debug(&(lh, &self.library, &cases));
                r.line_cache.set(Some((self.line_version, h)));
                h
            }
        };
        let libraries = match r.library_cache.get() {
            Some((v, h)) if v == r.libraries => h,
            _ => {
                let _s = crate::perf::span("revision: library files");
                let mut texts = Vec::new();
                if let Some(s) = self.session() {
                    let _s = crate::perf::span("revision: library files read");
                    for (kind, _) in crate::model::PROJECT_LIBRARIES {
                        // (What the structures stand on: no result of the
                        // line is computed from it.)
                        if ohl_session::country::FOUNDATION_KINDS.contains(&kind) {
                            continue;
                        }
                        texts.push((kind, s.library_files(kind).unwrap_or_default()));
                    }
                }
                // Their names and texts as they are (2026-12-20: as their
                // debug text, every character looked at for escapes, 260
                // ms for a country's library).
                let mut h = std::collections::hash_map::DefaultHasher::new();
                texts.hash(&mut h);
                let h = h.finish();
                r.library_cache.set(Some((r.libraries, h)));
                h
            }
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (line, libraries).hash(&mut h);
        Revision {
            line: h.finish(),
            points: r.points,
            classes: scheme_hash(&self.scheme),
            ground: if self.ground_of_points() {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                let of = self.scheme.codes_with_role("ground");
                (r.ground, r.ground_points, of).hash(&mut h);
                h.finish()
            } else {
                r.ground
            },
            loads_per: self.line.solver.loads_per,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings by their content: the one that changed is named, one added
    /// or gone too; of a set only what a run has not got yet.
    #[test]
    fn what_was_asked_and_what_is_now() {
        let of = |factor: f64, levels: &[f64]| {
            Asked::nothing()
                .the("the factor", &factor)
                .each_of("the levels", levels.iter().copied())
        };
        let ran = of(0.5, &[1.0, 2.0]);
        assert!(ran.changes(&of(0.5, &[2.0, 1.0])).is_empty());
        assert_eq!(ran.changes(&of(0.4, &[1.0, 2.0])), ["the factor"]);
        assert!(ran.changes(&of(0.5, &[2.0])).is_empty(), "one taken out");
        assert_eq!(ran.changes(&of(0.5, &[1.0, 3.0])), ["the levels"]);
        let more = of(0.5, &[1.0, 2.0]).the("the scope", &"all");
        assert_eq!(ran.changes(&more), ["the scope"]);
        assert_eq!(more.changes(&ran), ["the scope"]);
        assert_eq!(in_words(Vec::new()), None);
        assert!(refuse_to_save(None).is_ok());
        let why = refuse_to_save(Some("the factor".into())).unwrap_err();
        assert!(
            why.contains("the factor") && why.contains("not saved"),
            "{why}"
        );
    }

    #[test]
    fn what_changed_in_words() {
        let a = Revision {
            line: 1,
            points: 2,
            classes: 4,
            ground: 3,
            loads_per: ohl_line::LoadsPer::Stretched,
        };
        assert_eq!(a.changed(&a, Uses::ALL), None);
        let b = Revision { points: 5, ..a };
        assert_eq!(
            a.changed(&b, Uses::ALL).as_deref(),
            Some("the LiDAR points")
        );
        assert_eq!(a.changed(&b, Uses::LINE), None, "not used");
        let c = Revision {
            line: 9,
            points: 5,
            ground: 7,
            ..a
        };
        assert_eq!(
            a.changed(&c, Uses::ALL).as_deref(),
            Some("the line, the LiDAR points and the ground")
        );
        assert_eq!(
            a.changed(&c, Uses::LINE_POINTS).as_deref(),
            Some("the line and the LiDAR points")
        );
        // The ice and wind per unstretched metre (2026-10-21): said on
        // its own, with the option now.
        let d = Revision {
            loads_per: ohl_line::LoadsPer::Unstretched,
            ..a
        };
        let said = a.changed(&d, Uses::LINE).unwrap();
        assert!(
            said.starts_with("the calculation options (now ice and wind per unstretched metre"),
            "{said}"
        );
        assert_eq!(
            a.changed(
                &d,
                Uses {
                    line: false,
                    ..Uses::ALL
                }
            ),
            None
        );
        // A stamp: the revision at the start, kept with the result.
        let mut s = Stamp::default();
        s.started(a, Asked::nothing());
        assert_eq!(s.from(), None);
        s.arrived();
        assert_eq!(s.from(), Some(a));
        s.arrived();
        assert_eq!(s.from(), Some(a));
    }

    /// The line's hash with 50 000 structures (`--release --ignored
    /// --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn the_hash_of_fifty_thousand_structures() {
        let m = crate::tests::synthetic();
        let mut line = ohl_line::Line::clone(&m.line);
        let few = line.structures.clone();
        for k in few.len()..50_000 {
            let mut s = few[k % few.len()].clone();
            s.id = format!("K{k}");
            line.structures.push(s);
        }
        let best = |line: &ohl_line::Line| {
            let ms = (0..9).map(|_| {
                let start = std::time::Instant::now();
                std::hint::black_box(line_hash(line));
                start.elapsed().as_secs_f64() * 1e3
            });
            ms.fold(f64::INFINITY, f64::min)
        };
        println!("the line's hash {:.1} ms", best(&line));
    }

    /// The line's hash by parts on every core (2026-12-20): the same for
    /// the same content (a copy, a line whose parts fall on other cores),
    /// another for a change in any part — a structure, a section, the
    /// line's own settings, a structure moved from one part to the next —
    /// and the same when only the calculation option of the ice and wind
    /// changes (said on its own).
    #[test]
    fn the_line_hash_follows_every_part() {
        let m = crate::tests::synthetic();
        let mut line = ohl_line::Line::clone(&m.line);
        // Parts of a few: the line's structures and sections in several.
        while line.structures.len() < 3 * PER_PART {
            let mut s = line.structures[line.structures.len() % m.line.structures.len()].clone();
            s.id = format!("copy {}", line.structures.len());
            line.structures.push(s);
        }
        while line.sections.len() < 2 * PER_PART + 5 {
            let mut s = line.sections[line.sections.len() % m.line.sections.len()].clone();
            s.id = format!("copy {}", line.sections.len());
            line.sections.push(s);
        }
        let h = line_hash(&line);
        assert_eq!(line_hash(&line.clone()), h, "a copy");
        assert_eq!(line_hash(&line), h, "again");
        let changed = |f: &dyn Fn(&mut ohl_line::Line)| {
            let mut l = line.clone();
            f(&mut l);
            line_hash(&l)
        };
        let last = line.structures.len() - 1;
        assert_ne!(changed(&|l| l.structures[0].position[0] += 0.001), h);
        assert_ne!(changed(&|l| l.structures[last].height_adjust += 0.001), h);
        assert_ne!(changed(&|l| l.structures[PER_PART].id.push('x')), h);
        assert_ne!(changed(&|l| l.sections[PER_PART + 3].id.push('x')), h);
        assert_ne!(changed(&|l| l.name.push('x')), h);
        assert_ne!(changed(&|l| l.crs.push('x')), h);
        assert_ne!(
            changed(&|l| {
                let s = l.structures.remove(0);
                l.structures.insert(PER_PART, s);
            }),
            h,
            "a structure moved to the next part"
        );
        assert_ne!(
            changed(&|l| {
                l.structures.pop();
                l.sections.push(l.sections[0].clone());
            }),
            h
        );
        assert_ne!(
            changed(&|l| {
                l.solver.blocks = match l.solver.blocks {
                    ohl_line::InTheBlocks::Sheaves => ohl_line::InTheBlocks::EqualH,
                    ohl_line::InTheBlocks::EqualH => ohl_line::InTheBlocks::Sheaves,
                }
            }),
            h,
            "the other calculation options"
        );
        let other = match line.solver.loads_per {
            ohl_line::LoadsPer::Stretched => ohl_line::LoadsPer::Unstretched,
            _ => ohl_line::LoadsPer::Stretched,
        };
        assert_eq!(changed(&|l| l.solver.loads_per = other), h, "said apart");
        // What is not stored: not part of it.
        let cases: Vec<ohl_weather::WeatherCase> = m.cases.iter().map(|c| c.case.clone()).collect();
        assert_eq!(changed(&|l| l.set_weather_cases(&cases)), h);
    }

    /// The calculation option of the ice and wind is left out of the
    /// line's hash (as it was before 2026-12-20, set to its default before
    /// the line was written out) but never out of the revision: a result
    /// computed with the other option is out of date, said on its own.
    #[test]
    fn the_ice_and_wind_option_makes_a_result_out_of_date() {
        let mut m = crate::tests::synthetic();
        let before = m.revision();
        let other = match m.line.solver.loads_per {
            ohl_line::LoadsPer::Stretched => ohl_line::LoadsPer::Unstretched,
            _ => ohl_line::LoadsPer::Stretched,
        };
        m.line.solver.loads_per = other;
        m.line_version += 1;
        let now = m.revision();
        assert_ne!(before, now);
        let said = before.changed(&now, Uses::LINE).expect("out of date");
        assert!(said.starts_with("the calculation options"), "{said}");
    }

    /// Two models opened one after the other never have the same count of
    /// library changes: what is kept by it is not taken from the one before
    /// (the same project closed, changed elsewhere and opened again).
    #[test]
    fn a_project_opened_again_counts_from_another_number() {
        let (mut a, b) = (Revisions::default(), Revisions::default());
        assert_ne!(a.libraries, b.libraries);
        a.libraries += 1_000;
        assert!(a.libraries < b.libraries, "nor after its changes");
        assert_eq!(a.copy().libraries, a.libraries);
    }

    #[test]
    fn the_points_hash_is_a_set() {
        use ohl_pointcloud::edit::StoredPoint;
        let p = |z: i64, class: u8| StoredPoint {
            xyz: [1, 2, z],
            class,
            intensity: 0,
            returns: 0,
            withheld: false,
        };
        let ground = |c: u8| c == 2;
        let mut r = Revisions::default();
        r.point_changed("c", &p(5, 2), &p(7, 2), ground);
        r.point_changed("c", &p(8, 2), &p(8, 5), ground);
        assert_ne!(r.points, 0);
        assert_ne!(r.ground_points, 0);
        // Back, in another order: as before.
        r.point_changed("c", &p(7, 2), &p(5, 2), ground);
        r.point_changed("c", &p(8, 5), &p(8, 2), ground);
        assert_eq!((r.points, r.ground_points), (0, 0));
    }
}
