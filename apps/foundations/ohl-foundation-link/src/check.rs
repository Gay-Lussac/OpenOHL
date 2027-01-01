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
//! foot without a verdict, the whole structure without one, a load case
//! without a result or not complete, a case the norm asks for and does not
//! find: each is listed ([`Checked::not_judged`]), and the outcome is then
//! not [`Outcome::Kept`]. So is what the calculator found and a plugin that
//! says "kept" passes over (`passed_over`): a method without an answer, a
//! load above what a method gives. And, whatever it says and whichever
//! methods it asks for, a load the ground finds no equilibrium for
//! (`beside_what_is_asked`). A plugin that fails gives a [`Checked`] with why.
//!
//! **Inside the concrete** one rule holds for the leg's hold, chimney, pad,
//! block and beams alike: what no verdict stands for is named with the
//! outcome ([`Checked::beside`]). What a situation asks for of it by name is
//! calculated with that situation's factors, like the ground.
//!
//! **The ground and the micropiles** a code can leave out too, one for the
//! concrete alone: they are named in the same place, and then it is no pass.
//!
//! **The slope as a whole** is calculated where the user asks for it, and then
//! a plugin is told so (`slope_method`). One that asks for it gets it with its
//! factors; without a verdict on it, it is named with the outcome, and one
//! that slides or has no answer is no pass.

use std::path::{Path, PathBuf};

use ohl_core::units::{Angle, Density, Stress};
use ohl_foundation_calc::report::{HARDLY, beside_one};
use ohl_foundation_calc::result::{CaseResult, EQUILIBRIUM, Kind, MethodResult, Results};
use ohl_foundation_calc::slope::{self, Slope};
use ohl_foundation_calc::{Input, RotationLimit, calculate_with, framed, pairs, within};
use ohl_foundation_model::foundation::{FoundationType, TiedFeet};
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{CaseLoads, SupportLoads};
use ohl_foundation_model::origin::Given;
use ohl_foundation_model::units::ForcePerVolume;
use ohl_plugins::foundation_check::{self as wit, Place, Quantity};
use ohl_plugins::{PluginError, WasmHost};
use ohl_structure_link::plugin_check;
use serde::Serialize;

pub use crate::check_report::{lines, report};
use crate::open::{Lack, NotJudged};
use crate::{Structure, made, parts, sent};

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
    host: &'static WasmHost,
    dir: PathBuf,
    /// The plugin and its version.
    plugin: String,
    version: String,
    method: wit::FoundationMethod,
    /// The text of its parameter file ("" none).
    pub(crate) parameters: String,
}

/// Where the plugins of a foundation are looked for: `Plugins` in each of
/// `folders`, then the user's plugin folder.
pub(crate) fn roots(folders: &[&Path]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for f in folders {
        let root = f.join(BESIDE);
        if !out.contains(&root) {
            out.push(root);
        }
    }
    out.extend(ohl_plugins::shared_storage_dir().map(|s| ohl_plugins::user_dir(&s)));
    out
}

/// A method a plugin found offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// As [`Norm::find_in`] takes it.
    pub asked: String,
    /// What it is, for people.
    pub title: String,
    /// The plugin's name.
    pub plugin: String,
    /// The plugin's folder.
    pub dir: PathBuf,
}

/// Every foundation check of the plugins found for a foundation in
/// `folders`, and why a plugin that should have one could not be asked.
///
/// Expected cost: each plugin's code is compiled once per program (up to a
/// second each), so not on a window's own thread.
pub fn offered(folders: &[&Path]) -> (Vec<Offered>, Vec<String>) {
    let (mut out, mut problems) = (Vec::<Offered>::new(), Vec::new());
    let host = match plugin_check::host() {
        Ok(h) => h,
        Err(e) => return (out, vec![e]),
    };
    let mut seen: Vec<String> = Vec::new();
    for f in (roots(folders).iter()).flat_map(|r| ohl_plugins::discover(r)) {
        // (A manifest that does not read belongs to no plugin known here:
        // the program's list of plugins says so.)
        let Some(name) = f.manifest.as_ref().ok().map(|m| m.plugin.name.clone()) else {
            continue;
        };
        if seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        match host.foundation_methods(&f.dir) {
            Ok(None) => {}
            Ok(Some(methods)) => out.extend(methods.into_iter().map(|m| Offered {
                asked: format!("{name}/{}", m.name),
                title: m.title,
                plugin: name.clone(),
                dir: f.dir.clone(),
            })),
            Err(e) => problems.push(format!("plugin \"{name}\": {e}")),
        }
    }
    (out, problems)
}

impl Norm {
    /// The norm `asked` for, `plugin` or `plugin/method` (a plugin with one
    /// method needs no name): the plugin looked for by its name in
    /// `Plugins/` in the folder `beside`, then in the user's plugin folder.
    /// The error names it and where it was looked for: nothing else is
    /// taken in its place.
    pub fn find(asked: &str, beside: &Path) -> Result<Self, String> {
        Self::find_in(asked, &[beside])
    }

