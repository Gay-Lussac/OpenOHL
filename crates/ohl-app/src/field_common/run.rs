// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A run of the Electric field and the Magnetic field windows**: what is
//! the same in both, once ([`Prepared`]) — the weather case solved when it
//! is not yet, the ground, the kinds of output one after another, the
//! sections without a solution, the envelope over the routes' parameters,
//! the notes in their order.
//!
//! What differs comes from the window: the engine ([`FieldKind`]), the
//! structures' steel (into its steps before [`Prepared::run`]), the surface
//! gradients (`after`) and the other lines' field (`others`).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use ohl_clearance::solve_notes::{self, FieldAt};
use ohl_electrical::Sources;
use ohl_electrical::contour::Mesh;
use ohl_electrical::electric::{self, Charges3d, ElectricField};
use ohl_electrical::limit::Limited;
use ohl_electrical::magnetic::{
    self, FieldVolume, MagneticField, Model as FieldModel, Progress, Wires3d,
};
use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_weather::WeatherCase;

use super::{FieldShared, add_run_notes, steps_planned};
use crate::field_envelope::{self, Enveloped, Variants};
use crate::field_unsolved::{self, Taken};
use crate::model::{Model, Solved};

/// A field and its engine, as a run needs them.
pub(crate) trait FieldKind: Enveloped + Limited {
    /// The field in words.
    const WHAT: &'static str;
    /// The magnetic field ([`crate::offline_neighbours::field_notes`]).
    const MAGNETIC: bool;
    /// What the engine is asked.
    type Settings;
    /// The wires' pieces the panels' cuts are computed from.
    type Pieces;

    /// The engine's run.
    fn compute(
        src: &Sources<'_>,
        settings: &Self::Settings,
        progress: Option<&Progress>,
    ) -> Result<(Self, Option<Self::Pieces>), String>;

    /// The cuts and the volumes asked (counted), and whether the profiles.
    fn asks(settings: &Self::Settings) -> (usize, usize, bool);

    /// How many straight pieces.
    fn count(pieces: &Self::Pieces) -> usize;

    /// The outputs of `other` after its own; `other`'s model and notes.
    fn append(&mut self, other: Self) -> (FieldModel, Vec<String>);

    /// The profiles' model.
    fn set_model(&mut self, model: FieldModel);

    /// The notes.
    fn notes(&mut self) -> &mut Vec<String>;

    /// The volumes.
    fn volumes(&mut self) -> &mut Vec<FieldVolume>;

    /// The spans of the outputs: the profiles', the cuts', the volumes'.
    fn spans(&self) -> Vec<(&str, &str)>;

    /// The points computed, in plan.
    fn places(&self) -> Vec<[f64; 2]>;
}

/// What is written the same for both fields (their types have the same
/// names in their own modules).
macro_rules! field_kind {
    ($field:ty, $engine:ident, $pieces:ty, $what:literal, $magnetic:literal) => {
        impl FieldKind for $field {
            const WHAT: &'static str = $what;
            const MAGNETIC: bool = $magnetic;
            type Settings = $engine::Settings;
            type Pieces = $pieces;

            fn compute(
                src: &Sources<'_>,
                settings: &Self::Settings,
                progress: Option<&Progress>,
            ) -> Result<(Self, Option<Self::Pieces>), String> {
                $engine::run_keeping(src, settings, progress)
            }

            fn asks(s: &Self::Settings) -> (usize, usize, bool) {
                (s.cuts.len(), s.volumes.len(), s.profiles)
            }

            fn count(pieces: &Self::Pieces) -> usize {
                pieces.count()
            }

            fn append(&mut self, other: Self) -> (FieldModel, Vec<String>) {
                self.profiles.extend(other.profiles);
                self.points.extend(other.points);
                self.cuts.extend(other.cuts);
                self.volumes.extend(other.volumes);
                (other.model, other.notes)
            }

            fn set_model(&mut self, model: FieldModel) {
                self.model = model;
            }

            fn notes(&mut self) -> &mut Vec<String> {
                &mut self.notes
            }

            fn volumes(&mut self) -> &mut Vec<FieldVolume> {
                &mut self.volumes
            }

            fn spans(&self) -> Vec<(&str, &str)> {
                self.profiles
                    .iter()
                    .map(|p| (p.from.as_str(), p.to.as_str()))
                    .chain(self.cuts.iter().map(|c| (c.from.as_str(), c.to.as_str())))
                    .chain(
                        self.volumes
                            .iter()
                            .map(|v| (v.from.as_str(), v.to.as_str())),
                    )
                    .collect()
            }

            fn places(&self) -> Vec<[f64; 2]> {
                self.points.iter().map(|p| [p.x, p.y]).collect()
            }
        }
    };
}

