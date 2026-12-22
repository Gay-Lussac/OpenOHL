// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation judged by a norm plugin (the `foundation-check` interface,
//! 2026-12-22; built, in active development, not approved yet).
//!
//! The calculator knows no norm, and the plugin changes no value:
//!
//! 1. the plugin names its situations: load cases, factors, limits;
//! 2. **the factors are put on here** ([`Calculated::changes`] and
//!    [`Calculated::cases`] keep each with its clause) and every situation is
//!    calculated on its own;
//! 3. the plugin judges the results.
//!
//! **Never a pass by silence.** A situation that could not be calculated, a
//! foot without a verdict, a way a footing can fail that was not calculated,
//! a load case without a result or not complete, a case the norm asks for
//! and does not find: each is listed
//! ([`Checked::not_judged`]) and the outcome is then not
//! [`Outcome::Kept`]. A plugin that fails gives a [`Checked`] with why.

use std::path::{Path, PathBuf};

use ohl_core::units::{Angle, Density, Stress};
use ohl_foundation_calc::result::Results;
use ohl_foundation_calc::{Input, RotationLimit, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::SupportLoads;
use ohl_foundation_model::origin::Given;
use ohl_foundation_model::units::ForcePerVolume;
use ohl_plugins::foundation_check::{self as wit, Place, Quantity};
use ohl_plugins::{PluginError, WasmHost};
use serde::Serialize;

pub use crate::check_report::{lines, report};
use crate::sent;

/// The folder beside a foundation file where its plugins and their
/// parameter files (`<plugin>.toml`) are looked for.
pub const BESIDE: &str = "Plugins";

/// How the marks of what is not on the safe side begin.
pub(crate) const UNSAFE: &str = "NOT ON THE SAFE SIDE";

/// Said with every factor put on a structure's reactions.
const IN_PROPORTION: &str = "NOT ON THE SAFE SIDE where the structure does not answer its loads \
     in proportion (second-order effects, members that only take tension): the factors are put on \
     what it gives its feet, not on its own loads, and under larger loads it leans more and gives \
     more than in proportion; safe once the structure is solved for load cases that hold the \
     factors";

/// A method of a norm plugin, found and ready.
pub struct Norm {
    host: WasmHost,
    dir: PathBuf,
    /// The plugin and its version.
    plugin: String,
    version: String,
    method: wit::FoundationMethod,
    /// The text of its parameter file ("" none).
    parameters: String,
}

impl Norm {
    /// The norm `asked` for, `plugin` or `plugin/method` (a plugin with one
    /// method needs no name): the plugin looked for by its name in
    /// `Plugins/` in the folder `beside`, then in the user's plugin folder.
    /// The error names it and where it was looked for: nothing else is
    /// taken in its place.
    pub fn find(asked: &str, beside: &Path) -> Result<Self, String> {
        let (plugin, method) = match asked.split_once('/') {
            Some((p, m)) => (p, Some(m)),
            None => (asked, None),
        };
        let mut roots = vec![beside.join(BESIDE)];
        if let Some(s) = ohl_plugins::shared_storage_dir() {
            roots.push(ohl_plugins::user_dir(&s));
        }
        let found = (roots.iter().flat_map(|r| ohl_plugins::discover(r)))
            .find(|f| f.manifest.as_ref().is_ok_and(|m| m.plugin.name == plugin))
            .ok_or_else(|| {
                let looked: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
                format!(
                    "plugin \"{plugin}\" is not installed (looked in: {}); the foundation is not \
                     checked by another one in its place",
                    looked.join(", ")
                )
            })?;
        let why = |e: PluginError| format!("plugin \"{plugin}\": {e}");
        let host = WasmHost::new().map_err(why)?;
        let methods = (host.foundation_methods(&found.dir).map_err(why)?)
            .filter(|m| !m.is_empty())
            .ok_or_else(|| {
                format!(
                    "plugin \"{plugin}\" gives no foundation check (not built, or built without \
                     the foundation-check export)"
                )
            })?;
        let names: Vec<&str> = methods.iter().map(|m| m.name.as_str()).collect();
        let at = match method {
            Some(m) => names.iter().position(|n| *n == m).ok_or(format!(
                "plugin \"{plugin}\" has no method \"{m}\" (it gives: {})",
                names.join(", ")
            ))?,
            None if names.len() == 1 => 0,
            None => {
                return Err(format!(
                    "plugin \"{plugin}\" gives several methods, name one as {plugin}/method: {}",
                    names.join(", ")
                ));
            }
        };
        let file = roots[0].join(format!("{plugin}.toml"));
        let parameters = if file.is_file() {
            std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?
        } else {
            String::new()
        };
        Ok(Self {
            host,
            plugin: plugin.to_owned(),
            version: (found.manifest.as_ref()).map_or(String::new(), |m| m.plugin.version.clone()),
            dir: found.dir,
            method: methods[at].clone(),
            parameters,
        })
    }
}

/// What a check came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Every clause judged is kept and nothing is left open.
    Kept,
    /// One at least is not kept.
    NotKept,
    /// None broken, and something could not be judged.
    NotJudged,
}

