// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The optional `pole-check` interface (2026-12-22, roadmap O4 stage 3;
//! built, in active development, not approved yet): a pole's shaft checked
//! by a design code. OpenOHL sends the shaft's sections with the forces of
//! every load case there; the plugin gives per case the section that
//! governs. The export is looked up alone, by its name, so a plugin
//! without it loads as before.

use std::path::Path;

use crate::{PluginError, WasmHost, classify};

mod bindings {
    wasmtime::component::bindgen!({
        world: "pole-check-export",
        path: "wit",
    });
}

pub use bindings::exports::ohl::plugin::pole_check::{
    Forces, Pole, PoleCase, PoleInput, PoleMethod, PoleResult, Section, StrengthClass,
};

/// Export name of the optional `pole-check` interface of any plugin.
pub const POLE_CHECK_EXPORT: &str = "ohl:plugin/pole-check@0.1.0";

/// The `pole-check` export of an instance, looked up alone.
fn guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<bindings::exports::ohl::plugin::pole_check::Guest> {
    let pre = instance.instance_pre(&*store);
    bindings::exports::ohl::plugin::pole_check::GuestIndices::new(&pre)?.load(&mut *store, instance)
}

/// What a plugin gave as its pole methods, checked: each named and titled,
/// each name once, for steel or wood shafts. Errors name plugin `name`.
fn check_methods(name: &str, given: &[PoleMethod]) -> Result<(), PluginError> {
    let bad = |m: String| PluginError::Runtime(format!("plugin {name}: pole-methods: {m}"));
    let mut seen = std::collections::HashSet::new();
    for m in given {
        if m.name.trim().is_empty() || m.title.trim().is_empty() {
            return Err(bad(format!(
                "a method without a name or a title (\"{}\", \"{}\")",
                m.name, m.title
            )));
        }
        if !seen.insert(m.name.as_str()) {
            return Err(bad(format!("two methods named {}", m.name)));
        }
        if !m.steel && !m.wood {
            return Err(bad(format!(
                "method {} is for neither steel nor wood shafts",
                m.name
            )));
        }
        if m.strength_classes.iter().any(|c| c.name.trim().is_empty()) {
            return Err(bad(format!(
                "method {}: a strength class without a name",
                m.name
            )));
        }
        if let Some(c) = m
            .strength_classes
            .iter()
            .find(|c| c.elasticity.is_some_and(|e| !(e.is_finite() && e > 0.0)))
        {
            return Err(bad(format!(
                "method {}: strength class {}: a modulus of elasticity that is none",
                m.name, c.name
            )));
        }
    }
    Ok(())
}

/// What a plugin gave for `input` by `check-pole`, checked: one result per
/// load case; a section that was sent; a usage that is a number (infinite:
/// not allowed at all), 0 or more; a capacity that is a number, 0 or more;
/// what governs in words. Errors name plugin `name` and the load case.
fn check_output(name: &str, input: &PoleInput, given: &[PoleResult]) -> Result<(), PluginError> {
    let bad = |m: String| {
        PluginError::Runtime(format!(
            "plugin {name}: pole-check: pole {}: {m}",
            input.pole.id
        ))
    };
    if given.len() != input.cases.len() {
        return Err(bad(format!(
            "{} result(s) for {} load case(s)",
            given.len(),
            input.cases.len()
        )));
    }
    for (case, r) in input.cases.iter().zip(given) {
        let bad = |m: String| bad(format!("load case \"{}\": {m}", case.name));
        if r.section as usize >= input.pole.sections.len() {
            return Err(bad(format!(
                "section {} governs, {} sent",
                r.section,
                input.pole.sections.len()
            )));
        }
        if r.usage.is_nan() || r.usage < 0.0 {
            return Err(bad(format!("a usage that is no share ({})", r.usage)));
        }
        if r.capacity.is_nan() || r.capacity < 0.0 {
            return Err(bad(format!(
                "a moment capacity that is none ({})",
                r.capacity
            )));
        }
        if r.check.trim().is_empty() {
            return Err(bad("nothing said of what governs".into()));
        }
    }
    Ok(())
}