field_kind!(MagneticField, magnetic, Wires3d, "the magnetic field", true);
field_kind!(
    ElectricField,
    electric,
    Charges3d,
    "the electric field",
    false
);

/// A kind of output of a run, in words, and what the engine is asked for it
/// (decided 2026-11-01: "not all at once and clearly separated").
pub(crate) type Step<K> = (String, <K as FieldKind>::Settings);

/// What a run takes from the model and the window: made on the window's
/// thread, moved to the run's.
pub(crate) struct Prepared {
    /// The line, by the window's calculation.
    line: Line,
    library: ohl_cables::Library,
    shapes: Vec<SectionShape>,
    jumpers: Vec<JumperShape>,
    failed: Vec<String>,
    routes: Arc<crate::model::RoutesOf>,
    case: WeatherCase,
    /// The case is solved by the run first.
    unsolved: bool,
    /// The systems in cases or calculations of their own (2026-11-01).
    plan: Vec<(String, WeatherCase, ohl_clearance::calculation::Calc)>,
    /// The ground chosen (2026-11-01), read in the background.
    ground: crate::field_ground::Source,
    /// Said first with the results.
    said: Vec<String>,
    /// The envelope over the routes' parameters.
    variants: Option<Variants>,
    /// The run's progress and Stop.
    pub progress: Arc<Progress>,
}

/// What a run gives.
pub(crate) struct Done<K: FieldKind, X> {
    /// The field, its notes in their order.
    pub field: K,
    /// The weather case's name.
    pub case: String,
    /// The wires' pieces (3D).
    pub pieces: Option<Arc<K::Pieces>>,
    /// The volumes' surfaces, taken out of the field.
    pub meshes: Vec<(f64, Arc<Mesh>)>,
    /// Points times pieces, for the estimates.
    pub work: f64,
    /// What `after` gave.
    pub after: X,
}

/// `new` before the notes there, in their order.
fn say_first(notes: &mut Vec<String>, new: Vec<String>) {
    notes.splice(0..0, new);
}

impl<A: Send + 'static> FieldShared<A> {
    /// Whether a run can start: the ground there, a weather case in the
    /// model (none: said as the answer). Its inputs are kept in the project
    /// from the next frame.
    pub(crate) fn begin(&mut self, model: &Model) -> bool {
        if self.job.must_wait(model) {
            return false;
        }
        self.commit = true;
        if model.cases.get(self.case).is_none() {
            self.job.result = Some(Err("no weather case in the model".into()));
            return false;
        }
        true
    }

    /// What a run of the field `K` takes from the model and the window
    /// (none without a weather case, [`FieldShared::begin`]). `export`: the
    /// file is an offline working set's, whose other lines' field the run
    /// adds itself (2026-11-24).
    pub(crate) fn prepare<K: FieldKind>(
        &mut self,
        model: &Model,
        export: bool,
    ) -> Option<Prepared> {
        let solved = model.cases.get(self.case)?;
        // By the window's calculation: the case solved for the run.
        let line = ohl_clearance::calculation::line_for(&model.line, self.calculation).into_owned();
        let progress = Arc::new(Progress::default());
        self.progress = Some(progress.clone());
        // A new run's outputs all drawn.
        self.hidden.clear();
        self.saving.stale = None;
        // A network's working set's neighbours not pulled in (2026-11-23):
        // said first with the results.
        let mut said = if export {
            Vec::new()
        } else {
            crate::offline_neighbours::field_notes(model, K::MAGNETIC)
        };
        // Working on chosen routes: said first.
        said.extend(crate::model::worked_note(
            model,
            "the field computed at their spans only; every wire of the line within the \
                 distance modelled (4 Model) taken, the other routes' too (read-only): a \
                 circuit's field over its whole length (O17 phase W)",
        ));
        // Every wire near is taken, whatever its route: any route read
        // without its own library entries is said (2027-01-01).
        said.extend(model.lost_entries_notes(None));
        Some(Prepared {
            library: model.library.clone(),
            shapes: solved.shapes.clone(),
            jumpers: solved.jumpers.clone(),
            failed: solved.failed.clone(),
            routes: model.routes_of(),
            case: solved.case.clone(),
            // A case the app has not solved yet (it solves a case when it
            // is shown): solved for the run, in the background (2026-10-31:
            // the run took no wire and gave 0 kV/m).
            unsolved: !solved.solved_as_shown() || self.calculation.is_some(),
            plan: crate::field_systems::plan(
                model,
                &self.per_system,
                &solved.case,
                self.calculation,
            ),
            ground: crate::field_ground::source(model, &self.ground_from),
            said,
            // Parameters per route (O17, C3's question 18): the field
            // computed again under each set of the routes, the larger kept
            // per span (its notes with the results); none: one set.
            variants: field_envelope::variants(&line),
            line,
            progress,
        })
    }
}