/// A load case in a situation, with its factors.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Used {
    /// Its title.
    pub case: String,
    /// On all but the structure's own weight.
    pub factor: f64,
    /// On that weight.
    pub weight_factor: f64,
    /// The clause.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// A value a factor was put on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    /// Of what ("layer 1 (gravel) of ground G").
    pub of: String,
    /// Which value.
    pub what: String,
    /// As given, with its unit.
    pub given: String,
    /// What was divided by.
    pub divided_by: f64,
    /// As calculated with.
    pub taken: String,
    /// The clause.
    pub source: String,
}

/// A situation and its calculation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Calculated {
    /// Its name.
    pub name: String,
    /// What for, with the clause.
    pub purpose: String,
    /// Its load cases.
    pub cases: Vec<Used>,
    /// The values changed for it.
    pub changes: Vec<Change>,
    /// The largest rotation (its tangent).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_limit: Option<f64>,
    /// The factor the plugin says it divides resistances by; not in the
    /// results.
    pub resistance_divide_by: f64,
    /// Why it was not calculated (none: it was).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_calculated: Option<String>,
    /// What applies to all of it.
    pub notes: Vec<String>,
    /// The results with its factors in them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub results: Option<Results>,
}

/// A verdict.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Judged {
    /// The clause.
    pub clause: String,
    /// What is checked.
    pub title: String,
    /// On what: "foot A", "every foot", "the whole structure".
    pub place: String,
    /// The situation, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub situation: Option<String>,
    /// The load case that governs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub case: Option<String>,
    /// Share of what is allowed (1 = 100 %).
    pub usage: Option<f64>,
    /// No resistance at all: beyond any usage (`usage` is none).
    pub no_resistance: bool,
    /// Whether it is kept (none: could not be judged).
    pub kept: Option<bool>,
    /// What is there, with its unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demand: Option<f64>,
    /// What is allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    /// The SI unit of both.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// How, in words.
    pub words: String,
    /// What makes it too favourable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_safe: Option<String>,
}

/// A foundation judged by one method of one plugin.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Checked {
    /// The plugin and its version.
    pub plugin: String,
    /// The version.
    pub version: String,
    /// The method, as files write it.
    pub method: String,
    /// As results name it.
    pub title: String,
    /// What it came to.
    pub outcome: Outcome,
    /// The verdicts.
    pub verdicts: Vec<Judged>,
    /// What could not be judged, each with why. Empty: nothing is open.
    pub not_judged: Vec<String>,
    /// What the check leaves out that makes it too favourable.
    pub not_safe: Vec<String>,
    /// The situations calculated for it.
    pub situations: Vec<Calculated>,
}