impl WasmHost {
    /// The pole methods of the plugin in `dir` (its `pole-check` export),
    /// with the strength and moisture classes each knows. None: the plugin
    /// has no such export — for the caller to say which pole is then not
    /// checked, never to pass it. Errors name the plugin.
    pub fn pole_methods(&self, dir: &Path) -> Result<Option<Vec<PoleMethod>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, POLE_CHECK_EXPORT)? else {
            return Ok(None);
        };
        let export = guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        p.store.set_epoch_deadline(p.limits.deadline_ticks());
        let given = export
            .call_pole_methods(&mut p.store)
            .map_err(|e| classify(e, &p.manifest, "pole-check", p.limits))?;
        check_methods(&p.manifest.plugin.name, &given)?;
        Ok(Some(given))
    }

    /// The pole of `input` checked by method `method` of the plugin in
    /// `dir` through its `pole-check` export, every load case in this one
    /// call: a result per load case, in their order. None: the plugin has
    /// no such export (the pole is not checked, for the caller to say).
    /// Errors, each naming the plugin: its own error (a strength class its
    /// code does not know), another number of results than load cases, a
    /// section not sent, a usage or a capacity that is not a number or
    /// negative.
    pub fn check_pole(
        &self,
        dir: &Path,
        method: &str,
        input: &PoleInput,
    ) -> Result<Option<Vec<PoleResult>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, POLE_CHECK_EXPORT)? else {
            return Ok(None);
        };
        let export = guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.store.set_epoch_deadline(p.limits.deadline_ticks());
        let given = export
            .call_check_pole(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "pole-check", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_output(&name, input, &given)?;
        Ok(Some(given))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> PoleInput {
        let forces = Forces {
            axial: 1.0,
            moment: 2.0,
            shear: 3.0,
            torsion: 0.0,
        };
        let case = |name: &str| PoleCase {
            name: name.into(),
            strength: 1.0,
            forces: vec![forces; 2],
        };
        PoleInput {
            pole: Pole {
                id: "p".into(),
                height: 10.0,
                mid_diameter: 0.3,
                sides: None,
                bend_radius: None,
                yield_strength: Some(355e6),
                strength_class: None,
                moisture_class: None,
                sections: [0.0, 10.0]
                    .map(|height| Section {
                        height,
                        diameter: 0.3,
                        wall: Some(0.008),
                    })
                    .to_vec(),
            },
            cases: vec![case("wind"), case("ice")],
            parameters: String::new(),
        }
    }

    fn result() -> PoleResult {
        PoleResult {
            section: 1,
            usage: 0.5,
            capacity: 1e5,
            check: "bending (1.2)".into(),
            basis: String::new(),
            not_safe: None,
        }
    }

    /// An answer is taken only when it is one: a result per load case, a
    /// section sent, numbers; an infinite usage is an answer (not allowed).
    #[test]
    fn a_pole_answer_is_checked() {
        let i = input();
        let ok = |r: &[PoleResult]| check_output("t", &i, r);
        assert!(ok(&[result(), result()]).is_ok());
        let not_allowed = PoleResult {
            usage: f64::INFINITY,
            capacity: 0.0,
            ..result()
        };
        assert!(ok(&[result(), not_allowed]).is_ok());
        let refused = |r: &[PoleResult], why: &str| {
            let e = ok(r).unwrap_err().to_string();
            assert!(e.contains(why) && e.contains("plugin t"), "{e}");
        };
        refused(&[result()], "1 result(s) for 2 load case(s)");
        refused(&[], "0 result(s)");
        for (bad, why) in [
            (
                PoleResult {
                    section: 2,
                    ..result()
                },
                "section 2 governs, 2 sent",
            ),
            (
                PoleResult {
                    usage: f64::NAN,
                    ..result()
                },
                "no share",
            ),
            (
                PoleResult {
                    usage: -0.1,
                    ..result()
                },
                "no share",
            ),
            (
                PoleResult {
                    capacity: f64::NAN,
                    ..result()
                },
                "moment capacity",
            ),
            (
                PoleResult {
                    check: " ".into(),
                    ..result()
                },
                "nothing said",
            ),
        ] {
            refused(&[result(), bad.clone()], why);
            // The load case is named.
            refused(&[result(), bad], "\"ice\"");
        }
    }

    #[test]
    fn pole_methods_are_checked() {
        let m = PoleMethod {
            name: "code-1".into(),
            title: "Code 1".into(),
            steel: true,
            wood: false,
            strength_classes: Vec::new(),
            moisture_classes: Vec::new(),
        };
        assert!(check_methods("t", std::slice::from_ref(&m)).is_ok());
        assert!(check_methods("t", &[]).is_ok());
        let refused = |given: &[PoleMethod], why: &str| {
            let e = check_methods("t", given).unwrap_err().to_string();
            assert!(e.contains(why), "{e}");
        };
        refused(&[m.clone(), m.clone()], "two methods named code-1");
        refused(
            &[PoleMethod {
                title: String::new(),
                ..m.clone()
            }],
            "without a name or a title",
        );
        refused(
            &[PoleMethod {
                steel: false,
                ..m.clone()
            }],
            "neither steel nor wood",
        );
        refused(
            &[PoleMethod {
                strength_classes: vec![StrengthClass {
                    name: "A1".into(),
                    description: String::new(),
                    elasticity: Some(0.0),
                }],
                ..m
            }],
            "class A1: a modulus",
        );
    }
}
