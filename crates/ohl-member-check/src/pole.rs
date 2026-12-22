// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A pole's shaft checked by a design code's plugin** (2026-12-22,
//! roadmap O4 stage 3; built, in active development, not approved yet):
//! the pole check of `ohl-structures-fe` gives the forces along the shaft,
//! the plugin's `pole-check` export what its code allows there.
//!
//! - **The names in the files stay** ([`METHODS`]): `asce48-19` (a steel
//!   shaft's default) is a method of the bundled plugin `asce10`,
//!   `sia263-2013` and `sia265-2012` (a wood pole with its strength class)
//!   of `sia263`. No file changes.
//! - **Found or not checked** ([`find`]): only OpenOHL's own bundled
//!   plugins are asked. One that is missing, does not load, has no
//!   `pole-check` or fails leaves the pole NOT CHECKED, NOT ON THE SAFE
//!   SIDE, with why — never another method, never a pass.
//! - **The structure's parameter file** (`Plugins/<plugin>.toml` beside
//!   the structure) reaches the pole check as it reaches the member check:
//!   its γ_M1 is a pole shaft's too.
//! - **One call per pole** with every load case given
//!   ([`ohl_structures_fe::pole::check_pole_cases`]).
//! - **The strength and moisture classes** the applications offer are the
//!   plugin's ([`wood_classes`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ohl_plugins::pole_check as wit;
use ohl_structures_fe::pole::{
    NoShaftCode, Pole, PoleCode, ShaftAnswer, ShaftCode, ShaftInput, ShaftResult, WOOD_METHOD,
};

use crate::NOT_CHECKED;

/// The pole methods' names in the files and the bundled plugin giving
/// each.
pub const METHODS: &[(&str, &str)] = &[
    ("asce48-19", "asce10"),
    ("sia263-2013", "sia263"),
    ("sia265-2012", "sia263"),
];

/// A pole method found in its bundled plugin.
#[derive(Debug, Clone)]
struct Method {
    plugin: &'static str,
    dir: PathBuf,
    /// As the plugin describes it: its name, title and classes.
    info: wit::PoleMethod,
}

/// The pole method named `name` in its bundled plugin (what a plugin
/// gives is asked once per process). Err: why it is not there.
fn method(name: &str) -> Result<Method, String> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, Vec<wit::PoleMethod>>>> = Mutex::new(None);
    let plugin = METHODS
        .iter()
        .find(|m| m.0 == name)
        .map(|m| m.1)
        .ok_or_else(|| format!("no plugin of OpenOHL gives the pole method {name}"))?;
    let refused = |why: String| format!("the bundled plugin {plugin} {why}");
    let dir = crate::bundled_root()
        .ok_or_else(|| {
            refused("is not found: OpenOHL's plugins/codes folder is not beside the program".into())
        })?
        .join(plugin);
    let known = || {
        KNOWN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let kept = known().as_ref().and_then(|k| k.get(&dir).cloned());
    let given = match kept {
        Some(g) => g,
        None => {
            let host = crate::host().map_err(|e| refused(format!("cannot run: {e}")))?;
            let given = host
                .pole_methods(&dir)
                .map_err(|e| refused(format!("does not load: {e}")))?
                .ok_or_else(|| {
                    refused("gives no pole check (not built, or built without pole-check)".into())
                })?;
            known()
                .get_or_insert_default()
                .insert(dir.clone(), given.clone());
            given
        }
    };
    let names: Vec<String> = given.iter().map(|m| m.name.clone()).collect();
    let info = given.into_iter().find(|m| m.name == name).ok_or_else(|| {
        refused(format!(
            "has no pole method {name} (it gives: {})",
            names.join(", ")
        ))
    })?;
    Ok(Method { plugin, dir, info })
}

/// Every pole method the files may name found in its bundled plugin (for
/// [`crate::check_bundled`], as the applications start). Err: the plugin
/// and why not.
pub(crate) fn check_methods() -> Result<(), (&'static str, String)> {
    for (name, plugin) in METHODS {
        method(name).map_err(|e| (*plugin, e))?;
    }
    Ok(())
}

/// The design code of a pole, found with the structure's parameter file for
/// it, ready to check its shaft ([`find`]). A pole with a capacity of its
/// own has none and is checked without.
#[derive(Debug, Clone)]
pub struct PoleShaftCode {
    /// None: the pole needs no code. Err: why it is not checked.
    found: Option<Result<(Method, String), String>>,
}