/// Judges the foundation of `input` by `norm`. `results`: its calculation
/// without a factor.
///
/// Expected cost: one calculation per situation, and two calls of the
/// plugin, each within its limits ([`ohl_plugins::Limits`]).
pub fn check(norm: &Norm, input: &Input, results: &Results) -> Checked {
    let mut out = Checked {
        plugin: norm.plugin.clone(),
        version: norm.version.clone(),
        method: norm.method.name.clone(),
        title: norm.method.title.clone(),
        outcome: Outcome::NotJudged,
        verdicts: Vec::new(),
        not_judged: Vec::new(),
        not_safe: Vec::new(),
        situations: Vec::new(),
    };
    if let Err(why) = judge(norm, input, results, &mut out) {
        out.not_judged.push(why);
    }
    let kept = |k| out.verdicts.iter().any(|v| v.kept == k);
    out.outcome = if kept(Some(false)) {
        Outcome::NotKept
    } else if kept(None) || !out.not_judged.is_empty() || out.verdicts.is_empty() {
        Outcome::NotJudged
    } else {
        Outcome::Kept
    };
    out
}

/// Fills `out`; the error is why nothing more could be judged.
fn judge(norm: &Norm, input: &Input, results: &Results, out: &mut Checked) -> Result<(), String> {
    let subject = sent::subject(input, &results.measures, &norm.parameters);
    if !norm.method.shapes.contains(&subject.shape.kind) {
        return Err(format!(
            "{} is not for this kind of foundation ({}); it is for: {}",
            norm.method.title,
            subject.shape.kind,
            norm.method.shapes.join(", ")
        ));
    }
    let gone = || "the plugin gives no foundation check any more".to_owned();
    let name = &norm.method.name;
    let basis = (norm.host.foundation_basis(&norm.dir, name, &subject))
        .map_err(|e| e.to_string())?
        .ok_or_else(gone)?;
    out.not_safe
        .extend(basis.not_safe.iter().map(|n| marked(n)));
    for f in &input.loads.failed {
        out.not_judged.push(format!(
            "load case \"{}\": the structure has no result for it ({})",
            f.case, f.why
        ));
    }
    (out.not_judged).extend(
        basis
            .needed
            .iter()
            .map(|n| format!("asked for and not there: {n}")),
    );
    let mut calculated = Vec::new();
    for (k, s) in basis.situations.iter().enumerate() {
        let (done, cases) = situation(s, input);
        match (&done.results, &done.not_calculated) {
            (Some(r), _) => {
                if input.foundation.footing.is_some() {
                    out.not_judged.extend(ways_open(&s.name, r));
                }
                calculated.push(sent::results(k, r, &cases));
            }
            (None, why) => out.not_judged.push(format!(
                "situation \"{}\" is not calculated: {}",
                s.name,
                why.as_deref().unwrap_or("no result")
            )),
        }
        out.situations.push(done);
    }
    let verdicts = (norm.host)
        .foundation_verdicts(&norm.dir, name, &subject, &basis, &calculated)
        .map_err(|e| e.to_string())?
        .ok_or_else(gone)?;
    // Every foot of every situation calculated.
    for r in &calculated {
        for foot in &subject.feet {
            let on = |v: &wit::Verdict| {
                v.situation == Some(r.situation)
                    && match &v.place {
                        Place::Foot(f) => f == foot,
                        Place::EveryFoot => true,
                        Place::WholeStructure => false,
                    }
            };
            if !verdicts.iter().any(on) {
                out.not_judged.push(format!(
                    "situation \"{}\", foot {foot}: the plugin gives no verdict",
                    basis.situations[r.situation as usize].name
                ));
            }
        }
    }
    out.verdicts = (verdicts.into_iter())
        .map(|v| judged(v, &basis, input.loads))
        .collect();
    Ok(())
}

