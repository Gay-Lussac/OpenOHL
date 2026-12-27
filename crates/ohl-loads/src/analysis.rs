// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure checks by analysis ([`ohl_structures_fe`]): a structure
//! type's finite-element model (its members, when they are a full design,
//! or a separate `model = "….ohlfe"`) and its pole (`pole = "id"`, a
//! `.ohlp` file next to the type, or the type's own `[pole]` table, read
//! by [`ohl_structures_fe::pole::structure_pole`]), loaded once per usage
//! run and solved with each load case's factored attachment loads. A
//! placed structure standing on an extension with a body or leg
//! extensions is solved on the model with that extension
//! ([`Model::from_structure_type_extended`]). A member's section is
//! looked up in the project's section library first, then in the type's
//! `[[section]]` tables; when the model has profiles from the library,
//! the weather case's wind on them is added (member wind).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ohl_member_check::pole::PoleShaftCode;
use ohl_sections::SectionLibrary;
use ohl_structures::{StructureLibrary, StructureType};
use ohl_structures_fe::check::worst;
use ohl_structures_fe::{Loads, Model, Pole, PoleLoad};
use ohl_weather::WeatherCase;

use crate::capacity::{Check, Method};
use crate::equipment::{self, OnEquipment};
use crate::pole::{PoleCase, ShaftIce};
use crate::{IceOn, LoadCase};

/// The weight of ice and snow on a model's members (version 4,
/// `[case.structure] ice`, `snow`), unfactored, as loads at their joints
/// (half of each member's at each end), structure axes.
#[derive(Debug, Clone, Default)]
pub(crate) struct BodyWeights {
    /// The joint loads (down), N.
    pub nodal: Vec<ohl_structures_fe::model::NodalLoad>,
    /// The ice's weight, N.
    pub ice: f64,
    /// The snow's weight, N.
    pub snow: f64,
    /// Members iced (with a profile).
    pub iced: usize,
    /// Members without a profile (no outline: no ice, no snow on them).
    pub bare: usize,
    /// The height of the weights' centroid in the model's axes, m.
    pub height: f64,
    /// Per member, how much wider the ice makes it for the wind (2·t), m.
    pub widening: Vec<f64>,
    /// Per member its ice and snow as one force (down), N: for
    /// [`Loads::member`] (the bending between its joints).
    pub member: Vec<(usize, [f64; 3])>,
}

