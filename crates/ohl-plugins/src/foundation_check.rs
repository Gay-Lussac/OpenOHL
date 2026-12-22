// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The optional `foundation-check` interface (2026-12-22; built, in active
//! development, not approved yet): a foundation judged by a norm. The
//! plugin first gives the situations to calculate with their factors
//! ([`WasmHost::foundation_basis`]), then the verdicts on the results
//! ([`WasmHost::foundation_verdicts`]); between the two the foundations
//! application calculates. The export is looked up alone, by its name, so a
//! plugin without it loads as before. What a plugin gives is checked whole:
//! one bad factor or verdict refuses the answer with the reason, none is
//! dropped or mended.

use std::collections::HashSet;
use std::path::Path;

use crate::{PluginError, WasmHost, classify};

mod bindings {
    wasmtime::component::bindgen!({
        world: "foundation-check-export",
        path: "wit",
    });
}

pub use bindings::exports::ohl::plugin::foundation_check::{
    Assumption, AssumptionSide, BasisGiven, CaseResult, CaseUse, FootLoad, FootResult,
    FoundationCase, FoundationMethod, Given, GroundChange, LayerValues, MethodKind, MethodResult,
    NamedValue, Place, Quantity, Shape, Site, Situation, SituationResult, Subject, Verdict,
};

/// Export name of the optional `foundation-check` interface of any plugin.
pub const FOUNDATION_CHECK_EXPORT: &str = "ohl:plugin/foundation-check@0.1.0";

/// The most situations taken: each is a calculation of its own.
pub const MAX_SITUATIONS: usize = 200;

/// The export of an instance, looked up alone.
fn guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<bindings::exports::ohl::plugin::foundation_check::Guest> {
    let pre = instance.instance_pre(&*store);
    bindings::exports::ohl::plugin::foundation_check::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

fn empty(s: &str) -> bool {
    s.trim().is_empty()
}

/// Finite and above 0.
fn factor(what: &str, v: f64) -> Result<(), String> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(format!("{what} is {v}, not above 0"))
    }
}

/// The methods a plugin gives: each named and titled, once, for some kind
/// of foundation.
fn check_methods(given: &[FoundationMethod]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for m in given {
        if empty(&m.name) || empty(&m.title) {
            return Err(format!(
                "a method without a name or a title (\"{}\", \"{}\")",
                m.name, m.title
            ));
        }
        if !seen.insert(m.name.as_str()) {
            return Err(format!("two methods named {}", m.name));
        }
        if m.shapes.is_empty() {
            return Err(format!("method {} is for no kind of foundation", m.name));
        }
    }
    Ok(())
}

/// Whether the situations can be calculated: cases and layers that were
/// sent, factors that are numbers above 0, each with its clause, at most one
/// on a value.
fn check_basis(subject: &Subject, basis: &BasisGiven) -> Result<(), String> {
    if basis.situations.len() > MAX_SITUATIONS {
        return Err(format!(
            "{} situations, at most {MAX_SITUATIONS}",
            basis.situations.len()
        ));
    }
    let mut names = HashSet::new();
    for s in &basis.situations {
        if empty(&s.name) || empty(&s.purpose) {
            return Err(format!(
                "a situation without a name or a purpose (\"{}\", \"{}\")",
                s.name, s.purpose
            ));
        }
        let at = |m: String| format!("situation \"{}\": {m}", s.name);
        if !names.insert(s.name.as_str()) {
            return Err(at("given twice".into()));
        }
        if s.cases.is_empty() {
            return Err(at(
                "no load case; one it does not find goes to `needed`".into()
            ));
        }
        let mut used = HashSet::new();
        for c in &s.cases {
            let Some(case) = subject.cases.get(c.load_case as usize) else {
                return Err(at(format!(
                    "load case {}, {} sent",
                    c.load_case,
                    subject.cases.len()
                )));
            };
            let at = |m: String| at(format!("load case \"{}\": {m}", case.name));
            if !used.insert(c.load_case) {
                return Err(at("used twice; other factors are another situation".into()));
            }
            factor("the factor on the loads", c.factor).map_err(at)?;
            if !(c.weight_factor.is_finite() && c.weight_factor >= 0.0) {
                return Err(at(format!(
                    "the factor on the structure's weight is {}, not 0 or more",
                    c.weight_factor
                )));
            }
            if empty(&c.source) && (c.factor, c.weight_factor) != (1.0, 1.0) {
                return Err(at("a factor without its clause".into()));
            }
        }
        let mut changed = HashSet::new();
        for g in &s.ground {
            let what = quantity(g.quantity);
            factor(&format!("the factor on the {what}"), g.divide_by).map_err(at)?;
            if empty(&g.source) {
                return Err(at(format!("a factor on the {what} without its clause")));
            }
            if g.quantity == Quantity::ConcreteWeight && !g.layers.is_empty() {
                return Err(at("the concrete's weight is not a layer's".into()));
            }
            let all: Vec<u32>;
            let layers = if g.layers.is_empty() {
                all = (0..subject.site.layers.len() as u32).collect();
                &all
            } else {
                &g.layers
            };
            for l in layers {
                if *l as usize >= subject.site.layers.len() {
                    return Err(at(format!("layer {l}, {} sent", subject.site.layers.len())));
                }
                if !changed.insert((what, *l)) {
                    return Err(at(format!("two factors on the {what} of layer {}", l + 1)));
                }
            }
        }
        if let Some(l) = s.rotation_limit {
            factor("the largest rotation", l).map_err(at)?;
        }
        factor("the factor on resistances", s.resistance_divide_by).map_err(at)?;
    }
    Ok(())
}