impl Prepared {
    /// Tells the progress how many steps the run takes: `steps`, the
    /// weather case when it is solved first and `more` that `after` takes.
    pub(crate) fn plan_steps<K: FieldKind>(&self, steps: &[Step<K>], more: usize) {
        self.progress.plan_steps(steps_planned(
            &steps
                .iter()
                .map(|(_, s)| {
                    let (cuts, volumes, _) = K::asks(s);
                    (cuts, volumes)
                })
                .collect::<Vec<_>>(),
            self.unsolved,
            more,
        ));
    }

    /// The run, on its own thread. `jumpers`: they carry their phase's
    /// charge or current; `after`: what is computed from the same wires
    /// after the steps; `others`: adds the other lines' field, in words.
    pub(crate) fn run<K: FieldKind, X>(
        self,
        steps: &[Step<K>],
        jumpers: bool,
        after: impl FnOnce(&Sources<'_>) -> Result<X, String>,
        others: impl FnOnce(&Line, &WeatherCase, &mut K) -> Vec<String>,
    ) -> Result<Done<K, X>, String> {
        let with_jumpers = jumpers;
        let Prepared {
            line,
            library,
            mut shapes,
            mut jumpers,
            mut failed,
            routes,
            case,
            unsolved,
            plan,
            ground,
            said,
            variants,
            progress,
        } = self;
        let stopped = || progress.cancel.load(Ordering::Relaxed);
        if unsolved {
            progress.next_step(format!("solving the weather case {}", case.name));
            let s = Solved::as_shown(&line, &library, case.clone());
            shapes = s.shapes;
            jumpers = s.jumpers;
            failed = s.failed;
        }
        let (ground, ground_note) = ground.read()?;
        let (shapes, per_notes) =
            crate::field_systems::compose(&line, &library, shapes, &plan, &mut failed);
        let height = |x: f64, y: f64| ground.as_ref().and_then(|t| t.height(x, y));
        let g: Option<&(dyn Fn(f64, f64) -> Option<f64> + Sync)> = ground
            .as_ref()
            .map(|_| &height as &(dyn Fn(f64, f64) -> Option<f64> + Sync));
        let src = Sources {
            line: &line,
            library: &library,
            shapes: &shapes,
            temperature: case.temperature,
            ground: g,
            jumpers: &jumpers,
        };
        let mut field: Option<K> = None;
        let mut pieces = None;
        let mut step_errors: Vec<String> = Vec::new();
        // The steps that gave outputs (the envelope runs those).
        let mut done: Vec<&Step<K>> = Vec::new();
        for step in steps {
            let (what, s) = step;
            let (cuts, volumes, profiles) = K::asks(s);
            // The engine steps through cuts and volumes itself.
            if cuts == 0 && volumes == 0 {
                progress.next_step(what.clone());
            }
            // A step that fails (one kind of output) is said; the others
            // keep their results (decided 2026-11-14: "those that work get
            // their results reported"). Stopped: the run stops.
            let (f, p) = match K::compute(&src, s, Some(&progress)) {
                Ok(x) => x,
                Err(e) if stopped() => return Err(e),
                Err(e) => {
                    step_errors.push(format!("{what}: {e}"));
                    continue;
                }
            };
            done.push(step);
            if p.is_some() {
                pieces = p;
            }
            match &mut field {
                None => field = Some(f),
                Some(all) => {
                    let (model, notes) = all.append(f);
                    if profiles {
                        all.set_model(model);
                    }
                    for n in notes {
                        if !all.notes().contains(&n) {
                            all.notes().push(n);
                        }
                    }
                }
            }
        }
        let after = after(&src)?;
        progress.set_stage(String::new());
        let mut field = match field {
            Some(f) => f,
            None if !step_errors.is_empty() => return Err(step_errors.join("; ")),
            None => return Err("nothing asked: tick a span, a cut or a volume".into()),
        };
        say_first(
            field.notes(),
            step_errors
                .into_iter()
                .map(|e| format!("NOT COMPUTED (the other outputs kept): {e}"))
                .collect(),
        );
        // A section or jumper without a solution: said first, below.
        let places =
            field_unsolved::places(&line, field.spans().into_iter(), field.places().into_iter());
        // What the solve of the wires leaves out, in a field's words; under
        // the routes' other parameters what it says besides.
        let of_solve = |line: &Line, shapes: &[SectionShape]| -> Vec<String> {
            let solved = |s: &ohl_line::Section| {
                let key = s.system.as_deref().unwrap_or(crate::field_systems::EARTHED);
                match plan.iter().find(|p| p.0 == key) {
                    Some((_, case, calc)) => (case, *calc),
                    None => (&case, None),
                }
            };
            solve_notes::of_field(line, &library, shapes, &solved, FieldAt::Around, true)
        };
        let mut of_the_solve = of_solve(&line, &shapes);
        let mut missing: Vec<String> = field_unsolved::note(&Taken {
            line: &line,
            shapes: &shapes,
            jumpers: with_jumpers.then_some(&jumpers),
            failed: &failed,
            routes: &routes.sections,
            places: &places,
            case: &case.name,
        })
        .into_iter()
        .collect();
        // C3's question 18: the envelope over the routes' sets.
        if let Some(v) = &variants {
            let mut taken = Vec::new();
            let mut left_out: Vec<String> = Vec::new();
            for (r, (name, li)) in v.runs.iter().enumerate() {
                if stopped() {
                    return Err("stopped".into());
                }
                progress.set_stage(format!("{} under {name}", K::WHAT));
                let s = Solved::as_shown(li, &library, case.clone());
                let mut failed = s.failed;
                let (shapes, _) =
                    crate::field_systems::compose(li, &library, s.shapes, &plan, &mut failed);
                solve_notes::add(&mut of_the_solve, of_solve(li, &shapes));
                let src = Sources {
                    line: li,
                    shapes: &shapes,
                    jumpers: &s.jumpers,
                    ..src
                };
                match under::<K>(&src, &done) {
                    Err(e) => left_out.push(field_envelope::left_out(name, &e)),
                    Ok(None) => {}
                    Ok(Some(f)) => {
                        missing.extend(field_unsolved::note(&Taken {
                            line: li,
                            shapes: &shapes,
                            jumpers: with_jumpers.then_some(&s.jumpers),
                            failed: &failed,
                            routes: &routes.sections,
                            places: &places,
                            case: &format!("{}\" under \"{name}", case.name),
                        }));
                        taken.extend(field.take_larger(f, v, r, name));
                    }
                }
            }
            progress.set_stage(String::new());
            let mut words = v.notes(K::WHAT, &taken);
            words.extend(left_out);
            say_first(field.notes(), words);
        }
        let work = progress.total.load(Ordering::Relaxed) as f64
            * pieces.as_ref().map_or(0, K::count) as f64;
        add_run_notes(field.notes(), per_notes, ground_note);
        // (The engines say the lifted strings in the same words.)
        field.notes().retain(|n| !of_the_solve.contains(n));
        say_first(field.notes(), of_the_solve);
        say_first(field.notes(), said);
        let words = others(&line, &case, &mut field);
        progress.set_stage(String::new());
        say_first(field.notes(), words);
        say_first(field.notes(), missing);
        // Last, with every value as it is shown: against the limit.
        field.judge();
        Ok(Done {
            meshes: crate::magnetic_field::views::take_meshes(field.volumes()),
            field,
            case: case.name,
            pieces: pieces.map(Arc::new),
            work,
            after,
        })
    }
}

/// The field of `src` by the same steps as the run's, so that each output
/// meets its own (by place); one failing: that set left out, said.
fn under<K: FieldKind>(src: &Sources<'_>, steps: &[&Step<K>]) -> Result<Option<K>, String> {
    let mut field: Option<K> = None;
    for (what, s) in steps {
        let (f, _) = K::compute(src, s, None).map_err(|e| format!("{what}: {e}"))?;
        match &mut field {
            None => field = Some(f),
            Some(all) => {
                all.append(f);
            }
        }
    }
    Ok(field)
}