/// The methods of footings that were not calculated. Each is another way to
/// fail, so none stands for another (those of a pole or a block are several
/// answers to one question).
fn ways_open(situation: &str, r: &Results) -> Vec<String> {
    let mut out = Vec::new();
    for m in (r.feet.iter().flat_map(|f| &f.methods)).chain(&r.whole) {
        let said = format!(
            "situation \"{situation}\", {}: not calculated: {}",
            m.title,
            m.missing.join("; ")
        );
        if !m.missing.is_empty() && !out.contains(&said) {
            out.push(said);
        }
    }
    out
}

/// `text` beginning with the mark, once.
fn marked(text: &str) -> String {
    if text.starts_with(UNSAFE) {
        text.to_owned()
    } else {
        format!("{UNSAFE}: {text}")
    }
}

/// A verdict in words. One said to be kept in a situation with a load case
/// that is not complete could be broken by what is missing: open.
fn judged(v: wit::Verdict, basis: &wit::BasisGiven, loads: &SupportLoads) -> Judged {
    let situation = v.situation.map(|s| &basis.situations[s as usize]);
    let incomplete = situation.and_then(|s| {
        (s.cases.iter().map(|c| &loads.cases[c.load_case as usize]))
            .flat_map(|c| (loads.cases.iter()).filter(|d| d.case == c.case))
            .find(|c| !c.incomplete.is_empty())
    });
    let mut kept = v.fulfilled;
    let mut words = v.words;
    if let Some(c) = incomplete
        && kept == Some(true)
    {
        kept = None;
        words += &format!(
            "; open: the loads of \"{}\" are not complete ({}), and with them it may not be kept",
            c.title(),
            c.incomplete.join("; ")
        );
    }
    let infinite = v.usage.is_some_and(f64::is_infinite);
    Judged {
        clause: v.clause,
        title: v.title,
        place: match v.place {
            Place::Foot(f) => format!("foot {f}"),
            Place::EveryFoot => "every foot".into(),
            Place::WholeStructure => "the whole structure".into(),
        },
        situation: situation.map(|s| s.name.clone()),
        case: v.load_case.map(|c| loads.cases[c as usize].title()),
        usage: v.usage.filter(|_| !infinite),
        no_resistance: infinite,
        kept,
        demand: v.demand,
        limit: v.limit,
        unit: v.unit,
        words,
        not_safe: v.not_safe.map(|n| marked(&n)),
    }
}

/// A situation calculated, and per load case of its results the index in
/// `input`'s.
fn situation(s: &wit::Situation, input: &Input) -> (Calculated, Vec<usize>) {
    let cases = every_solve(s, input.loads);
    let mut out = Calculated {
        name: s.name.clone(),
        purpose: s.purpose.clone(),
        cases: (cases.iter())
            .map(|(k, c)| Used {
                case: input.loads.cases[*k].title(),
                factor: c.factor,
                weight_factor: c.weight_factor,
                source: c.source.clone(),
            })
            .collect(),
        changes: Vec::new(),
        rotation_limit: s.rotation_limit,
        resistance_divide_by: s.resistance_divide_by,
        not_calculated: None,
        notes: Vec::new(),
        results: None,
    };
    if cases
        .iter()
        .any(|(_, c)| (c.factor, c.weight_factor) != (1.0, 1.0))
    {
        out.notes.push(IN_PROPORTION.to_owned());
    }
    let done = (|| {
        let loads = factored(input.loads, &cases)?;
        let mut ground = input.ground.clone();
        let mut foundation = input.foundation.clone();
        for g in &s.ground {
            change(&mut ground, &mut foundation, g, &mut out.changes);
        }
        let limit = s.rotation_limit.map(|tan| RotationLimit {
            tan,
            source: s.purpose.clone(),
        });
        calculate(&Input {
            foundation: &foundation,
            ground: &ground,
            loads: &loads,
            rotation_limit: limit.as_ref(),
            software: input.software,
        })?
        .only(&s.methods)
    })();
    match done {
        Ok(r) => out.results = Some(r),
        Err(why) => out.not_calculated = Some(why),
    }
    (out, cases.into_iter().map(|(k, _)| k).collect())
}