/// The design code `pole` is checked by ([`Pole::code_method`]), in its
/// bundled plugin, with the structure's parameter file for the plugin
/// (`Plugins/<plugin>.toml` in `dir`, the structure file's folder). What is
/// wrong — the plugin missing or not loading, a parameter file that does
/// not read, a class the code does not know — is said by the check, each
/// load case not checked.
///
/// Expected cost: a look at the plugin's folder and the parameter file (the
/// plugin asked once per process).
pub fn find(pole: &Pole, dir: Option<&Path>) -> PoleShaftCode {
    let Some(name) = pole.code_method() else {
        return PoleShaftCode { found: None };
    };
    let found = method(name).and_then(|m| {
        if name == WOOD_METHOD
            && let Some(e) = WoodClasses::of(&m.info)
                .unknown(pole.strength_class.as_deref(), pole.moisture_class)
        {
            return Err(e);
        }
        let parameters = crate::parameters(m.plugin, dir)?.map_or(String::new(), |p| p.1);
        Ok((m, parameters))
    });
    PoleShaftCode {
        found: Some(found.map_err(|e| not_checked(pole, name, &e))),
    }
}

/// Said of a pole its code did not check, and why.
fn not_checked(pole: &Pole, method: &str, why: &str) -> String {
    format!(
        "pole {}: {NOT_CHECKED}: its shaft is to be checked by {method}, and {why}; an overload \
         would not be found, and no other method is used in its place. Mend what is named here, \
         or give the pole a capacity of its own",
        pole.id
    )
}

impl PoleShaftCode {
    /// Why the pole will not be checked (none: its code is ready, or it
    /// needs none).
    pub fn error(&self) -> Option<&str> {
        self.found
            .as_ref()
            .and_then(|f| f.as_ref().err())
            .map(String::as_str)
    }
}

impl ShaftCode for PoleShaftCode {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        let (m, parameters) = match &self.found {
            None => return NoShaftCode.check_shaft(input),
            Some(f) => f.as_ref().map_err(Clone::clone)?,
        };
        let name = m.info.name.as_str();
        let refused = |why: String| not_checked(input.pole, name, &why);
        let host = crate::host()
            .map_err(|e| refused(format!("the bundled plugin {} cannot run: {e}", m.plugin)))?;
        let given = host
            .check_pole(&m.dir, name, &wit_input(input, parameters))
            .map_err(|e| refused(e.to_string()))?
            .ok_or_else(|| {
                refused(format!(
                    "the bundled plugin {} gives no pole check",
                    m.plugin
                ))
            })?;
        Ok(ShaftAnswer {
            title: m.info.title.clone(),
            results: given
                .into_iter()
                .map(|r| ShaftResult {
                    section: r.section as usize,
                    usage: r.usage,
                    capacity: r.capacity,
                    check: r.check,
                    basis: r.basis,
                    not_safe: r.not_safe,
                })
                .collect(),
        })
    }
}

/// The interface's records for `input`, with the text of the structure's
/// parameter file for the plugin.
fn wit_input(input: &ShaftInput, parameters: &str) -> wit::PoleInput {
    let p = input.pole;
    wit::PoleInput {
        pole: wit::Pole {
            id: p.id.clone(),
            height: p.height(),
            mid_diameter: p.diameter_at(p.height() / 2.0),
            sides: p.sides,
            bend_radius: p.bend_radius,
            yield_strength: p.yield_strength,
            strength_class: p.strength_class.clone(),
            moisture_class: p.moisture_class,
            sections: input
                .heights
                .iter()
                .map(|h| wit::Section {
                    height: *h,
                    diameter: p.diameter_at(*h),
                    wall: p.wall,
                })
                .collect(),
        },
        cases: input
            .cases
            .iter()
            .map(|c| wit::PoleCase {
                name: c.name.clone(),
                strength: c.strength,
                forces: c
                    .forces
                    .iter()
                    .map(|f| wit::Forces {
                        axial: f.axial,
                        moment: f.moment,
                        shear: f.shear,
                        torsion: f.torsion,
                    })
                    .collect(),
            })
            .collect(),
        parameters: parameters.to_owned(),
    }
}

/// The names in the files of the codes a steel shaft may be checked by, the
/// default first.
pub fn steel_codes() -> Vec<&'static str> {
    PoleCode::ALL.map(PoleCode::name).to_vec()
}

/// The classes of the timber code, as its plugin gives them.
#[derive(Debug, Clone, PartialEq)]
pub struct WoodClasses {
    /// The code as results name it.
    pub title: String,
    /// Its strength classes.
    pub strength: Vec<WoodClass>,
    /// Its moisture classes.
    pub moisture: Vec<u8>,
}

/// A strength class of the timber code.
#[derive(Debug, Clone, PartialEq)]
pub struct WoodClass {
    /// Its name as files write it ("C24").
    pub name: String,
    /// In words, with its source.
    pub description: String,
    /// The modulus of elasticity the code gives for a pole's P-Delta, on
    /// the safe side (its 5 % value), Pa (none: not given).
    pub elasticity: Option<f64>,
}