/// The perimeter of a profile's outline (its outer edge, an angle's
/// inside faces too), m.
pub(crate) fn outline_perimeter(profile: &ohl_sections::Section) -> f64 {
    let o = ohl_structures_fe::drawn::outline(&profile.shape);
    (0..o.len())
        .map(|k| {
            let (a, b) = (o[k], o[(k + 1) % o.len()]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum()
}

/// The ice and snow on the members of `model` that have a profile: ice
/// all round each member's outline, ρ·g·(P·t + π·t²) per metre
/// ([`IceOn::weight_per_metre`]; conservative: an angle's inside faces
/// iced too, the iced outline not rounded); snow of `snow` (N/m², q_k)
/// on each member's plan — its width seen from above times its length
/// projected on the ground (a vertical member none; theory: Structure
/// wind, Ice and snow on the structure).
pub(crate) fn body_weights(model: &Model, ice: Option<IceOn>, snow: Option<f64>) -> BodyWeights {
    let mut out = BodyWeights {
        widening: vec![0.0; model.members.len()],
        ..BodyWeights::default()
    };
    if ice.is_none() && snow.is_none_or(|q| q <= 0.0) {
        return out;
    }
    let mut moment = 0.0;
    for (k, m) in model.members.iter().enumerate() {
        let Some(profile) = model.sections[m.section].profile.as_ref() else {
            out.bare += 1;
            continue;
        };
        let length = model.length(m);
        let mut weight = 0.0;
        if let Some(i) = ice {
            let w = i.weight_per_metre(outline_perimeter(profile)) * length;
            out.ice += w;
            out.iced += 1;
            weight += w;
            out.widening[k] = 2.0 * i.thickness;
        }
        if let Some(q) = snow.filter(|q| *q > 0.0)
            && let Some((_, sin, width)) = model.across(m, [0.0, 0.0, -1.0])
        {
            let w = q * width * length * sin;
            out.snow += w;
            weight += w;
        }
        if weight > 0.0 {
            let (a, b) = (model.nodes[m.i].point, model.nodes[m.j].point);
            moment += weight * 0.5 * (a[2] + b[2]);
            for n in [m.i, m.j] {
                out.nodal.push(ohl_structures_fe::model::NodalLoad {
                    node: n,
                    force: [0.0, 0.0, -weight / 2.0],
                    moment: [0.0; 3],
                });
            }
            out.member.push((k, [0.0, 0.0, -weight]));
        }
    }
    let total = out.ice + out.snow;
    if total > 0.0 {
        out.height = moment / total;
    }
    out
}

/// Factored loads at one point of the structure: its label, (transverse,
/// longitudinal, vertical down), N.
pub(crate) type Factored = (String, [f64; 3], [f64; 3]);

/// A model's key: the type id and the extension it stands on (none: as
/// written, also for an extension without a body or legs); a placed
/// structure choosing its legs one by one ([`ohl_line::Structure::legs`]):
/// [`legs_key`].
pub(crate) type ModelKey = (String, Option<String>);

/// The extension part of the model key of a structure on `extension` with
/// each leg's own leg extension `legs` (not empty): the extension's name
/// and the legs after a separator no name holds.
fn legs_key(extension: Option<&str>, legs: &ohl_structures::LegChoice) -> String {
    let legs: Vec<String> = legs.iter().map(|(l, n)| format!("{l}={n}")).collect();
    format!("{}\u{1f}{}", extension.unwrap_or(""), legs.join("\u{1f}"))
}

/// The note of a structure choosing its legs `legs` checked on a model
/// with the legs as the type draws them.
pub(crate) fn legs_not_modelled(t: &StructureType, legs: &ohl_structures::LegChoice) -> String {
    let legs: Vec<String> = legs.iter().map(|(l, n)| format!("leg {l} {n}")).collect();
    format!(
        "NOT ON THE SAFE SIDE: the legs chosen one by one ({}) are not in the model of \
         type {} ({}): it is solved with its legs as the type draws them. Left out: the \
         longer legs' members and the lower supports. Why it can be unsafe: a longer leg \
         is a longer, more slender member in compression and moves the support reactions; \
         its buckling and the footing forces may be larger than shown. What makes it safe: \
         a model with its members in the type's own file (the legs are then modelled), or \
         checking the longest leg by hand.",
        legs.join(", "),
        t.id,
        if t.model.is_some() {
            "a separate model file has no leg extensions"
        } else {
            "its model was read without the line"
        }
    )
}

/// The models and poles of the structure types, by type id (or why they
/// could not be read).
#[derive(Default)]
pub(crate) struct Analyses {
    models: BTreeMap<ModelKey, Result<Model, String>>,
    poles: BTreeMap<String, Result<Pole, String>>,
    /// Each type's folder, with the design code its pole's shaft is
    /// checked by and the structure's parameter file for it (2026-12-22),
    /// found at its first check: a line's coupled solves need none.
    pole_codes: BTreeMap<String, (PathBuf, OnceLock<PoleShaftCode>)>,
    /// The section library's wind factors (`[wind]`), when given.
    wind: Option<ohl_sections::StructureWind>,
    /// The lattice faces of each model, when the wind factors need them.
    faces: BTreeMap<ModelKey, Vec<ohl_structures_fe::wind::Face>>,
    /// Why a model's plugin (its file's member check) was not found: its
    /// check is refused with this, never made by another method.
    plugin_errors: BTreeMap<ModelKey, String>,
    /// The members checked by plugins ([`Analyses::check_plugins`]).
    plugin_runs: std::sync::Mutex<PluginRuns>,
}

/// The member checks by plugins of a usage run (2026-11-11): a plugin is
/// called **once per placed structure with all its load cases**, so the
/// run is made in two passes. The first ([`PluginRuns::collecting`])
/// only solves the structures whose model names a plugin and keeps their
/// solutions, in the order they are asked for; then each structure's
/// plugin is called once ([`Analyses::check_plugins`]); the second pass
/// — the run itself — takes the kept solutions and the plugin's usage in
/// the same order instead of solving again.
#[derive(Default)]
struct PluginRuns {
    /// The first pass: solve and keep, check nothing.
    collecting: bool,
    /// Per placed structure (its id; a type on its own: "" and the type
    /// id), its solves in the order asked for.
    kept: BTreeMap<(String, String), Vec<Kept>>,
    /// Per structure, how many of `kept` the second pass has taken.
    taken: BTreeMap<(String, String), usize>,
}

/// One solve of a structure whose members a plugin checks.
struct Kept {
    key: ModelKey,
    case: String,
    strength: f64,
    self_weight: f64,
    /// Its solve, and its solve on the structure's moved feet when it has
    /// foot movements (the plugin takes each member's larger usage).
    solution: Result<
        (
            ohl_structures_fe::Solution,
            Option<ohl_structures_fe::Solution>,
        ),
        String,
    >,
    /// The plugin's usage and its note, once it was called.
    checked: Option<Result<(Vec<ohl_structures_fe::MemberUsage>, String), String>>,
}

/// The loads on a structure's own body ([`Analyses::body_loads`]): at
/// the model's joints, and per member its total spread along it.
#[derive(Debug, Clone, Default)]
pub(crate) struct BodyLoads {
    /// At the joints (halves of the members' loads), structure axes, N.
    pub nodal: Vec<ohl_structures_fe::model::NodalLoad>,
    /// Per member (index) its total force spread along it, N.
    pub spread: Vec<(usize, [f64; 3])>,
}

impl Analyses {
    /// Reads the models and poles the types name (each file once), the
    /// members' sections from `sections` first; a type with members
    /// designed also with each extension that changes its model.
    #[cfg(test)]
    pub fn load(types: &StructureLibrary, sections: &SectionLibrary) -> Self {
        let mut out = Self::load_models(types, sections);
        out.wind = sections.wind.clone();
        out.faces_and_plugins(types);
        out
    }

    /// The one structure type of `types`, its model read from its file's
    /// `text`.
    pub fn of_text(types: &StructureLibrary, sections: &SectionLibrary, text: &str) -> Self {
        let mut out = Self::load_models(types, sections);
        for model in out.models.values_mut() {
            *model = Model::from_structure_type_with(text, sections);
        }
        out.wind = sections.wind.clone();
        out.faces_and_plugins(types);
        out
    }

    /// The types' models and poles, nothing else.
    fn load_models(types: &StructureLibrary, sections: &SectionLibrary) -> Self {
        #[cfg(test)]
        LOADS.with(|n| n.set(n.get() + 1));
        let mut out = Self::default();
        for t in types.iter() {
            let dir = types
                .path(&t.id)
                .and_then(Path::parent)
                .map(Path::to_path_buf)
                .unwrap_or_default();
            if let Some(file) = &t.model {
                out.models.insert(
                    (t.id.clone(), None),
                    ohl_structures::file_beside(&dir, file)
                        .map_err(|e| format!("model {e}"))
                        .and_then(|path| Model::load_with(&path, sections)),
                );
            } else if t.members_designed()
                && let Some(path) = types.path(&t.id)
            {
                // A full design in the type's own file.
                out.models
                    .insert((t.id.clone(), None), Model::load_with(path, sections));
                for e in t.extensions.iter().filter(|e| e.changes_model()) {
                    out.models.insert(
                        (t.id.clone(), Some(e.name.clone())),
                        Model::load_extended(path, sections, Some(&e.name)),
                    );
                }
            }
            if let Some(pole) = ohl_structures_fe::pole::structure_pole(
                t,
                &dir,
                sections,
                ohl_member_check::load_values::wind(),
            ) {
                out.pole_codes
                    .insert(t.id.clone(), (dir.clone(), OnceLock::new()));
                out.poles.insert(t.id.clone(), pole);
            }
        }
        out
    }

    /// The models and poles the types name, with the models of `line`'s structures that
    /// choose their legs one by one (decided 2026-12-13): one per type,
    /// extension and legs, read from the type's own file (a type whose
    /// model is a separate file has none: its check says so). A line
    /// without such structures reads exactly what was read before.
    pub fn load_for(
        types: &StructureLibrary,
        sections: &SectionLibrary,
        line: &ohl_line::Line,
    ) -> Self {
        let mut out = Self::load_models(types, sections);
        let read = crate::route_types::reading_types(line);
        for s in read.structures.iter().filter(|s| !s.legs.is_empty()) {
            let Some(t) = s.structure_type.as_deref().and_then(|id| types.get(id)) else {
                continue;
            };
            let Some(path) = types.path(&t.id) else {
                continue;
            };
            if t.model.is_some() || !t.members_designed() {
                continue;
            }
            let key = (
                t.id.clone(),
                Some(legs_key(s.extension.as_deref(), &s.legs)),
            );
            out.models.entry(key).or_insert_with(|| {
                Model::load_placed(path, sections, None, s.extension.as_deref(), &s.legs)
            });
        }
        out.wind = sections.wind.clone();
        out.faces_and_plugins(types);
        out
    }

    /// The faces the wind factors need and the plugins of the models read.
    fn faces_and_plugins(&mut self, types: &StructureLibrary) {
        let out = self;
        if ohl_structures_fe::wind::needs_faces(out.wind.as_ref()) {
            // Once per model: the faces do not change with the case.
            for (key, model) in &out.models {
                if let Ok(m) = model
                    && m.has_profiles()
                {
                    out.faces
                        .insert(key.clone(), ohl_structures_fe::wind::faces(m));
                }
            }
        }
        // The plugins the models' files name for their member check, found
        // now (2026-11-18): every solve of these models — the checks, the
        // line's coupled solves, the reference state — caps a tension-only
        // member's compression by the plugin's own capacity.
        out.find_plugins_now(types);
    }

    /// Looks for the plugins the models' files name for their member check
    /// (a bundled plugin in OpenOHL's own folder, else `Plugins/` beside
    /// each type's file, then the user's plugin folder), with the
    /// structure's parameter file for it, and asks each for its members'
    /// compression capacities ([`ohl_member_check::prepare`]). One not found
    /// or failing refuses that model's check, the plugin named.
    fn find_plugins_now(&mut self, types: &StructureLibrary) {
        for (key, model) in &mut self.models {
            let Ok(m) = model else { continue };
            let Some(p) = &mut m.capacity_plugin else {
                continue;
            };
            let dir = types.path(&key.0).and_then(Path::parent);
            let found = ohl_member_check::resolve(p, &ohl_member_check::roots(dir))
                .and_then(|found| {
                    p.dir = Some(found);
                    p.parameters = ohl_member_check::parameters(&p.plugin, dir)?;
                    Ok(())
                })
                .and_then(|()| ohl_member_check::prepare(m));
            if let Err(e) = found {
                self.plugin_errors.insert(key.clone(), e);
            }
        }
    }

    /// Whether at least one model names a plugin for its member check
    /// (found when the models were read, [`Analyses::load_for`]).
    pub fn find_plugins(&mut self, _types: &StructureLibrary) -> bool {
        self.models
            .values()
            .any(|m| m.as_ref().is_ok_and(|m| m.capacity_plugin.is_some()))
    }

    /// The first pass of a run with plugins on (solve and keep) or off.
    pub fn collect_for_plugins(&self, on: bool) {
        self.plugin_runs.lock().expect("not poisoned").collecting = on;
    }

    /// Calls each structure's plugin once with every solve kept for it
    /// in the first pass. A plugin that fails: every check of that
    /// structure is refused with its message.
    pub fn check_plugins(&self) {
        let mut runs = self.plugin_runs.lock().expect("not poisoned");
        for kept in runs.kept.values_mut() {
            let Some(key) = kept.first().map(|k| k.key.clone()) else {
                continue;
            };
            let Some(Ok(model)) = self.models.get(&key) else {
                continue;
            };
            let places: Vec<usize> = (0..kept.len())
                .filter(|k| kept[*k].solution.is_ok())
                .collect();
            let checked = {
                let solved: Vec<ohl_member_check::Solved> = places
                    .iter()
                    .filter_map(|k| {
                        let k = &kept[*k];
                        Some(ohl_member_check::Solved {
                            name: &k.case,
                            strength: k.strength,
                            self_weight: k.self_weight,
                            solution: &k.solution.as_ref().ok()?.0,
                            moved: k.solution.as_ref().ok()?.1.as_ref(),
                        })
                    })
                    .collect();
                if solved.is_empty() {
                    continue;
                }
                ohl_member_check::check(model, &solved)
            };
            match checked {
                Some(Ok(mut c)) => {
                    for (n, k) in places.iter().enumerate().rev() {
                        kept[*k].checked = Some(Ok((c.usage.remove(n), c.note.clone())));
                    }
                }
                Some(Err(e)) => {
                    for k in places {
                        kept[k].checked = Some(Err(e.clone()));
                    }
                }
                None => {}
            }
        }
    }

    /// The model a structure of type `t` standing on `extension` is
    /// checked on (the extension's own when it changes the model), with
    /// its key; none: the type has no model.
    pub(crate) fn model_of(
        &self,
        t: &StructureType,
        extension: Option<&str>,
        legs: &ohl_structures::LegChoice,
    ) -> Option<(&Result<Model, String>, bool, ModelKey)> {
        let key = self.key_of(t, extension, legs);
        // Standing on the extension's own body (its frame: not raised by
        // its dz again), with or without legs chosen.
        let extended = extension.is_some_and(|e| {
            self.models
                .contains_key(&(t.id.clone(), Some(e.to_owned())))
        });
        self.models.get(&key).map(|m| (m, extended, key))
    }

    /// The key of the model a structure of type `t` on `extension` with
    /// legs `legs` is solved on: its own with legs chosen when read
    /// ([`Analyses::load_for`]), else the extension's own when it changes
    /// the model, else the type's.
    fn key_of(
        &self,
        t: &StructureType,
        extension: Option<&str>,
        legs: &ohl_structures::LegChoice,
    ) -> ModelKey {
        if !legs.is_empty() {
            let key = (t.id.clone(), Some(legs_key(extension, legs)));
            if self.models.contains_key(&key) {
                return key;
            }
        }
        let own = extension
            .filter(|e| {
                self.models
                    .contains_key(&(t.id.clone(), Some((*e).to_owned())))
            })
            .map(str::to_owned);
        (t.id.clone(), own)
    }

    /// Whether a structure choosing legs `legs` is solved on a model
    /// without them (a type whose model is a separate file, or models read
    /// without the line): NOT ON THE SAFE SIDE, said where it is checked
    /// (no model at all: false, nothing is solved on one).
    pub(crate) fn legs_left_out(
        &self,
        t: &StructureType,
        extension: Option<&str>,
        legs: &ohl_structures::LegChoice,
    ) -> bool {
        !legs.is_empty()
            && !self
                .models
                .contains_key(&(t.id.clone(), Some(legs_key(extension, legs))))
            && self.models.contains_key(&self.key_of(t, extension, legs))
    }

    /// Why the plugin of the design code the model of `t` on `extension`
    /// names was not found or failed (none: found, or no such model):
    /// that model is then not solved as flexible either (2026-11-18: its
    /// tension-only members' cap is its code's, never another's).
    pub(crate) fn plugin_error_of(
        &self,
        t: &StructureType,
        extension: Option<&str>,
        legs: &ohl_structures::LegChoice,
    ) -> Option<&String> {
        self.plugin_errors.get(&self.key_of(t, extension, legs))
    }

    /// The pole of type `id`, when it has one.
    pub(crate) fn pole_of(&self, id: &str) -> Option<&Result<Pole, String>> {
        self.poles.get(id)
    }

    /// The keys of the models read (tests).
    #[cfg(test)]
    pub fn model_keys(&self) -> Vec<ModelKey> {
        self.models.keys().cloned().collect()
    }

    /// The model of type `id` standing on `extension` (none: as written),
    /// when one was built for it.
    #[cfg(test)]
    pub fn model(&self, id: &str, extension: Option<&str>) -> Option<&Model> {
        self.models
            .get(&(id.to_owned(), extension.map(str::to_owned)))?
            .as_ref()
            .ok()
    }

    /// Why the model of type `id` was not read.
    #[cfg(test)]
    pub(crate) fn model_error(&self, id: &str) -> Option<&String> {
        self.models.get(&(id.to_owned(), None))?.as_ref().err()
    }

    /// The finite-element check of a structure of type `t` (none: the
    /// type has no model, or no member a capacity); `placed`: the
    /// structure as resolved — the extension it stands on, and its
    /// attachment points' links (an unlinked one's loads left out, said not
    /// on the safe side — decided 2026-11-15). Members with a
    /// profile from the section library take the structures' wind of the
    /// case ([`LoadCase::structure_wind`]: across the line, its pressure
    /// times its factor — by default the weather case's pressure and the
    /// transverse factor); the type's wind bands are never in the model,
    /// so the body wind is not counted twice.
    ///
    /// With equipment on it (2026-12-27) the larger of two checks, with and
    /// without it ([`crate::equipment::larger`]).
    pub fn fe(
        &self,
        t: &StructureType,
        placed: Option<&ohl_line::Structure>,
        loads: &[Factored],
        case: &LoadCase,
        weather: Option<&WeatherCase>,
        notes: &mut Vec<String>,
    ) -> Option<Check> {
        if t.equipment.is_empty() {
            return self.fe_with(t, placed, loads, case, weather, false, notes);
        }
        let with = self.fe_with(t, placed, loads, case, weather, true, notes);
        let mut more = Vec::new();
        let without = self.fe_with(t, placed, loads, case, weather, false, &mut more);
        let (governing, bare) = crate::equipment::larger(with, without);
        if bare {
            // What that solve alone says, once.
            more.retain(|n| !notes.contains(n));
            notes
                .extend((more.into_iter()).map(|n| format!("{n} ({})", crate::equipment::WITHOUT)));
        }
        governing
    }

    /// The check of [`Analyses::fe`] with its equipment (`equipped`) or
    /// without it.
    #[allow(clippy::too_many_arguments)]
    fn fe_with(
        &self,
        t: &StructureType,
        placed: Option<&ohl_line::Structure>,
        loads: &[Factored],
        case: &LoadCase,
        weather: Option<&WeatherCase>,
        equipped: bool,
        notes: &mut Vec<String>,
    ) -> Option<Check> {
        let extension = placed.and_then(|s| s.extension.as_deref());
        let no_legs = ohl_structures::LegChoice::new();
        let legs = placed.map_or(&no_legs, |s| &s.legs);
        // Its own model with its legs, or when the extension changes it.
        let key = self.key_of(t, extension, legs);
        let model = match self.models.get(&key)? {
            Ok(m) => m,
            Err(e) => {
                notes.push(format!(
                    "model: NOT ON THE SAFE SIDE: not read, so its members are not checked and an \
                     overload there would not be found; mend it: {e}"
                ));
                return None;
            }
        };
        if self.legs_left_out(t, extension, legs) {
            let n = legs_not_modelled(t, legs);
            if !notes.contains(&n) {
                notes.push(n);
            }
        }
        // The members are a plugin's to check: in the first pass of the
        // run only these structures are solved (and kept for the
        // plugin's one call).
        let by_plugin = model.capacity_plugin.is_some();
        let collecting = self.plugin_runs.lock().expect("not poisoned").collecting;
        if collecting && !by_plugin {
            return None;
        }
        let run_key = (placed.map_or(String::new(), |s| s.id.clone()), t.id.clone());
        // Which form the member ends were taken in, as OHL-Structure says
        // it (joint details asked for below level 4: not applied, said).
        if let Some(n) = model.joint_use.note() {
            let n = format!("model: {n}");
            if !notes.contains(&n) {
                notes.push(n);
            }
        }
        for n in &model.bolt_grade_notes {
            let n = format!("model: {n}");
            if !notes.contains(&n) {
                notes.push(n);
            }
        }
        let mut nodal = Vec::new();
        // The loads along members put on their joints as halves (ice,
        // snow, member wind): for the bending between joints.
        let mut spread: Vec<(usize, [f64; 3])> = Vec::new();
        let refused = |why: String| {
            Some(Check {
                method: Method::Fe,
                usage: f64::INFINITY,
                governs: format!("model: {why}"),
                incomplete: false,
                approximate: false,
                not_safe: 0,
            })
        };
        for (label, [tr, lo, ve], extra) in loads {
            let force = [*tr, *lo, -ve];
            // The placed structure's attachment point: its own link (a
            // relink, an offset) over the type's (2026-10-21).
            // (One rule with the structure's stiffness at its points:
            // crate::flexibility.)
            let point = placed.and_then(|s| s.point(label));
            let link = crate::flexibility::placed_link(placed, label);
            // Linked to no joint (the placed structure's point unlinked, or
            // the type's point standing alone): allowed, its loads left out
            // and said not on the safe side (decided 2026-11-15).
            let alone = link == ohl_structures_fe::condense::Link::Unlinked
                || (link == ohl_structures_fe::condense::Link::Type
                    && model.unlinked_points.iter().any(|l| l == label));
            if alone {
                let n = format!("model: {}", ohl_structures::unlinked_words(&[label]));
                if !notes.contains(&n) {
                    notes.push(n);
                }
                continue;
            }
            let at = model.attachment_load(label, &link, force);
            match at {
                Some(mut at) => {
                    // The moment of the loads acting away from the point (a
                    // post insulator's top and middle, decided 2026-11-14):
                    // at the joint where a frame member meets it, else left
                    // out and said (as an offset's).
                    if extra.iter().any(|m| m.abs() > 1e-9) {
                        match at.loads.first_mut() {
                            Some(n) if model.frame_at(n.node) => {
                                for (sum, m) in n.moment.iter_mut().zip(extra) {
                                    *sum += m;
                                }
                            }
                            _ => notes.push(format!(
                                "model: attachment point {label}: the moment of the post \
                                 insulator on it ({:.2} kN m) left out — NOT ON THE SAFE \
                                 SIDE: no member that is always a frame meets its joint (trusses or tension-only \
                                 members only), so the members there can carry more than \
                                 computed; make it a frame joint",
                                extra.iter().map(|m| m * m).sum::<f64>().sqrt() / 1e3
                            )),
                        }
                    }
                    nodal.extend(at.loads);
                    notes.extend(at.note.map(|n| format!("model: {n}")));
                }
                // An attachment point no joint of the model carries:
                // refused, not left out.
                None if point.is_some() => {
                    return refused(format!(
                        "attachment point {label}: no joint of the model carries it"
                    ));
                }
                None => notes.push(format!(
                    "model: NOT ON THE SAFE SIDE: no node for point {label}: its load is left \
                     out, so the members can carry more than computed; link the point to a joint"
                )),
            }
        }
        // The loads on the structure's own body (ice, snow, member wind),
        // factored.
        let own = self.body_loads(&key, model, t, placed, case, weather, true, notes);
        nodal.extend(own.nodal);
        spread.extend(own.spread);
        if equipped {
            // (What the case says of its ice and snow is said of the body's.)
            let (on, _) = OnEquipment::of(case, weather, placed, true);
            let dz = equipment::raised(t, placed.and_then(|s| s.extension.as_deref()));
            let mut said = Vec::new();
            nodal.extend(equipment::on_joints(t, model, &on, &mut said));
            said.extend(equipment::said_on_members(t, &on, dz));
            for n in said {
                let n = format!("model: {n}");
                if !notes.contains(&n) {
                    notes.push(n);
                }
            }
        }
        let loads = Loads {
            nodal,
            member: spread,
            self_weight: if model.analysis.self_weight {
                case.vertical
            } else {
                0.0
            },
            prescribed: Vec::new(),
        };
        // The placed structure's measured foot movements (decided
        // 2026-11-16): solved with and without them, each member's larger
        // usage kept — the members' forces of a differential settlement
        // added where they load a member, never taken to relieve one (on
        // the safe side: the measurement's own error, a movement that
        // grows or goes back).
        let feet = match crate::feet::on_model(model, placed) {
            Ok(f) => f,
            Err(e) => {
                notes.push(format!(
                    "model: NOT ON THE SAFE SIDE: foot movements not taken — {e}; a settlement \
                     adds forces in the members, so their usage can be too low; fix this to \
                     take them"
                ));
                None
            }
        };
        if let Some(f) = &feet {
            let n = format!(
                "model: foot movements {} imposed on its supports — each member's larger usage \
                 of with and without them (a settlement's forces on the safe side)",
                f.summary
            );
            if !notes.contains(&n) {
                notes.push(n);
            }
            for n in &f.notes {
                let n = format!("model: {n}");
                if !notes.contains(&n) {
                    notes.push(n);
                }
            }
        }
        let moved_loads = feet.as_ref().map(|f| Loads {
            prescribed: f.prescribed.clone(),
            ..loads.clone()
        });
        if let Some(e) = self.plugin_errors.get(&key) {
            // The plugin is not installed (or has no such method): the
            // check is refused, the plugin named.
            return refused(e.clone());
        }
        let solve = || {
            let budget = ohl_structures_fe::default_budget();
            let plain = ohl_structures_fe::analyse(model, &loads, case.strength, &budget)
                .map_err(|e| ohl_structures_fe::refusal_text(model, &e))?;
            let Some(moved) = &moved_loads else {
                return Ok(plain);
            };
            let (s, with) = ohl_structures_fe::analyse(model, moved, case.strength, &budget)
                .map_err(|e| {
                    format!(
                        "with its foot movements: {}",
                        ohl_structures_fe::refusal_text(model, &e)
                    )
                })?;
            Ok((s, ohl_structures_fe::feet::larger_usage(&plain.1, with)))
        };
        let mut plugin_note = None;
        let solved = if !by_plugin {
            solve()
        } else if collecting {
            // Both solves kept (with foot movements): the plugin takes each
            // member's larger usage of the two, as the core's methods do.
            let budget = ohl_structures_fe::default_budget();
            let solution = ohl_structures_fe::analyse(model, &loads, case.strength, &budget)
                .map_err(|e| ohl_structures_fe::refusal_text(model, &e))
                .and_then(|(plain, _)| match &moved_loads {
                    None => Ok((plain, None)),
                    Some(moved) => ohl_structures_fe::analyse(model, moved, case.strength, &budget)
                        .map(|(s, _)| (plain, Some(s)))
                        .map_err(|e| {
                            format!(
                                "with its foot movements: {}",
                                ohl_structures_fe::refusal_text(model, &e)
                            )
                        }),
                });
            self.plugin_runs
                .lock()
                .expect("not poisoned")
                .kept
                .entry(run_key)
                .or_default()
                .push(Kept {
                    key: key.clone(),
                    case: case.name.clone(),
                    strength: case.strength,
                    self_weight: loads.self_weight,
                    solution,
                    checked: None,
                });
            return None;
        } else {
            // The second pass: the solve kept, with the plugin's usage.
            let mut runs = self.plugin_runs.lock().expect("not poisoned");
            let n = {
                let n = runs.taken.entry(run_key.clone()).or_default();
                *n += 1;
                *n - 1
            };
            match runs.kept.get_mut(&run_key).and_then(|k| k.get_mut(n)) {
                Some(k) => match (
                    std::mem::replace(&mut k.solution, Err("taken".into())),
                    k.checked.take(),
                ) {
                    (Err(e), _) => Err(e),
                    (Ok(_), Some(Err(e))) => Err(e),
                    (Ok((plain, moved)), Some(Ok((usage, note)))) => {
                        let s = moved.unwrap_or(plain);
                        plugin_note = Some(note);
                        Ok((s, usage))
                    }
                    // No plugin was called: the core's own words (every
                    // member not checked).
                    (Ok((plain, moved)), None) => {
                        let s = moved.unwrap_or(plain);
                        let usage = ohl_structures_fe::member_usage(model, &s, case.strength);
                        Ok((s, usage))
                    }
                },
                // Not kept in the first pass (it never asked for this
                // solve): solved now, every member not checked, said.
                None => solve(),
            }
        };
        match solved {
            Ok((solution, usage)) => {
                if let Some(note) = plugin_note {
                    let n = format!("model: {note}");
                    if !notes.contains(&n) {
                        notes.push(n);
                    }
                }
                if let Some(note) = ohl_member_check::no_density_note(model) {
                    notes.push(format!("model: {note}"));
                }
                if let Some(note) = ohl_structures_fe::dead_load_note(model) {
                    notes.push(format!("model: {note}"));
                }
                if let Some(note) = ohl_structures_fe::stabilisation_note(model, &solution) {
                    notes.push(format!("model: {note}"));
                }
                if let Some(note) = ohl_structures_fe::tension_only_note(model, &solution) {
                    notes.push(format!("model: {note}"));
                }
                // Tension-only members kept active (their set did not
                // settle, the solver's last resort): the check is
                // approximate. Bowed and slack ones are in the note above.
                if let Some(note) = ohl_structures_fe::kept_active_note(model, &solution) {
                    notes.push(format!("model: {note}"));
                }
                if let Some(note) = ohl_structures_fe::convergence_note(&solution) {
                    notes.push(format!("model: {note}"));
                }
                // Joints moved far relative to their own members (a local
                // near-mechanism; decided 2026-11-15): a warning.
                if let Some(note) = ohl_structures_fe::local_displacement_note(model, &solution) {
                    notes.push(format!("model: {note}"));
                }
                // The climbing check (optional, alone: not a load case,
                // not in the usage; decided 2026-11-15): said once.
                if let Some(note) = ohl_structures_fe::check::climbing_note(
                    model,
                    &ohl_structures_fe::check::climbing_check(model),
                ) {
                    let n = format!("model: {note}");
                    if !notes.contains(&n) {
                        notes.push(n);
                    }
                } else if model.analysis.climbing_load.is_none() {
                    notes.push(format!("model: {}", ohl_member_check::NO_CLIMBING_LOAD));
                }
                // Members cut at an attachment point whose bracing may give
                // a longer buckling length: said once (2026-12-25).
                // Single angles as frames, a self-weight switched off: the same.
                for note in [
                    ohl_member_check::cut::cut_members_note(model),
                    ohl_member_check::angle_frames_note(model),
                    ohl_member_check::no_self_weight_note(model),
                ]
                .into_iter()
                .flatten()
                {
                    let n = format!("model: {note}");
                    if !notes.contains(&n) {
                        notes.push(n);
                    }
                }
                // Eccentric member ends (connection shifts): those whose
                // moment was left out at a joint only bars meet.
                if let Some(note) = ohl_structures_fe::eccentricity_note(model, &solution) {
                    notes.push(format!("model: {note}"));
                }
                // The simple check is said (unsafe); ASCE 10-97, the
                // default, says its assumptions in what governs.
                if model.analysis.capacity == ohl_structures_fe::CapacityMethod::Simple {
                    notes.push(format!(
                        "model: NOT ON THE SAFE SIDE: {}",
                        ohl_structures_fe::check::capacity_note(model, &usage)
                    ));
                }
                // Members whose check is not on the safe side: said, with
                // which (decided 2026-11-08).
                let unsafe_members: Vec<String> = usage
                    .iter()
                    .filter(|u| ohl_member_check::marked(&u.governs))
                    .map(|u| model.members[u.member].id.clone())
                    .collect();
                if !unsafe_members.is_empty() {
                    const NAMED: usize = 10;
                    notes.push(format!(
                        "model: NOT ON THE SAFE SIDE: {} member(s) with part of their check not \
                         done or a limit of the code exceeded (their usage may be too low; what \
                         governs each says which and what to give for it): {}{}",
                        unsafe_members.len(),
                        unsafe_members[..unsafe_members.len().min(NAMED)].join(", "),
                        if unsafe_members.len() > NAMED {
                            ", …"
                        } else {
                            ""
                        }
                    ));
                }
                // The joints are OHL-Structure's to check (2026-12-21: said;
                // before, no word that a usage here is the members' alone).
                if !t.plates.is_empty() || !t.connections.is_empty() {
                    notes.push(
                        "model: the members alone: the bolts, plates and welds of its joints are \
                         checked in OHL-Structure (Results), not here"
                            .to_owned(),
                    );
                }
                // Members without any usage: no capacity known (2026-12-21:
                // before, passed over). Not the modelling members, which the
                // file says are not to be checked.
                let bare: Vec<String> = usage
                    .iter()
                    .filter(|u| {
                        u.usage.is_none()
                            && u.governs != ohl_structures_fe::check::NOT_CHECKED
                            && !u.governs.starts_with(ohl_member_check::NOT_CHECKED)
                    })
                    .map(|u| model.members[u.member].id.clone())
                    .collect();
                if !bare.is_empty() {
                    const NAMED: usize = 10;
                    notes.push(format!(
                        "model: NOT ON THE SAFE SIDE: {} member(s) not checked, no capacity known \
                         for them, so an overload there would not be found; give their material's \
                         yield strength or their allowable forces: {}{}",
                        bare.len(),
                        bare[..bare.len().min(NAMED)].join(", "),
                        if bare.len() > NAMED { ", …" } else { "" }
                    ));
                }
                // Members a plugin was to check and gave no result for
                // (or no plugin ran): never passing, said with which.
                let unchecked: Vec<String> = usage
                    .iter()
                    .filter(|u| {
                        u.usage.is_none() && u.governs.starts_with(ohl_member_check::NOT_CHECKED)
                    })
                    .map(|u| model.members[u.member].id.clone())
                    .collect();
                if !unchecked.is_empty() {
                    const NAMED: usize = 10;
                    notes.push(format!(
                        "model: {}: {} member(s) without a result of the member check{}, so an \
                         overload there would not be found (each member's line says why): {}{}",
                        ohl_member_check::NOT_CHECKED,
                        unchecked.len(),
                        model
                            .capacity_plugin
                            .as_ref()
                            .map_or(String::new(), |p| format!(" ({})", p.name())),
                        unchecked[..unchecked.len().min(NAMED)].join(", "),
                        if unchecked.len() > NAMED { ", …" } else { "" }
                    ));
                }
                match worst(&usage) {
                    Some(w) => Some(Check {
                        method: Method::Fe,
                        usage: w.usage.unwrap_or(0.0),
                        governs: format!("member {} {}", model.members[w.member].id, w.governs),
                        incomplete: false,
                        approximate: !solution.kept_active.is_empty(),
                        not_safe: usage
                            .iter()
                            .filter(|u| ohl_member_check::marked(&u.governs))
                            .count()
                            + unchecked.len()
                            + bare.len(),
                    }),
                    // No member checked at all: not a pass.
                    None if !unchecked.is_empty() => Some(Check {
                        method: Method::Fe,
                        usage: f64::INFINITY,
                        governs: format!(
                            "model: {}: no member has a result of the member check, so no \
                             overload would be found (each member's line says why)",
                            ohl_member_check::NOT_CHECKED
                        ),
                        incomplete: false,
                        approximate: false,
                        not_safe: unchecked.len(),
                    }),
                    None => {
                        notes.push("model: no member has a capacity".into());
                        None
                    }
                }
            }
            Err(e) => Some(Check {
                method: Method::Fe,
                usage: f64::INFINITY,
                governs: format!("model: {e}"),
                incomplete: false,
                approximate: false,
                not_safe: 0,
            }),
        }
    }

    /// The loads on the structure's own body in load case `case` as the
    /// finite-element check puts them on the joints of `model` (its key
    /// `key`, type `t`, placed as `placed`): the ice and snow on its
    /// members and the member wind (the ice widening the members), each
    /// with its notes — factored as the check takes them (the vertical
    /// factor on ice and snow, the body wind's factor), or unfactored
    /// (`factored` false: the structure's own deflection in the line's
    /// coupled solve, calculation level 3, plan §4.6).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn body_loads(
        &self,
        key: &(String, Option<String>),
        model: &ohl_structures_fe::Model,
        t: &StructureType,
        placed: Option<&ohl_line::Structure>,
        case: &LoadCase,
        weather: Option<&WeatherCase>,
        factored: bool,
        notes: &mut Vec<String>,
    ) -> BodyLoads {
        let vertical = if factored { case.vertical } else { 1.0 };
        let mut nodal = Vec::new();
        let mut spread: Vec<(usize, [f64; 3])> = Vec::new();
        // Ice and snow on the members (version 4), times the vertical
        // factor; the ice widens the members for the wind.
        let mut widening = Vec::new();
        if let Some(w) = weather
            && case.ices_or_snows(w)
        {
            let ice = match case.structure_ice_at(w, placed) {
                Ok(i) => i,
                Err(e) => {
                    notes.push(format!(
                        "model: NOT ON THE SAFE SIDE: no ice on its members, so they can carry \
                         more than computed: {e}"
                    ));
                    None
                }
            };
            let snow = match case.structure_snow_at(placed) {
                Ok(s) => s,
                Err(e) => {
                    notes.push(format!("model: {e}"));
                    None
                }
            };
            if let Some(left_out) = case.structure_snow_not_given(placed) {
                notes.push(format!("model: {left_out}"));
            }
            if let Some(beyond) = case.structure_snow_beyond(placed) {
                notes.push(format!("model: {beyond}"));
            }
            let weights = body_weights(model, ice, snow.map(|s| s.load()));
            if let Some(i) = ice {
                notes.push(format!(
                    "model: {}ice {:.0} mm of {:.0} kg/m³ on {} member(s), {:.2} kN{}",
                    if case.takes_local_ice(w) {
                        "the structure's local "
                    } else {
                        ""
                    },
                    i.thickness * 1000.0,
                    i.density,
                    weights.iced,
                    weights.ice / 1000.0,
                    if weights.bare > 0 {
                        format!(
                            " ({} member(s) without a profile from the cross-section library: no ice on them, NOT ON THE SAFE SIDE — the ice load is too low there; give them a profile)",
                            weights.bare
                        )
                    } else {
                        String::new()
                    }
                ));
            }
            if let Some(s) = snow {
                notes.push(format!(
                    "model: snow q = μ·C_e·C_T·s_k = {:.2} × {:.2} kN/m² = {:.2} kN/m² on the \
                     members' plan, {:.2} kN",
                    s.factor,
                    s.ground / 1000.0,
                    s.load() / 1000.0,
                    weights.snow / 1000.0
                ));
                notes.push(format!(
                    "model: NOT ON THE SAFE SIDE: {}",
                    ohl_structures::SNOW_BRIDGING
                ));
            }
            nodal.extend(weights.nodal.iter().map(|l| {
                let mut l = *l;
                l.force[2] *= vertical;
                l
            }));
            spread.extend(
                weights
                    .member
                    .iter()
                    .map(|(k, f)| (*k, f.map(|x| x * vertical))),
            );
            if ice.is_some() {
                widening = weights.widening;
            }
        }
        // Members without a profile take no wind (2026-12-21: before, not
        // said, and nothing at all where none has one).
        if let Some(w) = weather
            && case.structure_wind_at(w, placed).factored() > 0.0
        {
            let bare = model
                .members
                .iter()
                .filter(|m| model.sections[m.section].profile.is_none())
                .count();
            if bare > 0 {
                notes.push(format!(
                    "model: NOT ON THE SAFE SIDE: no wind on {} without a profile of the \
                     cross-section library: the wind load on the body is too low, so the \
                     members can carry more than computed{}; give their sections from the \
                     library",
                    if bare == model.members.len() {
                        "its body, every member being".to_owned()
                    } else {
                        format!("{bare} member(s)")
                    },
                    if t.wind.is_some() {
                        " (the type's wind bands are not in the model)"
                    } else {
                        ""
                    }
                ));
            }
        }
        if let Some(w) = weather
            && model.has_profiles()
        {
            // The wind blows from the case's direction (by default across
            // the line, from the right: to −x). The pressure and factor
            // are the structures' of the load case
            // (LoadCase::structure_wind_at); drag and shielding factors
            // from the section library's [wind] when given (else the
            // model's drag, else the shapes' coefficients of the standard, SIA 261 by the
            // bundled plugin, no shielding).
            let body = case.structure_wind_at(w, placed);
            let setup = ohl_structures_fe::wind::MemberWindSetup::with_faces(
                model,
                self.wind.as_ref(),
                ohl_member_check::load_values::wind(),
                self.faces.get(key).cloned().unwrap_or_default(),
            );
            let [tx, ty] = body.towards_xy();
            let pressure = if factored {
                body.factored()
            } else {
                body.pressure
            };
            let wind = setup.wind_iced(pressure, [tx, ty, 0.0], &widening);
            if !wind.loads.is_empty() {
                let total = wind.total();
                notes.push(format!(
                    "model: member wind from the section profiles, {:.1} kN {}{}{}",
                    total[0].hypot(total[1]) / 1000.0,
                    if body.has_longitudinal() {
                        format!(
                            "{} ({:.1} kN along the line)",
                            body.direction.words(),
                            total[1].abs() / 1000.0
                        )
                    } else {
                        "across the line".to_owned()
                    },
                    if t.wind.is_some() {
                        " (the type's wind bands not in the model)"
                    } else {
                        ""
                    },
                    if body.is_own() {
                        format!(
                            " ({}: {} Pa × {})",
                            body.origin(),
                            body.pressure,
                            body.factor
                        )
                    } else {
                        String::new()
                    }
                ));
                notes.extend(wind.notes.iter().map(|n| format!("model: {n}")));
                spread.extend(wind.member_forces());
                nodal.extend(wind.loads);
            }
        }
        BodyLoads { nodal, spread }
    }

    /// The pole check of a structure of type `t`: the loads at the type's
    /// attachment points, the structures' wind of the case on the pole
    /// ([`LoadCase::structure_wind`], times the pole's drag).
    pub fn pole(
        &self,
        t: &StructureType,
        placed: Option<&ohl_line::Structure>,
        loads: &[Factored],
        case: &LoadCase,
        weather: Option<&WeatherCase>,
        notes: &mut Vec<String>,
    ) -> Option<Check> {
        let pole = match self.poles.get(&t.id)? {
            Ok(p) => p,
            Err(e) => {
                notes.push(format!(
                    "pole: NOT ON THE SAFE SIDE: not read, so it is not checked and an overload \
                     would not be found; mend it: {e}"
                ));
                return None;
            }
        };
        // The pole's own weight in the P-Delta model times the vertical
        // factor, as the members' own weight in the fe check (physics
        // review 2026-10-26).
        let mut on_pole = PoleCase::new(case.strength, case.vertical);
        // On an extension its real ground is lower (2026-12-21).
        on_pole.raised = placed
            .and_then(|s| t.extension(s.extension.as_deref()?))
            .map_or(0.0, |e| e.dz.si());
        for (label, [tr, lo, ve], extra) in loads {
            // A post insulator's moment (decided 2026-11-14): taken at its
            // point, bending and twisting the pole below it (2026-11-25;
            // before, left out and said NOT ON THE SAFE SIDE).
            // (A wire clamped on the pole too: its load comes under its
            // own label.)
            let point = t.load_local(label, None);
            if point.is_some() && extra.iter().any(|m| m.abs() > 1e-9) {
                notes.push(format!(
                    "pole: point {label}: the moment of the post insulator on it ({:.2} kN m) \
                     taken at the point (it bends and twists the pole below it)",
                    extra.iter().map(|m| m * m).sum::<f64>().sqrt() / 1e3
                ));
            }
            match point {
                Some(point) => on_pole.loads.push(PoleLoad {
                    point,
                    force: [*tr, *lo, -ve],
                    moment: *extra,
                }),
                None => notes.push(format!(
                    "pole: NOT ON THE SAFE SIDE: point {label} is not in the type: its load is \
                     left out, so the pole can carry more than computed; give the type the point"
                )),
            }
        }
        // Ice on the shaft (version 4), times the vertical factor; the
        // wind on the iced pole: its pressure times (D + 2t)/D at the top,
        // the largest ratio (conservative).
        if let Some(w) = weather {
            match case.structure_ice_at(w, placed) {
                Ok(Some(ice)) => {
                    let total = on_pole.put_ice(pole, ShaftIce::Layer(ice), case.vertical);
                    notes.push(format!(
                        "pole: {}ice {:.0} mm of {:.0} kg/m³ on the shaft, {:.2} kN; its wind \
                         times {:.3} ((D + 2t)/D at the top, conservative)",
                        if case.takes_local_ice(w) {
                            "the structure's local "
                        } else {
                            ""
                        },
                        ice.thickness * 1000.0,
                        ice.density,
                        total / 1000.0,
                        on_pole.iced(pole)
                    ));
                }
                Ok(None) => {}
                Err(e) => notes.push(format!(
                    "pole: NOT ON THE SAFE SIDE: no ice on the shaft, so the pole can carry more \
                     than computed: {e}"
                )),
            }
            if case.on_structure.snow {
                notes.push(format!("pole: {}", crate::pole::no_snow_note(t)));
            }
        }
        // The wind blows from the case's direction (by default across the
        // line, from the right: to −x).
        on_pole.wind = weather.map_or([0.0; 2], |w| {
            let body = case.structure_wind_at(w, placed);
            if body.is_own() && body.factored() > 0.0 {
                notes.push(format!(
                    "pole: wind {} Pa × {} ({})",
                    body.pressure,
                    body.factor,
                    body.origin()
                ));
            }
            let [tx, ty] = body.towards_xy();
            [tx * body.factored(), ty * body.factored()]
        });
        if let Some(n) = crate::pole::bands_note(t, on_pole.wind) {
            notes.push(format!("pole: {n}"));
        }
        // What the case puts on its equipment (2026-12-27).
        let (on, said) = if t.equipment.is_empty() {
            Default::default()
        } else {
            OnEquipment::of(case, weather, placed, true)
        };
        notes.extend(
            (said.into_iter())
                .chain(equipment::said_on_pole(
                    t,
                    &on,
                    equipment::raised(t, placed.and_then(|s| s.extension.as_deref())),
                ))
                .map(|n| format!("pole: {n}")),
        );
        // A tilted base (the measured foot movements, decided 2026-11-16):
        // the pole and its loads lean; the larger usage of with and
        // without the lean is kept (on the safe side).
        match crate::feet::on_pole(placed) {
            Ok(base) => {
                on_pole.lean = base.map_or([0.0; 2], ohl_structures_fe::feet::pole_lean);
            }
            Err(e) => {
                notes.push(format!(
                    "pole: NOT ON THE SAFE SIDE: foot movements not taken — {e}; a lean adds \
                     moment in the pole, so its usage can be too low; fix this to take them"
                ));
            }
        }
        // Its shaft by its design code's plugin: one call per structure and
        // load case (upright and leaning, and every way its equipment's loads
        // can act, in it).
        let (dir, code) = self.pole_codes.get(&t.id)?;
        let ways = equipment::ways(&on_pole, t, &on);
        let budget = ohl_structures_fe::default_budget();
        let checked = crate::pole::check_demands(
            pole,
            (ways.iter())
                .map(|w| w.case.demand(&case.name, pole, &budget))
                .collect(),
            code.get_or_init(|| ohl_member_check::pole::find(pole, Some(dir))),
        );
        let words: Vec<&str> = ways.iter().map(|w| w.words.as_str()).collect();
        let checked = equipment::worst(&words, checked).map(|(_, c)| c);
        if on_pole.lean != [0.0; 2] {
            notes.push(format!(
                "pole: its base tilted ({:.3}° to the right, {:.3}° ahead; foot movements): \
                 the larger usage of leaning and upright",
                on_pole.lean[0].to_degrees(),
                on_pole.lean[1].to_degrees()
            ));
        }
        Some(match checked {
            Ok((c, _)) => Check {
                method: Method::Pole,
                usage: c.usage,
                // Without P-Delta (no elasticity): not all on the
                // safe side, never shown as passing.
                not_safe: usize::from(ohl_structures_fe::check::not_safe(&c.governs)),
                governs: format!("pole {}: {}", pole.id, c.governs),
                incomplete: false,
                approximate: false,
            },
            Err(e) => Check {
                method: Method::Pole,
                usage: f64::INFINITY,
                // A code not there: not checked, never a pass.
                not_safe: usize::from(e.contains(ohl_member_check::NOT_CHECKED)),
                governs: e,
                incomplete: false,
                approximate: false,
            },
        })
    }
}

#[cfg(test)]
thread_local! {
    /// How often this thread read the models ([`Analyses::load_for`]).
    pub(crate) static LOADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