/// The load cases of a situation with every solve of each: a plugin does not
/// choose between them. A solve it names itself keeps its own factors.
fn every_solve(s: &wit::Situation, loads: &SupportLoads) -> Vec<(usize, wit::CaseUse)> {
    let mut out: Vec<(usize, wit::CaseUse)> = (s.cases.iter())
        .map(|c| (c.load_case as usize, c.clone()))
        .collect();
    for c in &s.cases {
        let name = &loads.cases[c.load_case as usize].case;
        for (k, d) in loads.cases.iter().enumerate() {
            if d.case == *name && !out.iter().any(|(o, _)| *o == k) {
                out.push((k, c.clone()));
            }
        }
    }
    out.sort_by_key(|(k, _)| *k);
    out
}

/// The loads of `cases` with their factors on them. The error: another
/// factor on the structure's weight, and what is from it is not known.
fn factored(loads: &SupportLoads, cases: &[(usize, wit::CaseUse)]) -> Result<SupportLoads, String> {
    let cases = (cases.iter())
        .map(|(k, c)| {
            let mut case = loads.cases[*k].clone();
            case.feet = case.factored(c.factor, c.weight_factor)?;
            // (Its share is not the one in the file any more.)
            case.of_weight = Vec::new();
            Ok(case)
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(SupportLoads {
        cases,
        ..loads.clone()
    })
}

/// Puts the factor of `g` on the values of `ground` and `foundation`, each
/// kept in `changes`. A value nobody gave stays missing, and the calculation
/// says so.
fn change(
    ground: &mut GroundProfile,
    foundation: &mut FoundationType,
    g: &wit::GroundChange,
    changes: &mut Vec<Change>,
) {
    let by = g.divide_by;
    let what = wit::quantity(g.quantity);
    let mut said = |of: &str, what: &str, given: String, taken: String| {
        changes.push(Change {
            of: of.to_owned(),
            what: what.to_owned(),
            given,
            divided_by: by,
            taken,
            source: g.source.clone(),
        });
    };
    if g.quantity == Quantity::ConcreteWeight {
        if let Some(d) = foundation
            .concrete
            .as_mut()
            .and_then(|c| c.density.as_mut())
        {
            let given = d.to_string();
            *d = Density::from_si(d.si() / by);
            let of = format!("foundation {}", foundation.id);
            said(&of, what, given, d.to_string());
        }
        return;
    }
    let mut volume = |of: &str, what: &str, v: &mut Option<Given<ForcePerVolume>>| {
        if let Some(v) = v {
            let given = v.value.to_string();
            v.value = ForcePerVolume::new(v.value.si() / by);
            said(of, what, given, v.value.to_string());
        }
    };
    if g.quantity == Quantity::Weight {
        for (of, l) in layers(ground, &g.layers) {
            volume(&of, what, &mut l.weight);
            volume(&of, "saturated weight", &mut l.weight_saturated);
        }
        if let Some((of, f)) = fill(foundation, &g.layers) {
            let mut dry = Some(f.weight.clone());
            volume(&of, what, &mut dry);
            f.weight = dry.unwrap_or_else(|| f.weight.clone());
            volume(&of, "saturated weight", &mut f.weight_saturated);
        }
        return;
    }
    if g.quantity == Quantity::Subgrade {
        for (of, l) in layers(ground, &g.layers) {
            volume(&of, what, &mut l.subgrade_at_2m);
            volume(&of, what, &mut l.subgrade_constant);
        }
        return;
    }
    // The tangent, not the angle.
    let mut angle = |of: &str, v: &mut Given<Angle>| {
        let degrees = |a: Angle| format!("φ' = {:.2}°", a.si().to_degrees());
        let given = degrees(v.value);
        v.value = Angle::from_si((v.value.si().tan() / by).atan());
        said(of, what, given, degrees(v.value));
    };
    if g.quantity == Quantity::FrictionTangent {
        for (of, l) in layers(ground, &g.layers) {
            if let Some(v) = &mut l.friction_angle {
                angle(&of, v);
            }
        }
        if let Some((of, f)) = fill(foundation, &g.layers) {
            angle(&of, &mut f.friction_angle);
        }
        return;
    }
    for (of, l) in layers(ground, &g.layers) {
        let v = match g.quantity {
            Quantity::Cohesion => &mut l.cohesion,
            Quantity::UndrainedStrength => &mut l.undrained_strength,
            Quantity::Stiffness => &mut l.stiffness,
            Quantity::BondStrength => &mut l.bond_strength,
            _ => &mut l.rock_strength,
        };
        if let Some(v) = v {
            let kpa = |s: Stress| format!("{:.2} kPa", s.si() / 1e3);
            let given = kpa(v.value);
            v.value = Stress::from_si(v.value.si() / by);
            said(&of, what, given, kpa(v.value));
        }
    }
}

/// The layers named (none: every one), each with its name.
fn layers<'a>(
    ground: &'a mut GroundProfile,
    named: &[u32],
) -> Vec<(String, &'a mut ohl_foundation_model::ground::Layer)> {
    let names: Vec<String> = (0..ground.layers.len())
        .map(|k| ground.layer_name(k))
        .collect();
    (names.into_iter().zip(&mut ground.layers).enumerate())
        .filter(|(k, _)| named.is_empty() || named.iter().any(|n| *n as usize == *k))
        .map(|(_, l)| l)
        .collect()
}

/// The fill of a footing's pit, for a factor on every layer.
fn fill<'a>(
    foundation: &'a mut FoundationType,
    named: &[u32],
) -> Option<(String, &'a mut ohl_foundation_model::foundation::PitFill)> {
    let of = format!("fill of foundation {}", foundation.id);
    let fill = foundation.footing.as_mut()?.fill.as_mut()?;
    named.is_empty().then_some((of, fill))
}