/// The strength and moisture classes a wood pole may be of, for the lists
/// the applications offer. Err: the timber code's plugin gives none, and
/// why.
pub fn wood_classes() -> Result<WoodClasses, String> {
    method(WOOD_METHOD).map(|m| WoodClasses::of(&m.info))
}

impl WoodClasses {
    fn of(m: &wit::PoleMethod) -> Self {
        Self {
            title: m.title.clone(),
            strength: m
                .strength_classes
                .iter()
                .map(|c| WoodClass {
                    name: c.name.clone(),
                    description: c.description.clone(),
                    elasticity: c.elasticity,
                })
                .collect(),
            moisture: m.moisture_classes.clone(),
        }
    }

    /// The strength class named `name` (in any case).
    pub fn class(&self, name: &str) -> Option<&WoodClass> {
        self.strength
            .iter()
            .find(|k| k.name.eq_ignore_ascii_case(name.trim()))
    }

    /// A strength or moisture class the code does not know, in words with
    /// those it knows (none: both known, or not given).
    pub fn unknown(&self, strength: Option<&str>, moisture: Option<u8>) -> Option<String> {
        if let Some(c) = strength
            && self.class(c).is_none()
        {
            let names: Vec<&str> = self.strength.iter().map(|k| k.name.as_str()).collect();
            return Some(format!(
                "strength_class \"{c}\" is not one of {} ({})",
                self.title,
                names.join(", ")
            ));
        }
        if let Some(c) = moisture
            && !self.moisture.contains(&c)
        {
            let known: Vec<String> = self.moisture.iter().map(u8::to_string).collect();
            return Some(format!(
                "moisture_class {c} is not one of {} ({})",
                self.title,
                known.join(", ")
            ));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classes() -> WoodClasses {
        WoodClasses::of(&wit::PoleMethod {
            name: WOOD_METHOD.into(),
            title: "Timber code".into(),
            steel: false,
            wood: true,
            strength_classes: ["A1", "B2"]
                .map(|name| wit::StrengthClass {
                    name: name.into(),
                    description: String::new(),
                    elasticity: None,
                })
                .to_vec(),
            moisture_classes: vec![1, 2],
        })
    }

    /// Every name the files may hold has its bundled plugin.
    #[test]
    fn every_name_in_the_files_has_a_plugin() {
        for name in steel_codes().into_iter().chain([WOOD_METHOD]) {
            let m = METHODS.iter().find(|m| m.0 == name);
            assert!(m.is_some_and(|m| crate::is_bundled(m.1)), "{name}");
        }
    }

    /// A class is known in any case and with spaces around it; another is
    /// named with those there are.
    #[test]
    fn an_unknown_class_is_said_with_the_known_ones() {
        let c = classes();
        assert_eq!(c.unknown(Some(" b2 "), Some(2)), None);
        assert_eq!(c.unknown(None, None), None);
        assert_eq!(
            c.unknown(Some("C99"), None).as_deref(),
            Some("strength_class \"C99\" is not one of Timber code (A1, B2)")
        );
        assert_eq!(
            c.unknown(Some("A1"), Some(4)).as_deref(),
            Some("moisture_class 4 is not one of Timber code (1, 2)")
        );
    }

    /// A pole whose code is not there: every load case an error that says
    /// so, never a pass; a pole with a capacity of its own needs none.
    #[test]
    fn a_missing_code_is_not_a_pass() {
        let steel = |extra: &str| {
            Pole::parse(&format!(
                "id = \"s\"\nmaterial = \"steel\"\nlength = \"12 m\"\n\
                 top_diameter = \"400 mm\"\nground_diameter = \"400 mm\"\nwall = \"8 mm\"\n{extra}"
            ))
            .unwrap()
        };
        let pole = steel("yield = \"345 MPa\"\n");
        let code = PoleShaftCode {
            found: Some(Err(not_checked(&pole, "asce48-19", "the plugin is gone"))),
        };
        assert!(code.error().is_some());
        let loading = ohl_structures_fe::PoleLoading {
            name: "wind",
            loads: &[],
            wind: [500.0, 0.0],
            strength: 1.0,
            self_weight: 1.0,
            lean: [0.0; 2],
        };
        let check = |p: &Pole, code: &PoleShaftCode| {
            ohl_structures_fe::check_pole_cases(
                p,
                &[loading],
                false,
                code,
                &ohl_structures_fe::default_budget(),
            )
            .pop()
            .unwrap()
        };
        let e = check(&pole, &code).unwrap_err();
        assert!(
            e.contains(NOT_CHECKED) && e.contains("the plugin is gone"),
            "{e}"
        );
        let own = steel("moment_capacity = \"500 kN m\"\n");
        let code = find(&own, None);
        assert!(code.error().is_none());
        assert!(check(&own, &code).is_ok());
    }
}