/// A quantity in words.
pub fn quantity(q: Quantity) -> &'static str {
    match q {
        Quantity::Weight => "weight per volume",
        Quantity::FrictionTangent => "tangent of the friction angle",
        Quantity::Cohesion => "cohesion",
        Quantity::UndrainedStrength => "undrained shear strength",
        Quantity::Subgrade => "subgrade modulus",
        Quantity::Stiffness => "stiffness",
        Quantity::RockStrength => "strength of the rock",
        Quantity::ConcreteWeight => "density of the concrete",
        Quantity::BondStrength => "bond strength on a micropile",
    }
}

/// Whether the verdicts are verdicts: each with its clause and words, on a
/// foot, a load case and a situation that were sent, its usage a number and
/// not above 1 where the clause is said to be kept.
fn check_verdicts(
    subject: &Subject,
    results: &[SituationResult],
    given: &[Verdict],
) -> Result<(), String> {
    for v in given {
        if empty(&v.clause) || empty(&v.title) {
            return Err(format!(
                "a verdict without a clause or a title (\"{}\", \"{}\")",
                v.clause, v.title
            ));
        }
        let bad = |m: String| Err(format!("verdict {} \"{}\": {m}", v.clause, v.title));
        if empty(&v.words) {
            return bad("nothing said of how it was found".into());
        }
        if let Place::Foot(f) = &v.place
            && !subject.feet.contains(f)
        {
            return bad(format!("foot \"{f}\" was not sent"));
        }
        if let Some(s) = v.situation
            && !results.iter().any(|r| r.situation == s)
        {
            return bad(format!("situation {s} has no result"));
        }
        if let Some(c) = v.load_case
            && c as usize >= subject.cases.len()
        {
            return bad(format!("load case {c}, {} sent", subject.cases.len()));
        }
        if let Some(u) = v.usage {
            if u.is_nan() || u < 0.0 {
                return bad(format!("a usage that is no share ({u})"));
            }
            if u > 1.0 && v.fulfilled == Some(true) {
                return bad(format!("said to be kept with a usage of {u}"));
            }
        }
        if [v.demand, v.limit].iter().flatten().any(|x| x.is_nan()) {
            return bad("a demand or a limit that is not a number".into());
        }
    }
    Ok(())
}