#[cfg(test)]
mod tests {
    use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad};

    use super::*;

    const GROUND: &str = r#"
id = "G"
origin = "report"
[[layer]]
name = "Loam"
to = "1 m"
weight = "18 kN/m3"
cohesion = "13 kPa"
[[layer]]
name = "Gravel"
weight = "19 kN/m3"
weight_saturated = "21 kN/m3"
friction_angle = "35 deg"
subgrade_constant = "60 MN/m3"
bond_strength = "130 kPa"
"#;
    const PAD: &str = r#"
id = "F"
[footing]
length = "2 m"
width = "2 m"
pad_height = "0.4 m"
chimney_width = "0.5 m"
depth = "2 m"
[footing.fill]
origin = "assumed"
weight = "17 kN/m3"
friction_angle = "30 deg"
[concrete]
density = "2420 kg/m3"
"#;

    fn change_of(quantity: Quantity, divide_by: f64, layers: &[u32]) -> wit::GroundChange {
        wit::GroundChange {
            quantity,
            divide_by,
            layers: layers.to_vec(),
            source: "invented".into(),
        }
    }

    /// The factor on the tangent: tan 35° / 1.1 = 0.63655, 32.48°; not
    /// 35° / 1.1 = 31.8°. On every layer it is on the pit's fill too.
    #[test]
    fn a_factor_is_put_on_every_value_it_is_for_and_no_other() {
        let given = (
            GroundProfile::parse(GROUND).unwrap(),
            FoundationType::parse(PAD).unwrap(),
        );
        let (mut g, mut f) = given.clone();
        let mut said = Vec::new();
        let mut put = |c: wit::GroundChange, g: &mut _, f: &mut _| {
            said.clear();
            change(g, f, &c, &mut said);
            said.clone()
        };
        let s = put(
            change_of(Quantity::FrictionTangent, 1.1, &[]),
            &mut g,
            &mut f,
        );
        let phi = |v: &Given<Angle>| v.value.si().to_degrees();
        let deg = phi(g.layers[1].friction_angle.as_ref().unwrap());
        assert!((deg - 32.479).abs() < 1e-2, "{deg}");
        let fill = f.footing.as_ref().unwrap().fill.as_ref().unwrap();
        let deg = phi(&fill.friction_angle);
        assert!((deg.to_radians().tan() * 1.1 - 30f64.to_radians().tan()).abs() < 1e-12);
        assert_eq!(s.len(), 2, "{s:?}");
        assert!(
            s[0].of.contains("Gravel") && s[1].of.contains("fill"),
            "{s:?}"
        );
        assert_eq!(s[0].given, "φ' = 35.00°");
        assert_eq!(s[0].taken, "φ' = 32.48°");
        // One layer named: not the others, not the fill.
        let (mut g, mut f) = given.clone();
        let s = put(change_of(Quantity::Weight, 2.0, &[1]), &mut g, &mut f);
        assert_eq!(s.len(), 2, "{s:?}");
        assert_eq!(g.layers[1].weight.as_ref().unwrap().value.si(), 9.5e3);
        assert_eq!(
            g.layers[1].weight_saturated.as_ref().unwrap().value.si(),
            10.5e3
        );
        assert_eq!((&g.layers[0], &f), (&given.0.layers[0], &given.1));
        let (mut g, mut f) = given.clone();
        assert_eq!(
            put(change_of(Quantity::Weight, 2.0, &[]), &mut g, &mut f).len(),
            4
        );
        let s = put(
            change_of(Quantity::ConcreteWeight, 1.1, &[]),
            &mut g,
            &mut f,
        );
        assert!((f.concrete.as_ref().unwrap().density.unwrap().si() - 2200.0).abs() < 1e-9);
        assert_eq!(s.len(), 1);
        for (q, n) in [
            (Quantity::Cohesion, 1),
            (Quantity::Subgrade, 1),
            (Quantity::UndrainedStrength, 0),
            (Quantity::Stiffness, 0),
            (Quantity::RockStrength, 0),
            (Quantity::BondStrength, 1),
        ] {
            assert_eq!(put(change_of(q, 1.3, &[]), &mut g, &mut f).len(), n);
        }
        let c = g.layers[0].cohesion.as_ref().unwrap().value.si();
        assert!((c - 10e3).abs() < 1e-9, "{c}");
    }

    /// A plugin that names one solve of a case gets the other too.
    #[test]
    fn every_solve_of_a_case_is_taken() {
        let case = |name: &str, solve: &str| CaseLoads {
            case: name.into(),
            solve: solve.into(),
            clause: String::new(),
            feet: vec![FootLoad::default()],
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        };
        let loads = SupportLoads {
            format: String::new(),
            version: 1,
            software: String::new(),
            structure: "T".into(),
            feet: vec![Foot {
                id: "a".into(),
                position: [0.0; 3],
                diameter: None,
                bending_stiffness: None,
            }],
            cases: vec![
                case("wind", "with"),
                case("ice", ""),
                case("wind", "without"),
            ],
            failed: Vec::new(),
            notes: Vec::new(),
        };
        let uses = |load_case: u32, factor: f64| wit::CaseUse {
            load_case,
            factor,
            weight_factor: factor,
            source: "invented".into(),
        };
        let of = |cases: Vec<wit::CaseUse>| -> Vec<(usize, f64)> {
            let s = wit::Situation {
                name: "s".into(),
                purpose: "p".into(),
                cases,
                ground: Vec::new(),
                rotation_limit: None,
                resistance_divide_by: 1.0,
                methods: Vec::new(),
            };
            let taken = every_solve(&s, &loads);
            taken.iter().map(|(k, c)| (*k, c.factor)).collect()
        };
        assert_eq!(of(vec![uses(2, 1.5)]), [(0, 1.5), (2, 1.5)]);
        assert_eq!(of(vec![uses(1, 1.5)]), [(1, 1.5)]);
        assert_eq!(of(vec![uses(2, 1.5), uses(0, 1.2)]), [(0, 1.2), (2, 1.5)]);
    }
}