    /// [`Norm::find`] with several folders to look in, in this order; its
    /// parameter file is the first one there.
    pub fn find_in(asked: &str, folders: &[&Path]) -> Result<Self, String> {
        let (plugin, method) = match asked.split_once('/') {
            Some((p, m)) => (p, Some(m)),
            None => (asked, None),
        };
        let found = found(plugin, folders).ok_or_else(|| {
            let roots = roots(folders);
            let looked: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
            format!(
                "plugin \"{plugin}\" is not installed (looked in: {}); the foundation is not \
                     checked by another one in its place",
                looked.join(", ")
            )
        })?;
        let why = |e: PluginError| format!("plugin \"{plugin}\": {e}");
        let host = plugin_check::host()?;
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
        let parameters = match parameters_file(plugin, folders) {
            Some(f) => std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?,
            None => String::new(),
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

/// The plugin named `plugin`, the first one found.
fn found(plugin: &str, folders: &[&Path]) -> Option<ohl_plugins::Found> {
    (roots(folders).iter().flat_map(|r| ohl_plugins::discover(r)))
        .find(|f| f.manifest.as_ref().is_ok_and(|m| m.plugin.name == plugin))
}

/// The folder of the plugin that checks a foundation in `folders` when
/// `plugin` is asked ([`Norm::find_in`]).
pub fn plugin_folder(plugin: &str, folders: &[&Path]) -> Option<PathBuf> {
    found(plugin, folders).map(|f| f.dir)
}

/// The parameter file of `plugin` for a foundation in `folders`: the first
/// `Plugins/<plugin>.toml` (none: there is none).
pub fn parameters_file(plugin: &str, folders: &[&Path]) -> Option<PathBuf> {
    (folders.iter())
        .map(|f| f.join(BESIDE).join(format!("{plugin}.toml")))
        .find(|f| f.is_file())
}

/// The file with the code of the plugin in the folder `dir`: written anew,
/// the plugin is another one.
pub fn code(dir: &Path) -> Option<PathBuf> {
    ohl_plugins::Manifest::load(dir)
        .ok()
        .map(|m| m.entry_path())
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
    pub not_judged: Vec<NotJudged>,
    /// The parts inside the concrete a verdict of this code stands for, in
    /// words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inside: Vec<String>,
    /// The parts no verdict of this code stands for, in words, said with the
    /// outcome, always. Those inside the concrete (the leg's hold, chimney,
    /// pad, block, beams) leave it as it is: a file that says more is not
    /// worse for it. The ground and the micropiles are in
    /// [`Self::not_judged`] too, and with them it is no pass.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<String>,
    /// What the check leaves out that makes it too favourable.
    pub not_safe: Vec<String>,
    /// The situations calculated for it.
    pub situations: Vec<Calculated>,
    /// The loads its verdicts name their cases of: those given, and the
    /// structure's under the factors it was solved with again. Without the
    /// situations' factors; not in files.
    #[serde(skip)]
    pub loads: SupportLoads,
}

/// What the parts inside the concrete are calculated with, beside the
/// foundation.
#[derive(Clone, Copy)]
pub struct Inside<'a> {
    /// The profiles of stub and cleats.
    pub profiles: &'a Profiles,
    /// The loads of the cases with a foot at its resistance
    /// ([`crate::stands::OnGiving::at_limit`]), which the ground is not judged
    /// by: the factors of the case they are of are put on them too.
    pub at_limit: &'a [CaseLoads],
    /// How the slope as a whole is searched for a situation that asks for it
    /// (none: it was not asked for, and no plugin is told of it).
    pub slope: Option<slope::Run<'a>>,
}

/// Judges the foundation of `input` by `norm`. `results`: its calculation
/// without a factor, with what is inside it ([`within::add`]). `structure`:
/// the one its loads are of, where it is at hand; its made load cases are
/// solved again under every factor above 1 the norm puts on them, because a
/// structure that bends gives more than in proportion. Without it the factors are put on what the feet got, and
/// that is said.
///
/// Expected cost: one calculation per situation, two calls of the plugin,
/// each within its limits ([`ohl_plugins::Limits`]), and the structure's
/// run once per different factor ([`crate::support_loads`]).
pub fn check(
    norm: &Norm,
    input: &Input,
    results: &Results,
    structure: Option<&Structure>,
    inside: Inside,
) -> Checked {
    let pad = is_pad(input.foundation);
    let mut beside = parts::ground(results, pad, &[], &[]);
    beside.extend(parts::judged(input.foundation, results, &[], &[]).1);
    let mut out = Checked {
        plugin: norm.plugin.clone(),
        version: norm.version.clone(),
        method: norm.method.name.clone(),
        title: norm.method.title.clone(),
        outcome: Outcome::NotJudged,
        verdicts: Vec::new(),
        not_judged: Vec::new(),
        inside: Vec::new(),
        beside,
        not_safe: Vec::new(),
        situations: Vec::new(),
        loads: input.loads.clone(),
    };
    if let Err(why) = judge(norm, input, results, structure, inside, &mut out) {
        out.not_judged.push(NotJudged::new(Lack::Broken, why));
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
fn judge(
    norm: &Norm,
    input: &Input,
    results: &Results,
    structure: Option<&Structure>,
    inside: Inside,
    out: &mut Checked,
) -> Result<(), String> {
    let mut subject = sent::subject(input, results, inside.profiles, &norm.parameters);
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
    // The structure under the factors asked for, behind the cases sent.
    let mut loads = input.loads.clone();
    let mut said = Vec::new();
    if let Some(structure) = structure.filter(|s| s.ask.made.is_some()) {
        for (times, cases) in made::asked(&basis, input.loads) {
            match made::under(structure, &mut loads, times, &cases) {
                Ok(note) => said.push((times, note)),
                Err(why) => out.not_judged.push(NotJudged::new(
                    Lack::Unsolved,
                    format!("the structure is not solved under {times} times its loads: {why}"),
                )),
            }
        }
        subject = sent::subject(
            &Input {
                loads: &loads,
                ..*input
            },
            results,
            inside.profiles,
            &norm.parameters,
        );
    }
    let input = &Input {
        loads: &loads,
        ..*input
    };
    for f in &input.loads.failed {
        // (On giving feet the reason is what came of it.)
        let (lack, what) = if f.on_giving() {
            (Lack::NoAnswer, f.why.clone())
        } else {
            let what = format!("the structure has no result for it ({})", f.why);
            (Lack::Unsolved, what)
        };
        let words = format!("load case \"{}\": {what}", f.case);
        (out.not_judged).push(
            NotJudged::new(lack, words)
                .alike(what)
                .at(None, Some(&f.case)),
        );
    }
    (out.not_judged).extend(
        basis
            .needed
            .iter()
            .map(|n| NotJudged::new(Lack::Asked, format!("asked for and not there: {n}"))),
    );
    if input.ground.lies_uneven() {
        out.not_safe.push(UNEVEN.into());
    }
    let uphill = !results.from_uphill.is_empty();
    if uphill {
        out.not_safe.push(UPHILL.into());
    }
    let slope_known = results.slope.as_ref().is_some_and(Slope::finished);
    let mut calculated = Vec::new();
    let mut beside = Vec::new();
    for (k, s) in basis.situations.iter().enumerate() {
        let (mut done, cases, found) = situation(s, input, inside);
        beside.push(found);
        if let Some(r) = done.results.as_mut().filter(|_| slope_known) {
            r.slope_is_calculated();
        }
        let of = |times: f64| (s.cases.iter()).any(|c| made::times(c) == times);
        (done.notes).extend(said.iter().filter(|(t, _)| of(*t)).map(|(_, n)| n.clone()));
        match (&done.results, &done.not_calculated) {
            (Some(r), _) => calculated.push(sent::results(k, r, &cases)),
            (None, why) => out.not_judged.push(NotJudged::new(
                Lack::Missing,
                format!(
                    "situation \"{}\" is not calculated: {}",
                    s.name,
                    why.as_deref().unwrap_or("no result")
                ),
            )),
        }
        out.situations.push(done);
    }
    let verdicts = (norm.host)
        .foundation_verdicts(&norm.dir, name, &subject, &basis, &calculated)
        .map_err(|e| e.to_string())?
        .ok_or_else(gone)?;
    let pad = is_pad(input.foundation);
    for (k, (s, done)) in basis.situations.iter().zip(&out.situations).enumerate() {
        if let Some(r) = &done.results {
            let on: Vec<&wit::Verdict> = (verdicts.iter())
                .filter(|v| v.situation.is_some_and(|s| s as usize == k))
                .collect();
            for said in passed_over(s, r, pad, &on) {
                if !out.not_judged.contains(&said) {
                    out.not_judged.push(said);
                }
            }
            out.not_judged.extend(at_their_most(&s.name, r));
            for b in &beside[k] {
                // (One not kept, or open, by the verdict is no pass already.)
                let kept =
                    (on.iter().filter(|v| b.on(&v.place))).all(|v| v.fulfilled == Some(true));
                let asked = b.asked_elsewhere(&basis.situations);
                let said = in_situation(&s.name, b.said.clone());
                if kept && !asked && !out.not_judged.contains(&said) {
                    out.not_judged.push(said);
                }
            }
        }
    }
    if let Some(frame) = &input.foundation.frame {
        // (By name: a plugin that takes every method may not know what it
        // got.)
        let asks = |id: &str| (basis.situations.iter()).any(|s| s.methods.iter().any(|m| m == id));
        if frame.on_ground && !asks(framed::BEARING) {
            (out.not_judged).push(NotJudged::new(Lack::NoVerdict, GROUND_BELOW.into()));
        }
        // (One that does not know pairs takes them for a closed frame.)
        if frame.tied() != TiedFeet::All {
            let one_base = pairs::on_one_base(input.foundation).is_some();
            if !one_base {
                (out.not_judged).push(NotJudged::new(Lack::NoVerdict, NO_BASE.into()));
            } else if !pairs::PAIRS.iter().all(|id| asks(id)) {
                (out.not_judged).push(NotJudged::new(Lack::NoVerdict, TWO_BY_TWO.into()));
            }
        }
    }
    let done: Vec<parts::Done> = (basis.situations.iter())
        .zip(out.situations.iter().map(|d| d.results.as_ref()))
        .collect();
    (out.inside, out.beside) = parts::judged(input.foundation, results, &done, &verdicts);
    // The ground is no part a code may leave to the reader: no pass without.
    let ground = parts::ground(results, pad, &done, &verdicts);
    for what in &ground {
        let words = format!("{what}: no verdict of this code");
        (out.not_judged).push(NotJudged::new(Lack::NoVerdict, words));
    }
    out.beside.splice(0..0, ground);
    if let Some(s) = &results.slope {
        if out.beside.iter().any(|b| b == parts::SLOPE) {
            out.not_judged.extend(slope_against(s, input.loads));
        }
        out.not_judged.extend(slides_farther_away(s));
    }
    if out.beside.iter().any(|b| b.starts_with(parts::BEAMS)) {
        out.not_safe.push(BEAMS.into());
    }
    out.verdicts = (verdicts.into_iter())
        .map(|v| judged(v, &basis, input.loads, uphill))
        .collect();
    out.loads = loads.clone();
    Ok(())
}

/// Whether each method is another way for `f` to fail (a footing, a slab), and
/// not another answer to one question (a pole, a block).
fn is_pad(f: &FoundationType) -> bool {
    f.footing.is_some() || f.slab.is_some()
}

/// What the slope as a whole says against a foundation where no verdict of the
/// code is on it: it slides (F below 1, equilibrium itself), or there is no
/// answer. No other limit is put on it.
fn slope_against(s: &Slope, loads: &SupportLoads) -> Vec<NotJudged> {
    const BY: &str = "; no verdict of this code is on it";
    let whole = |lack, what: String| {
        let what = format!("{}: {what}", slope::TITLE);
        NotJudged::new(lack, what)
    };
    if let Some(why) = &s.stopped {
        let what = format!(
            "the search for the worst body is not finished ({why}); run it again with a longer \
             time limit"
        );
        return vec![whole(Lack::NoAnswer, what)];
    }
    if !s.missing.is_empty() {
        let what = format!("not calculated: {}", s.missing.join("; "));
        return vec![whole(Lack::Missing, what)];
    }
    let mut out = Vec::new();
    for f in &s.feet {
        for (k, c) in loads.cases.iter().enumerate() {
            let Some((o, _)) = f.cases.get(k).map(|_| f.counts(k)) else {
                continue;
            };
            let (what, ratio) = match (&o.open, o.factor()) {
                (Some(why), _) => (format!("no answer: {why}{BY}"), None),
                (_, Some(f)) if f < 1.0 => {
                    (format!("the ground slides, F below 1{BY}"), Some(1.0 / f))
                }
                _ => continue,
            };
            let what = format!("{}: {what}", slope::TITLE);
            let lack = match ratio {
                Some(_) => Lack::Above,
                None => Lack::NoAnswer,
            };
            let words = format!("foot {}, {}: {what}", f.foot, c.title());
            out.push(NotJudged {
                ratio,
                ..NotJudged::new(lack, words)
                    .alike(what)
                    .at(Some(&f.foot), Some(&c.title()))
            });
        }
    }
    out
}

/// The slope that slides farther from the feet than counts for them (F below
/// 1): no method of a foot has it, so no verdict of a code is on it.
fn slides_farther_away(s: &Slope) -> Option<NotJudged> {
    let b = (s.farther()).filter(|b| s.finished() && b.factor < 1.0)?;
    let what = format!(
        "the slope as a whole: the ground slides {}, F below 1; no verdict of a code is on that",
        b.away()
    );
    Some(NotJudged {
        ratio: Some(1.0 / b.factor),
        ..NotJudged::new(Lack::Above, what)
    })
}

/// The footings of a frame whose pull has no meaningful ratio: a rule that
/// asks for no more than 1 would find each of them kept.
fn at_their_most(situation: &str, r: &Results) -> Vec<NotJudged> {
    const WHAT: &str = "the footing holds all it can against the pull and the frame's beams hand \
                        the rest to the others; its ratio stays at 1 however large the pull";
    (framed::at_their_most(r).into_iter())
        .map(|(foot, case)| {
            let words = format!("foot {foot}, \"{case}\": {WHAT}");
            let said = NotJudged::new(Lack::NoAnswer, words).alike(WHAT.into());
            in_situation(situation, said.at(Some(foot), Some(case)))
        })
        .collect()
}

/// `said` of the situation `name`.
fn in_situation(name: &str, said: NotJudged) -> NotJudged {
    NotJudged {
        words: format!("situation \"{name}\", {}", said.words),
        ..said
    }
}

/// Said where nothing judges the beams of a frame.
const BEAMS: &str = "NOT ON THE SAFE SIDE: this code does not judge the beams that tie the footings \
                     to a frame, and the footings' shares of the loads are only right with beams \
                     that hold; safe once somebody has shown that they do";
/// Said where a plugin judges the footings of a frame and does not know the
/// ground its beams lie on: ground like that under the pads.
const GROUND_BELOW: &str = "the ground under the frame's beams: the plugin does not ask for it, \
                            and so gives no verdict on it";

/// Said where a plugin does not ask for each pair of feet by itself.
const TWO_BY_TWO: &str = "the feet tied two by two: the plugin does not ask for each pair as one \
                          body (pulled up, pressure, sliding, tipping), and so gives no verdict on \
                          it";
/// Said where a pair has no base of its own to be held against.
const NO_BASE: &str = "the feet tied two by two: their beams do not lie on the ground as deep as \
                       the footings, and each pair as one body is not calculated";

/// What `verdicts`, those on the situation `s`, leave out of its results
/// `r`: every foot, and the structure as a whole where it was calculated,
/// needs one; and where all of them say "kept", what the calculator found
/// against it.
fn passed_over(
    s: &wit::Situation,
    r: &Results,
    pad: bool,
    verdicts: &[&wit::Verdict],
) -> Vec<NotJudged> {
    // How a footing moves is asked for by a limit on its tilt, or by name.
    let asked = |m: &&MethodResult| {
        !pad || m.kind != Kind::Rotation
            || s.rotation_limit.is_some()
            || s.methods.iter().any(|id| id == m.id)
    };
    let mut out = Vec::new();
    let mut look = |foot: Option<&str>,
                    methods: &[&MethodResult],
                    inside: &[&MethodResult],
                    on: &dyn Fn(&Place) -> bool| {
        let on: Vec<_> = verdicts.iter().filter(|v| on(&v.place)).collect();
        if on.is_empty() {
            const WHAT: &str = "the plugin gives no verdict";
            let words = format!("{}: {WHAT}", place(foot));
            let what = match foot {
                Some(_) => WHAT.to_owned(),
                None => words.clone(),
            };
            let said = NotJudged::new(Lack::NoVerdict, words).alike(what);
            out.push(in_situation(&s.name, said.at(foot, None)));
        }
        let kept = on.iter().all(|v| v.fulfilled == Some(true));
        let why = on.iter().any(|v| !v.words.trim().is_empty());
        let mut found = if pad {
            ways_to_fail(methods, s.resistance_divide_by, kept, foot)
        } else if kept {
            // (The slope is another way to fail, no other answer to whether
            // the ground holds the pole.)
            let (slope, others): (Vec<_>, Vec<_>) = methods.iter().partition(|m| m.id == slope::ID);
            let mut found = several_answers(&others, s, why, foot);
            found.extend(ways_to_fail(&slope, s.resistance_divide_by, kept, foot));
            found
        } else {
            Vec::new()
        };
        found.extend(ways_to_fail(inside, s.resistance_divide_by, kept, foot));
        out.extend(found.into_iter().map(|f| in_situation(&s.name, f)));
    };
    for f in &r.feet {
        let methods: Vec<&MethodResult> = f.methods.iter().filter(asked).collect();
        let inside: Vec<&MethodResult> = (r.inside.iter())
            .filter(|i| i.foot == f.foot || r.inside_is_of_one())
            .flat_map(|i| &i.methods)
            .collect();
        // (Asked for the frame only, or for the structure as a whole.)
        if !s.methods.is_empty() && f.methods.is_empty() && inside.is_empty() {
            continue;
        }
        look(Some(&f.foot), &methods, &inside, &|p| match p {
            Place::Foot(name) => *name == f.foot,
            Place::EveryFoot => true,
            Place::WholeStructure => false,
        });
    }
    let together: Vec<&MethodResult> = r.together().filter(asked).collect();
    if !together.is_empty() {
        look(None, &together, &[], &|p| {
            matches!(p, Place::WholeStructure)
        });
    }
    out
}

/// "foot A", or the structure as a whole.
fn place(foot: Option<&str>) -> String {
    foot.map_or("the whole structure".into(), |f| format!("foot {f}"))
}

/// Something found against a load: of the method `m` for the load case of `c`
/// at `foot`; `ratio` where the load is above, `why` in full and `alike`
/// without its numbers.
fn found_at(
    foot: Option<&str>,
    m: &str,
    c: &CaseResult,
    (why, alike, ratio): (String, String, Option<f64>),
    then: &str,
) -> NotJudged {
    let lack = match ratio {
        Some(_) => Lack::Above,
        None => Lack::NoAnswer,
    };
    let of = match m {
        "" => String::new(),
        m => format!("{m}: "),
    };
    let words = match m {
        "" => format!("{}, {}: {why}{then}", place(foot), c.title),
        m => format!("{}, {m}, {}: {why}{then}", place(foot), c.title),
    };
    NotJudged {
        ratio,
        ..NotJudged::new(lack, words)
            .alike(format!("{of}{alike}{then}"))
            .at(foot, Some(&c.title))
    }
}

/// Why a method has no answer, as [`found_at`] takes it.
fn no_answer(why: &str) -> (String, String, Option<f64>) {
    let words = format!("no answer: {why}");
    (words.clone(), words, None)
}

/// How far the load of `c` is above what its method gives, with the
/// plugin's own factor on the resistance, as [`found_at`] takes it; none: it
/// is not.
fn above(
    m: &MethodResult,
    c: &CaseResult,
    divide_by: f64,
) -> Option<(String, String, Option<f64>)> {
    let by = if m.kind == Kind::Failure {
        divide_by
    } else {
        1.0
    };
    if c.no_resistance {
        let words = "no resistance at all".to_owned();
        return Some((words.clone(), words, Some(f64::INFINITY)));
    }
    let ratio = c.ratio? * by;
    let little = match c.notes.iter().any(|n| n == HARDLY) {
        true => ", as the leg's pull leaves too little to press on the base",
        false => "",
    };
    (ratio > 1.0).then(|| {
        let limit = if m.kind == Kind::Failure {
            "resistance"
        } else {
            "limit"
        };
        let factor = if by == 1.0 {
            String::new()
        } else {
            format!(" with the factor {by} on the resistance")
        };
        (
            format!("demand / {limit} {}{factor}{little}", beside_one(ratio)),
            format!("the load is above the {limit}{factor}{little}"),
            Some(ratio),
        )
    })
}

/// A footing: each method is another way to fail, so none stands for
/// another. One not calculated is always listed; one without an answer, or
/// with the load above its resistance, where the verdicts say `kept`.
fn ways_to_fail(
    methods: &[&MethodResult],
    divide_by: f64,
    kept: bool,
    foot: Option<&str>,
) -> Vec<NotJudged> {
    let mut out = Vec::new();
    for m in methods.iter().filter(|m| m.kind != Kind::Comparison) {
        if !m.missing.is_empty() {
            // (The same for every foot.)
            let words = format!("{}: not calculated: {}", m.title, m.missing.join("; "));
            out.push(NotJudged::new(Lack::Missing, words));
        }
        if !kept {
            continue;
        }
        for c in &m.cases {
            let found = match &c.open {
                Some(why) => Some(no_answer(why)),
                None => above(m, c, divide_by),
            };
            if let Some(found) = found {
                out.push(found_at(foot, m.title, c, found, PASSED));
            }
        }
    }
    out
}

/// A pole or a block: the methods of one kind are several answers to one
/// question, and a norm may choose. It cannot choose one that holds where
/// none does; and where the lowest does not and another does, its verdict
/// has to say `why`.
fn several_answers(
    methods: &[&MethodResult],
    s: &wit::Situation,
    why: bool,
    foot: Option<&str>,
) -> Vec<NotJudged> {
    let mut out = Vec::new();
    for kind in [Kind::Failure, Kind::Rotation] {
        let of: Vec<_> = (methods.iter())
            .filter(|m| m.kind == kind && !m.cases.is_empty())
            .collect();
        if of.is_empty() {
            // (A situation for the rotation needs no failure.)
            // (Nor one for what is inside the concrete.)
            let of_the_ground = s.methods.is_empty()
                || !(s.methods.iter()).all(|m| parts::is_inside(m) || m == slope::ID);
            if kind == Kind::Failure && s.rotation_limit.is_none() && of_the_ground {
                const WHAT: &str = "no failure method could be calculated";
                let words = format!("{}: {WHAT}", place(foot));
                let said = NotJudged::new(Lack::Missing, words).alike(WHAT.into());
                out.push(said.at(foot, None));
            }
            continue;
        }
        for k in 0..of[0].cases.len() {
            let answers: Vec<_> = (of.iter())
                .filter(|m| m.cases[k].ratio.is_some() || m.cases[k].no_resistance)
                .collect();
            let Some(worst) = (answers.iter()).reduce(|a, b| {
                if b.cases[k].severity() > a.cases[k].severity() {
                    b
                } else {
                    a
                }
            }) else {
                if let Some(o) = of.iter().find_map(|m| m.cases[k].open.as_ref()) {
                    out.push(found_at(foot, "", &of[0].cases[k], no_answer(o), ""));
                }
                continue;
            };
            let c = &worst.cases[k];
            // (Said of all methods, those not asked for too.)
            if worst.gives_way(c) {
                continue;
            }
            let Some(found) = above(worst, c, s.resistance_divide_by) else {
                continue;
            };
            let none =
                (answers.iter()).all(|m| above(m, &m.cases[k], s.resistance_divide_by).is_some());
            if none {
                let then = format!(", and no other method holds more than the load{PASSED}");
                out.push(found_at(foot, worst.title, c, found, &then));
            } else if !why {
                let then = "; the plugin takes another method and does not say why";
                out.push(found_at(foot, worst.title, c, found, then));
            }
        }
    }
    out
}

/// Said of what a verdict "kept" leaves out.
const PASSED: &str = "; the plugin passes over it";

/// Said where the layers do not lie alike under every foot.
const UNEVEN: &str = "NOT ON THE SAFE SIDE: the plugin is told the layers and the water as deep as \
                      they lie in the structure's middle, and the most they lie off that under a \
                      foot; every foot is calculated in its own, but a rule of the plugin that \
                      reads the layers itself can take a foot to stand in another one; safe where \
                      its rules use the results, or with the weakest foot's ground given as level";

/// Said in a situation where it does.
const PUSH_FACTOR: &str = "the push of the ground uphill is taken with the larger of the load case's \
                           two factors, and never less than 1 (safe side)";

/// Said of the slope as a whole with a factor on what the ground weighs.
const WEIGHT_BOTH_WAYS: &str = "the slope as a whole: the ground's weight drives a body and holds it \
                                in one, so it is calculated with this situation's factor on weights \
                                and without it, and the lower F counts (safe side)";

/// Said where the ground uphill pushes the foundation.
const UPHILL: &str = "NOT ON THE SAFE SIDE: the ground uphill pushes the foundation downhill all the \
                      time. The results the plugin judges have it, named beside each load, but the \
                      loads sent to it are the structure's alone: a rule of the plugin that \
                      calculates with those itself leaves it out; safe where its rules use the \
                      results, or with level ground far on both sides";

/// What the calculator found against a foundation that a plugin may not get
/// to see, or may not choose another method over.
struct Beside {
    /// The foot (none: the whole structure).
    foot: Option<String>,
    /// The method that found it, where another situation that asks for it
    /// can answer it; none: nothing answers it.
    method: Option<&'static str>,
    /// What it is, with where.
    said: NotJudged,
}

impl Beside {
    fn on(&self, place: &Place) -> bool {
        match (place, &self.foot) {
            (Place::Foot(name), Some(f)) => name == f,
            (Place::EveryFoot, Some(_)) | (Place::WholeStructure, None) => true,
            _ => false,
        }
    }

    fn asked_elsewhere(&self, all: &[wit::Situation]) -> bool {
        self.method.is_some_and(|id| {
            (all.iter()).any(|s| s.methods.is_empty() || s.methods.iter().any(|m| m == id))
        })
    }
}

/// What `r`, all methods of the situation `s`, finds:
///
/// - of a pole or a block that the ground does not hold a load by the
///   equilibrium of what it carries at most: no other method's ratio stands
///   against that, so a plugin that counts another one leaves it open;
/// - of a footing a way to fail the plugin does not ask for in `s`, with the
///   load above its resistance or without an answer.
fn beside_what_is_asked(s: &wit::Situation, r: &Results, pad: bool) -> Vec<Beside> {
    let mut out = Vec::new();
    let feet = r
        .feet
        .iter()
        .map(|f| (Some(&f.foot), f.methods.iter().collect()));
    let whole = (None, r.whole.iter().collect::<Vec<&MethodResult>>());
    for (foot, methods) in feet.chain([whole]) {
        let at = foot.map(String::as_str);
        for m in methods {
            let asked = s.methods.is_empty() || s.methods.iter().any(|id| id == m.id);
            for c in &m.cases {
                let found = above(m, c, s.resistance_divide_by);
                let (method, said) = if pad {
                    if asked || m.kind != Kind::Failure {
                        continue;
                    }
                    let found = (c.open.as_ref()).map(|w| no_answer(w)).or(found);
                    let Some(found) = found else { continue };
                    let then = "; the plugin does not ask for this method";
                    (Some(m.id), found_at(at, m.title, c, found, then))
                } else {
                    let Some(found) = found.filter(|_| m.gives_way(c) || m.id == EQUILIBRIUM)
                    else {
                        continue;
                    };
                    let then = ": with all it carries the ground does not hold this load, \
                                whatever ratio another method gives";
                    (None, found_at(at, m.title, c, found, then))
                };
                out.push(Beside {
                    foot: foot.cloned(),
                    method,
                    said,
                });
            }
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
/// So is one on a load case without a calculation where the ground `uphill`
/// pushes too: it can only be from the loads sent, and that push is not among
/// them.
fn judged(v: wit::Verdict, basis: &wit::BasisGiven, loads: &SupportLoads, uphill: bool) -> Judged {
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
        let more = match c.incomplete.len() {
            1 => String::new(),
            n => format!("; and {} more", n - 1),
        };
        words += &format!(
            "; open: the loads of \"{}\" are not complete ({}{more}), and with them it may not \
             be kept",
            c.title(),
            c.incomplete[0]
        );
    }
    if uphill && v.situation.is_none() && v.load_case.is_some() && kept == Some(true) {
        kept = None;
        words += "; open: judged by the structure's loads alone, and the ground uphill pushes the \
                  foundation too";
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

/// A situation calculated, per load case of its results the index in
/// `input`'s, and what was found beside what it asks for.
fn situation(
    s: &wit::Situation,
    input: &Input,
    inside: Inside,
) -> (Calculated, Vec<usize>, Vec<Beside>) {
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
    // (A case solved under as many times its loads, or more, has a solve that
    // holds.)
    if cases.iter().any(|(k, c)| {
        (c.factor, c.weight_factor) != (1.0, 1.0)
            && !made::solved_at(input.loads, &input.loads.cases[*k].case, made::times(c))
    }) {
        out.notes.push(IN_PROPORTION.to_owned());
    }
    let mut beside = Vec::new();
    let mut of_cases: Vec<usize> = cases.iter().map(|(k, _)| *k).collect();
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
        let mut times: Vec<f64> = cases.iter().map(|(_, c)| on_the_push(c)).collect();
        let with_factors = Input {
            foundation: &foundation,
            ground: &ground,
            loads: &loads,
            rotation_limit: limit.as_ref(),
            software: input.software,
        };
        let mut all = calculate_with(&with_factors, &times)?;
        if !all.from_uphill.is_empty() {
            out.notes.push(PUSH_FACTOR.to_owned());
        }
        let pad = is_pad(&foundation);
        beside = beside_what_is_asked(s, &all, pad);
        if s.methods.iter().any(|m| parts::is_inside(m)) {
            let of = at_limit(inside.at_limit, input.loads, &cases)?;
            times.extend(of.iter().map(|l| l.on_the_push));
            of_cases.extend(of.iter().map(|l| l.of));
            let limits: Vec<CaseLoads> = of.into_iter().map(|l| l.loads).collect();
            within::add_with(&mut all, &with_factors, inside.profiles, &limits, &times);
            if of_cases[cases.len()..].iter().any(|k| {
                (cases.iter()).any(|(c, u)| c == k && (u.factor, u.weight_factor) != (1.0, 1.0))
            }) && !out.notes.iter().any(|n| n == IN_PROPORTION)
            {
                out.notes.push(IN_PROPORTION.to_owned());
            }
            say_the_state(&mut all, cases.len());
        }
        if s.methods.iter().any(|m| m == slope::ID) {
            let run = (inside.slope).ok_or(
                "the slope as a whole is asked for, and it is not calculated in this run (tick it)",
            )?;
            let mut found = slope::calculate(&with_factors, run);
            // (Its weight drives a body and holds it: which way a factor on
            // it goes is not known before.)
            let of_weight = |q| matches!(q, Quantity::Weight | Quantity::ConcreteWeight);
            if (s.ground.iter()).any(|g| of_weight(g.quantity) && g.divide_by != 1.0) {
                let mut ground = input.ground.clone();
                let mut foundation = input.foundation.clone();
                for g in s.ground.iter().filter(|g| !of_weight(g.quantity)) {
                    change(&mut ground, &mut foundation, g, &mut Vec::new());
                }
                let as_heavy = Input {
                    foundation: &foundation,
                    ground: &ground,
                    ..with_factors
                };
                found = found.or_worse(slope::calculate(&as_heavy, run));
                out.notes.push(WEIGHT_BOTH_WAYS.to_owned());
            }
            all.with_slope(found, &with_factors)?;
        }
        all.only(&s.methods)
    })();
    match done {
        Ok(r) => out.results = Some(r),
        Err(why) => out.not_calculated = Some(why),
    }
    (out, of_cases, beside)
}

/// The factor on the push of the ground uphill: it is no weight of the
/// structure, so the one on the rest, never less than the one on that weight
/// or 1.
fn on_the_push(c: &wit::CaseUse) -> f64 {
    c.factor.max(c.weight_factor).max(1.0)
}

/// A load case with a foot at its resistance, for a situation.
struct AtLimit {
    /// With the factors on them.
    loads: CaseLoads,
    /// The index of the load case it is of.
    of: usize,
    /// The factor on the push of the ground uphill.
    on_the_push: f64,
}

/// Those with a foot at its resistance, with the largest factors of the load
/// case they are of; none where the situation has no such case.
fn at_limit(
    at_limit: &[CaseLoads],
    loads: &SupportLoads,
    cases: &[(usize, wit::CaseUse)],
) -> Result<Vec<AtLimit>, String> {
    let mut out = Vec::new();
    for c in at_limit {
        let Some((k, u)) = (cases.iter().rev())
            .filter(|(k, _)| loads.cases[*k].case == c.case)
            .max_by(|(_, a), (_, b)| made::times(a).total_cmp(&made::times(b)))
        else {
            continue;
        };
        out.push(AtLimit {
            loads: with_factors(c, u)?,
            of: *k,
            on_the_push: on_the_push(u),
        });
    }
    Ok(out)
}

/// Says with every result of `r` from load case `own` on which it is: a
/// plugin gets it under the case with no foot at its resistance.
fn say_the_state(r: &mut Results, own: usize) {
    let of_feet = r.inside.iter_mut().flat_map(|f| &mut f.methods);
    for c in (of_feet.chain(&mut r.frame)).flat_map(|m| &mut m.cases) {
        if c.case >= own {
            c.notes.insert(0, format!("load case {}", c.title));
        }
    }
}

/// The load cases of a situation with every solve of each: a plugin does not
/// choose between them. A solve it names itself keeps its own factors. Of
/// those under more than the case's loads the one that belongs to the factor
/// ([`made::belongs`]).
fn every_solve(s: &wit::Situation, loads: &SupportLoads) -> Vec<(usize, wit::CaseUse)> {
    let mut out: Vec<(usize, wit::CaseUse)> = (s.cases.iter())
        .map(|c| (c.load_case as usize, c.clone()))
        .collect();
    for c in &s.cases {
        let name = &loads.cases[c.load_case as usize].case;
        for (k, d) in loads.cases.iter().enumerate() {
            if d.case == *name
                && !out.iter().any(|(o, _)| *o == k)
                && made::belongs(loads, name, &d.solve, made::times(c))
            {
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
        .map(|(k, c)| with_factors(&loads.cases[*k], c))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(SupportLoads {
        cases,
        ..loads.clone()
    })
}

/// `case` with the factors of `c` on it.
fn with_factors(case: &CaseLoads, c: &wit::CaseUse) -> Result<CaseLoads, String> {
    let mut case = case.clone();
    case.feet = case.factored(c.factor, c.weight_factor)?;
    // (Its share is not the one in the file any more.)
    case.of_weight = Vec::new();
    Ok(case)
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
            // (The highest to be expected stays: a factor makes the ground
            // softer, and beams have to do with stiff ground too.)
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
        if let (Some(low), Some(up)) = (&l.stiffness, &mut l.stiffness_upper)
            && up.value < low.value
        {
            up.value = low.value;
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
    use ohl_foundation_calc::result::FootResult;
    use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad};

    use super::*;

    const INSIDE: Inside = Inside {
        profiles: &Profiles {
            legs: Vec::new(),
            sections: std::collections::BTreeMap::new(),
        },
        at_limit: &[],
        slope: None,
    };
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

    /// A factor on the ground's stiffness widens its range: the highest to
    /// be expected stays, and is never below the lowest.
    #[test]
    fn a_factor_on_the_stiffness_leaves_the_highest() {
        let ground = GROUND.replace(
            "cohesion",
            "stiffness = \"50 MPa\"\nstiffness_upper = \"60 MPa\"\ncohesion",
        );
        for (by, highest) in [(1.25, 60e6), (0.5, 100e6)] {
            let mut g = GroundProfile::parse(&ground).unwrap();
            let mut f = FoundationType::parse(PAD).unwrap();
            let factor = change_of(Quantity::Stiffness, by, &[]);
            change(&mut g, &mut f, &factor, &mut Vec::new());
            let of = |v: &Option<Given<Stress>>| v.as_ref().unwrap().value.si();
            assert!((of(&g.layers[0].stiffness) - 50e6 / by).abs() < 1.0);
            assert!((of(&g.layers[0].stiffness_upper) - highest).abs() < 1.0);
            g.check().unwrap();
        }
    }

    /// Results of one situation for two feet, one method each and the whole
    /// structure, and what verdicts leave out of them.
    #[test]
    fn what_a_plugin_passes_over_is_open() {
        let case = |ratio: Option<f64>, open: Option<&str>| CaseResult {
            case: 0,
            title: "wind".into(),
            clause: String::new(),
            demand: ohl_foundation_calc::result::Demand {
                horizontal: 0.0,
                moment: 0.0,
                vertical: 0.0,
            },
            resistance: None,
            ratio,
            ratio_without_beside: None,
            no_resistance: false,
            open: open.map(str::to_owned),
            values: Vec::new(),
            notes: Vec::new(),
            head: None,
            profile: Vec::new(),
            beams: Vec::new(),
            parts: Vec::new(),
            along: Vec::new(),
            base: Vec::new(),
            bent: Vec::new(),
            turned: Vec::new(),
            over: None,
        };
        let method = |title: &'static str, c: CaseResult| MethodResult {
            id: title,
            title,
            source: "",
            kind: Kind::Failure,
            assumptions: Vec::new(),
            inputs: Vec::new(),
            missing: Vec::new(),
            governing: Some(0),
            cases: vec![c],
        };
        let results = |methods: Vec<MethodResult>, whole: Option<f64>| Results {
            under: Vec::new(),
            format: "",
            version: 1,
            software: String::new(),
            structure: String::new(),
            foundation: String::new(),
            ground: String::new(),
            measures: Vec::new(),
            from_uphill: Vec::new(),
            slope: None,
            feet: vec![FootResult {
                foot: "a".into(),
                methods,
                lowest: Vec::new(),
                governing: None,
            }],
            whole: whole.map(|r| method("Whole", case(Some(r), None))),
            movement: None,
            frame: Vec::new(),
            inside: Vec::new(),
            notes: Vec::new(),
            not_calculated: Vec::new(),
            to_confirm: Vec::new(),
        };
        let situation = |divide_by| wit::Situation {
            name: "s".into(),
            purpose: "p".into(),
            cases: Vec::new(),
            ground: Vec::new(),
            rotation_limit: None,
            resistance_divide_by: divide_by,
            methods: Vec::new(),
        };
        let verdict = |place: Place, kept: Option<bool>, words: &str| wit::Verdict {
            clause: "X 1".into(),
            title: "t".into(),
            place,
            situation: Some(0),
            load_case: None,
            usage: None,
            fulfilled: kept,
            demand: None,
            limit: None,
            unit: String::new(),
            words: words.into(),
            not_safe: None,
        };
        let foot = || Place::Foot("a".into());
        let kept = [
            verdict(foot(), Some(true), "good"),
            verdict(Place::WholeStructure, Some(true), "good"),
        ];
        let open = |r: &Results, pad: bool, by: f64, v: &[wit::Verdict]| {
            passed_over(&situation(by), r, pad, &v.iter().collect::<Vec<_>>())
        };
        let fine = || vec![method("Slides", case(Some(0.8), None))];
        let good = results(fine(), Some(0.5));
        assert_eq!(open(&good, true, 1.0, &kept), []);
        // No verdict on the whole structure, though it was calculated; one
        // on every foot is none on it.
        for v in [&kept[..1], &[verdict(Place::EveryFoot, Some(true), "")]] {
            let said = open(&good, true, 1.0, v);
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(said[0].contains("the whole structure: the plugin gives no verdict"));
        }
        // A way to fail without an answer.
        let mut two = fine();
        two.push(method("Tips", case(None, Some("nothing presses"))));
        let said = open(&results(two, None), true, 1.0, &kept);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("foot a, Tips, wind: no answer: nothing presses"));
        // One above its resistance, by itself or with the plugin's factor.
        let over = || vec![method("Slides", case(Some(1.2), None)), fine().remove(0)];
        let said = open(&results(over(), Some(0.5)), true, 1.0, &kept);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("foot a, Slides, wind: demand / resistance 1.20"));
        let said = open(&good, true, 1.5, &kept);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("1.20 with the factor 1.5 on the resistance"));
        let said = open(&results(fine(), Some(1.1)), true, 1.0, &kept);
        assert!(said[0].contains("the whole structure, Whole, wind: demand / resistance 1.10"));
        // How a footing moves counts where it is asked for: in a situation
        // with a limit on it, or that names it.
        let mut moves = method("Moves", case(None, Some("comes out")));
        (moves.kind, moves.id) = (Kind::Rotation, "moves");
        let mut leans = method("Leans", case(Some(1.3), None));
        leans.kind = Kind::Rotation;
        let mut r = results(vec![moves], None);
        r.movement = Some(leans);
        assert_eq!(open(&r, true, 1.0, &kept), []);
        let all = kept.iter().collect::<Vec<_>>();
        let mut s = situation(1.0);
        s.methods = vec!["moves".into()];
        let said = passed_over(&s, &r, true, &all);
        assert!(said.len() == 1 && said[0].contains("comes out"), "{said:?}");
        s.rotation_limit = Some(0.01);
        let said = passed_over(&s, &r, true, &all);
        assert!(
            said.len() == 2 && said[1].contains("the whole structure, Leans, wind: demand / limit"),
            "{said:?}"
        );
        // What is inside the concrete, where a verdict says "kept" over a load
        // case without an answer; of a pole's block too, which then needs no
        // failure method of the ground.
        for pad in [true, false] {
            let mut r = results(Vec::new(), None);
            let mut bars = method("Bars", case(None, Some("no equilibrium found")));
            (bars.kind, bars.id) = (Kind::Forces, "section-block");
            r.inside.push(ohl_foundation_calc::result::InsideResult {
                foot: "a".into(),
                methods: vec![bars],
            });
            let mut s = situation(1.0);
            s.methods = vec!["section-block".into()];
            let said = passed_over(&s, &r, pad, &[&kept[0]]);
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(said[0].contains("foot a, Bars, wind: no answer: no equilibrium found"));
            let said = passed_over(&s, &r, pad, &[]);
            assert!(said[0].contains("foot a: the plugin gives no verdict"));
            // Asked for by name nothing else is there; one not there is named.
            r.feet[0]
                .methods
                .push(method("Slides", case(Some(0.8), None)));
            let only = r.clone().only(&s.methods).unwrap();
            assert!(only.feet[0].methods.is_empty() && only.inside.len() == 1);
            let why = r.only(&["section-pad".into()]).unwrap_err();
            assert!(
                why.contains("\"section-pad\"") && why.contains("section-block"),
                "{why}"
            );
        }
        // Not kept, or not judged: said by the verdict already.
        for k in [Some(false), None] {
            let v = [verdict(foot(), k, "")];
            assert!(open(&results(over(), None), true, 1.0, &v).is_empty());
        }
        // A pole: another method may count, if the verdict says so; not
        // where every one is above.
        let pole = results(over(), None);
        assert!(open(&pole, false, 1.0, &kept).is_empty());
        let said = open(&pole, false, 1.0, &[verdict(foot(), Some(true), " ")]);
        assert!(
            said.len() == 1 && said[0].contains("does not say why"),
            "{said:?}"
        );
        let said = open(&pole, false, 1.5, &kept);
        assert!(
            said.len() == 1 && said[0].contains("no other method"),
            "{said:?}"
        );
        let said = open(&results(Vec::new(), None), false, 1.0, &kept);
        assert!(
            said.len() == 1 && said[0].contains("no failure method"),
            "{said:?}"
        );
    }

    /// A verdict on a load case from no calculation is from the loads sent,
    /// and those are the structure's alone: open where the ground pushes too.
    #[test]
    fn a_verdict_from_the_loads_alone_is_open_on_a_slope() {
        let basis = wit::BasisGiven {
            situations: Vec::new(),
            needed: Vec::new(),
            not_safe: Vec::new(),
        };
        let loads = SupportLoads {
            format: String::new(),
            version: 1,
            software: String::new(),
            structure: "T".into(),
            feet: Vec::new(),
            cases: vec![CaseLoads {
                stands: None,
                case: "wind".into(),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: Vec::new(),
                of_weight: Vec::new(),
                incomplete: Vec::new(),
                notes: Vec::new(),
            }],
            failed: Vec::new(),
            notes: Vec::new(),
        };
        let of = |kept, load_case, uphill| {
            let v = wit::Verdict {
                clause: "X 1".into(),
                title: "t".into(),
                place: Place::EveryFoot,
                situation: None,
                load_case,
                usage: None,
                fulfilled: Some(kept),
                demand: None,
                limit: None,
                unit: String::new(),
                words: String::new(),
                not_safe: None,
            };
            judged(v, &basis, &loads, uphill)
        };
        let open = of(true, Some(0), true);
        assert!(open.kept.is_none() && open.words.contains("the ground uphill"));
        assert_eq!(of(true, Some(0), false).kept, Some(true));
        assert_eq!(of(false, Some(0), true).kept, Some(false));
        // (On no load case: a depth, say.)
        assert_eq!(of(true, None, true).kept, Some(true));
    }

    /// What the plugin did not ask for is looked at too: a pole that the
    /// ground does not hold, whatever the one ratio asked for says; a
    /// footing's other ways to fail.
    #[test]
    fn what_was_not_asked_for_is_found() {
        let ground = GroundProfile::parse(
            r#"
            id = "G"
            origin = "report"
            [water]
            none_down_to = "9 m"
            [[layer]]
            name = "Sand"
            weight = "20 kN/m3"
            friction_angle = "30 deg"
            "#,
        )
        .unwrap();
        let of = |foundation: &str, load: FootLoad, methods: &[&str], by: f64| {
            let foundation = FoundationType::parse(foundation).unwrap();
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
                cases: vec![CaseLoads {
                    stands: None,
                    case: "wind".into(),
                    solve: String::new(),
                    clause: String::new(),
                    own_factor: None,
                    feet: vec![load],
                    of_weight: Vec::new(),
                    incomplete: Vec::new(),
                    notes: Vec::new(),
                }],
                failed: Vec::new(),
                notes: Vec::new(),
            };
            let s = wit::Situation {
                name: "s".into(),
                purpose: "p".into(),
                cases: vec![wit::CaseUse {
                    load_case: 0,
                    factor: 1.0,
                    weight_factor: 1.0,
                    source: "invented".into(),
                }],
                ground: Vec::new(),
                rotation_limit: None,
                resistance_divide_by: by,
                methods: methods.iter().map(|m| (*m).to_owned()).collect(),
            };
            let input = Input {
                foundation: &foundation,
                ground: &ground,
                loads: &loads,
                rotation_limit: None,
                software: "test",
            };
            let (done, _, beside) = situation(&s, &input, INSIDE);
            (done.results.unwrap(), beside)
        };
        // 100 kN·m: 0.83 by Broms' formula, 1.42 in equilibrium.
        let pole = "id = \"p\"\n[embedded]\ndepth = \"2 m\"\ndiameter = \"0.5 m\"";
        let tips = |m: f64| FootLoad {
            force: [0.0, 0.0, -10e3],
            moment: [0.0, m, 0.0],
        };
        for asked in [&["broms-sand"][..], &[]] {
            let (r, beside) = of(pole, tips(100e3), asked, 1.0);
            let broms = r.feet[0].methods[0].cases[0].ratio.unwrap();
            assert!((broms - 100.0 / 120.0).abs() < 1e-9);
            assert_eq!(beside.len(), 1);
            let b = &beside[0];
            assert!(b.said.contains("demand / resistance 1.42"), "{}", b.said);
            assert!(b.said.contains("whatever ratio another method gives"));
            assert!(b.on(&Place::Foot("a".into())) && b.on(&Place::EveryFoot));
            assert!(!b.on(&Place::WholeStructure) && !b.asked_elsewhere(&[]));
        }
        // Held by both, and not with the plugin's own factor.
        assert!(of(pole, tips(60e3), &["broms-sand"], 1.0).1.is_empty());
        assert_eq!(of(pole, tips(60e3), &["broms-sand"], 1.3).1.len(), 1);
        // A footing pulled out, asked only how its ground is pressed.
        let pull = FootLoad {
            force: [0.0, 0.0, 900e3],
            moment: [0.0; 3],
        };
        let (_, beside) = of(PAD, pull, &["footing-bearing"], 1.0);
        let up = (beside.iter())
            .find(|b| b.method == Some("uplift"))
            .unwrap();
        assert!(
            up.said.contains("does not ask for this method"),
            "{}",
            up.said
        );
        assert!(of(PAD, pull, &[], 1.0).1.is_empty());
    }

    /// A plugin that names one solve of a case gets the other too.
    #[test]
    fn every_solve_of_a_case_is_taken() {
        let case = |name: &str, solve: &str| CaseLoads {
            stands: None,
            case: name.into(),
            solve: solve.into(),
            clause: String::new(),
            own_factor: None,
            feet: vec![FootLoad::default()],
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        };
        let mut loads = SupportLoads {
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
        let of = |loads: &SupportLoads, cases: Vec<wit::CaseUse>| -> Vec<(usize, f64)> {
            let s = wit::Situation {
                name: "s".into(),
                purpose: "p".into(),
                cases,
                ground: Vec::new(),
                rotation_limit: None,
                resistance_divide_by: 1.0,
                methods: Vec::new(),
            };
            let taken = every_solve(&s, loads);
            taken.iter().map(|(k, c)| (*k, c.factor)).collect()
        };
        assert_eq!(of(&loads, vec![uses(2, 1.5)]), [(0, 1.5), (2, 1.5)]);
        assert_eq!(of(&loads, vec![uses(1, 1.5)]), [(1, 1.5)]);
        assert_eq!(
            of(&loads, vec![uses(2, 1.5), uses(0, 1.2)]),
            [(0, 1.2), (2, 1.5)]
        );
        // Solved under 1.5 and 2 times its loads too: the first that
        // reaches the factor, none for the loads once.
        let more = |n: f64| format!("under {n} times its loads, divided by {n}");
        loads.cases = vec![case("w", ""), case("w", &more(1.5)), case("w", &more(2.0))];
        for (factor, with) in [(1.0, None), (1.3, Some(1)), (1.5, Some(1)), (1.8, Some(2))] {
            let want: Vec<_> = (std::iter::once(0).chain(with))
                .map(|k| (k, factor))
                .collect();
            assert_eq!(of(&loads, vec![uses(0, factor)]), want);
        }
        // None reaches it: the nearest.
        assert_eq!(of(&loads, vec![uses(0, 3.0)]), [(0, 3.0), (2, 3.0)]);
    }
}