impl WasmHost {
    /// The norms the plugin in `dir` checks foundations by (its
    /// `foundation-check` export). None: it has no such export, for the
    /// caller to say that nothing is checked.
    pub fn foundation_methods(
        &self,
        dir: &Path,
    ) -> Result<Option<Vec<FoundationMethod>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, FOUNDATION_CHECK_EXPORT)? else {
            return Ok(None);
        };
        let export = guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        p.store.set_epoch_deadline(p.limits.deadline_ticks());
        let given = export
            .call_foundation_methods(&mut p.store)
            .map_err(|e| classify(e, &p.manifest, "foundation-check", p.limits))?;
        check_methods(&given).map_err(|m| refused(&p.manifest.plugin.name, &m))?;
        Ok(Some(given))
    }

    /// The situations to calculate for `subject` by method `method` of the
    /// plugin in `dir`. None: no such export. Errors, each naming the
    /// plugin: its own, a case or a layer that was not sent, a factor that
    /// is not a number above 0 or has no clause, two on one value.
    pub fn foundation_basis(
        &self,
        dir: &Path,
        method: &str,
        subject: &Subject,
    ) -> Result<Option<BasisGiven>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, FOUNDATION_CHECK_EXPORT)? else {
            return Ok(None);
        };
        let export = guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.store.set_epoch_deadline(p.limits.deadline_ticks());
        let given = export
            .call_basis(&mut p.store, method, subject)
            .map_err(|e| classify(e, &p.manifest, "foundation-check", p.limits))?
            .map_err(|e| refused(&name, &e))?;
        check_basis(subject, &given).map_err(|m| refused(&name, &m))?;
        Ok(Some(given))
    }

    /// The verdicts on `results`, the situations of `basis` calculated.
    /// None: no such export. Errors, each naming the plugin: its own, a
    /// verdict without a clause or words, on something that was not sent,
    /// with a usage that is not a share, or said to be kept above 1.
    pub fn foundation_verdicts(
        &self,
        dir: &Path,
        method: &str,
        subject: &Subject,
        basis: &BasisGiven,
        results: &[SituationResult],
    ) -> Result<Option<Vec<Verdict>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, FOUNDATION_CHECK_EXPORT)? else {
            return Ok(None);
        };
        let export = guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.store.set_epoch_deadline(p.limits.deadline_ticks());
        let given = export
            .call_judge(&mut p.store, method, subject, basis, results)
            .map_err(|e| classify(e, &p.manifest, "foundation-check", p.limits))?
            .map_err(|e| refused(&name, &e))?;
        check_verdicts(subject, results, &given).map_err(|m| refused(&name, &m))?;
        Ok(Some(given))
    }
}

fn refused(plugin: &str, why: &str) -> PluginError {
    PluginError::Runtime(format!("plugin {plugin}: foundation-check: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject() -> Subject {
        let layer = LayerValues {
            name: "gravel".into(),
            top: 0.0,
            bottom: None,
            weight: None,
            weight_saturated: None,
            friction_angle: None,
            cohesion: None,
            undrained_strength: None,
            stiffness: None,
            subgrade_at_two_metres: None,
            subgrade_constant: None,
            rock_strength: None,
            bond_strength: None,
        };
        let case = |name: &str| FoundationCase {
            name: name.into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            complete: true,
            feet: Vec::new(),
            of_weight: Vec::new(),
        };
        Subject {
            structure: "T1".into(),
            feet: vec!["a".into(), "b".into()],
            site: Site {
                id: "g".into(),
                layers: vec![layer.clone(), layer],
                slope: None,
                slope_direction: None,
                water: None,
                no_water_down_to: None,
                floods: false,
                not_counted_to: None,
                dug_away_to: None,
                site_checked: true,
            },
            shape: Shape {
                id: "f".into(),
                kind: "footing".into(),
                values: Vec::new(),
                words: Vec::new(),
            },
            cases: vec![case("wind"), case("ice")],
            failed: Vec::new(),
            measures: Vec::new(),
            parameters: String::new(),
        }
    }

    fn uses(load_case: u32, factor: f64) -> CaseUse {
        CaseUse {
            load_case,
            factor,
            weight_factor: 1.0,
            source: "rule 1 (invented)".into(),
        }
    }

    fn change(quantity: Quantity, divide_by: f64, layers: Vec<u32>) -> GroundChange {
        GroundChange {
            quantity,
            divide_by,
            layers,
            source: "rule 2 (invented)".into(),
        }
    }

    fn situation() -> Situation {
        Situation {
            name: "s".into(),
            purpose: "rule 1 (invented)".into(),
            cases: vec![uses(0, 1.7), uses(1, 1.0)],
            ground: vec![
                change(Quantity::FrictionTangent, 1.3, Vec::new()),
                change(Quantity::ConcreteWeight, 1.1, Vec::new()),
            ],
            rotation_limit: Some(0.01),
            resistance_divide_by: 1.0,
            methods: Vec::new(),
        }
    }

    fn basis(edit: impl Fn(&mut Situation)) -> Result<(), String> {
        let mut s = situation();
        edit(&mut s);
        check_basis(
            &subject(),
            &BasisGiven {
                situations: vec![s],
                needed: Vec::new(),
                not_safe: Vec::new(),
            },
        )
    }

    #[test]
    fn a_basis_is_taken_only_with_factors_that_can_be_applied() {
        basis(|_| {}).unwrap();
        basis(|s| s.cases[1].source.clear()).unwrap(); // (1 and 1: no factor)
        basis(|s| s.cases[0].weight_factor = 0.0).unwrap();
        type Edit = fn(&mut Situation);
        let refused: [(Edit, &str); 16] = [
            (|s| s.name.clear(), "without a name"),
            (|s| s.cases.clear(), "no load case"),
            (|s| s.cases[0].load_case = 2, "load case 2, 2 sent"),
            (|s| s.cases[1].load_case = 0, "\"wind\": used twice"),
            (|s| s.cases[0].factor = 0.0, "not above 0"),
            (|s| s.cases[0].factor = f64::NAN, "not above 0"),
            (|s| s.cases[0].weight_factor = -1.0, "not 0 or more"),
            (|s| s.cases[0].source.clear(), "without its clause"),
            (|s| s.ground[0].divide_by = f64::INFINITY, "not above 0"),
            (|s| s.ground[0].source.clear(), "without its clause"),
            (|s| s.ground[0].layers = vec![2], "layer 2, 2 sent"),
            (|s| s.ground[1].layers = vec![0], "not a layer's"),
            (
                |s| {
                    s.ground
                        .push(change(Quantity::FrictionTangent, 1.1, vec![1]))
                },
                "two factors on the tangent of the friction angle of layer 2",
            ),
            (|s| s.rotation_limit = Some(0.0), "largest rotation"),
            (|s| s.resistance_divide_by = -1.0, "factor on resistances"),
            (
                |s| {
                    s.ground
                        .push(change(Quantity::ConcreteWeight, 1.1, Vec::new()))
                },
                "two factors on the density of the concrete",
            ),
        ];
        for (edit, why) in refused {
            let e = basis(edit).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        let twice = BasisGiven {
            situations: vec![situation(), situation()],
            needed: Vec::new(),
            not_safe: Vec::new(),
        };
        assert!(
            check_basis(&subject(), &twice)
                .unwrap_err()
                .contains("given twice")
        );
    }

    fn verdict() -> Verdict {
        Verdict {
            clause: "rule 1".into(),
            title: "pulled out".into(),
            place: Place::Foot("a".into()),
            situation: Some(0),
            load_case: Some(1),
            usage: Some(1.0),
            fulfilled: Some(true),
            demand: Some(1e5),
            limit: Some(1e5),
            unit: "N".into(),
            words: "invented".into(),
            not_safe: None,
        }
    }

    #[test]
    fn a_verdict_is_taken_only_when_it_is_one() {
        let results = [SituationResult {
            situation: 0,
            feet: Vec::new(),
            whole: None,
            not_calculated: Vec::new(),
        }];
        let check = |edit: fn(&mut Verdict)| {
            let mut v = verdict();
            edit(&mut v);
            check_verdicts(&subject(), &results, &[v])
        };
        check(|_| {}).unwrap();
        // No resistance, not kept; and one that could not be judged.
        check(|v| {
            v.usage = Some(f64::INFINITY);
            v.fulfilled = Some(false);
        })
        .unwrap();
        check(|v| v.fulfilled = None).unwrap();
        type Edit = fn(&mut Verdict);
        let refused: [(Edit, &str); 9] = [
            (|v| v.clause.clear(), "without a clause"),
            (|v| v.words.clear(), "nothing said"),
            (
                |v| v.place = Place::Foot("c".into()),
                "foot \"c\" was not sent",
            ),
            (|v| v.situation = Some(1), "situation 1 has no result"),
            (|v| v.load_case = Some(2), "load case 2, 2 sent"),
            (|v| v.usage = Some(f64::NAN), "no share"),
            (|v| v.usage = Some(-0.1), "no share"),
            (|v| v.usage = Some(1.01), "kept with a usage of 1.01"),
            (|v| v.limit = Some(f64::NAN), "not a number"),
        ];
        for (edit, why) in refused {
            let e = check(edit).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }

    #[test]
    fn methods_are_checked() {
        let m = FoundationMethod {
            name: "n".into(),
            title: "Norm (invented)".into(),
            shapes: vec!["block".into()],
        };
        check_methods(std::slice::from_ref(&m)).unwrap();
        assert!(
            check_methods(&[m.clone(), m.clone()])
                .unwrap_err()
                .contains("two methods")
        );
        let none = FoundationMethod {
            shapes: Vec::new(),
            ..m
        };
        assert!(check_methods(&[none]).unwrap_err().contains("no kind"));
    }
}
