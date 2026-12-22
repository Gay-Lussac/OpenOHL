// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The optional `structure-load-values` interface (2026-12-22, roadmap O4
//! stage 2; built, in active development, not approved yet): the values a
//! standard gives for the wind and the snow on a structure, as data. OpenOHL
//! asks once and applies them itself. The export is looked up alone, by its
//! name, so a plugin without it loads as before.

use std::path::Path;

use crate::{PluginError, WasmHost, classify};

mod bindings {
    wasmtime::component::bindgen!({
        world: "structure-load-values-export",
        path: "wit",
    });
}

pub use bindings::exports::ohl::plugin::structure_load_values::{
    AltitudeLimit, ForceCoefficient, GroundSnow, Inclination, ReferenceWidth, ShaftCoefficient,
    SnowCoefficient, SnowValues, WindValues,
};

/// Export name of the optional `structure-load-values` interface of any
/// plugin.
pub const LOAD_VALUES_EXPORT: &str = "ohl:plugin/structure-load-values@0.1.0";

/// What a plugin gives for the wind and the snow on a structure.
#[derive(Debug, Clone)]
pub struct LoadValues {
    /// The wind on its members and on a pole's shaft (none: not given).
    pub wind: Option<WindValues>,
    /// The snow on it (none: not given).
    pub snow: Option<SnowValues>,
}

/// The `structure-load-values` export of an instance, looked up alone.
fn guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<bindings::exports::ohl::plugin::structure_load_values::Guest> {
    let pre = instance.instance_pre(&*store);
    bindings::exports::ohl::plugin::structure_load_values::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// A number above 0.
fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

/// `what` said: not empty.
fn said(what: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{what}: not said where it comes from"));
    }
    Ok(())
}

/// An inclination factor that can be applied: angles rising from 0 to
/// below 90, a value above 0 per angle in every row.
fn check_inclination(what: &str, i: &Inclination) -> Result<(), String> {
    let rising = i.angles.len() >= 2
        && i.angles.first() == Some(&0.0)
        && i.angles.windows(2).all(|w| w[1] > w[0])
        && i.angles.last().is_some_and(|a| *a < 90.0);
    if !rising {
        return Err(format!(
            "{what}: angles rising from 0 to below 90° needed, given {:?}",
            i.angles
        ));
    }
    if i.rows.is_empty()
        || i.rows
            .iter()
            .any(|r| r.len() != i.angles.len() || !r.iter().all(|x| positive(*x)))
    {
        return Err(format!(
            "{what}: rows of a factor above 0 per angle needed, given {:?}",
            i.rows
        ));
    }
    for t in [&i.table, &i.page, &i.profiles, &i.name] {
        said(what, t)?;
    }
    Ok(())
}

/// The wind values, checked: every coefficient above 0 with its source,
/// every inclination factor one that can be applied, a shape's entries all
/// of use. The error says which not.
fn check_wind(w: &WindValues) -> Result<(), String> {
    said("the wind values", &w.standard)?;
    for (k, c) in w.coefficients.iter().enumerate() {
        let what = format!("the force coefficient of {}", c.shape);
        said("a force coefficient's shape", &c.shape)?;
        said(&what, &c.source)?;
        if !positive(c.coefficient) {
            return Err(format!("{what}: {} (above 0)", c.coefficient));
        }
        if c.back_legs_up_to.is_some_and(|x| !positive(x)) {
            return Err(format!("{what}: a limit on the back legs that is none"));
        }
        if w.coefficients[..k]
            .iter()
            .any(|b| b.shape == c.shape && b.back_legs_up_to.is_none())
        {
            return Err(format!("{what}: given twice"));
        }
    }
    if !positive(w.plate) {
        return Err(format!("the plate's coefficient: {} (above 0)", w.plate));
    }
    check_inclination("the sharp-edged profiles' inclination", &w.sharp_edged)?;
    check_inclination("the round bars' inclination", &w.round)?;
    for (what, s) in [
        ("a round pole's coefficient", &w.round_shaft),
        ("a polygonal pole's coefficient", &w.polygonal_shaft),
    ] {
        said(what, &s.source)?;
        if !positive(s.coefficient) {
            return Err(format!("{what}: {} (above 0)", s.coefficient));
        }
    }
    Ok(())
}

/// The snow values, checked: numbers, the clauses said.
fn check_snow(s: &SnowValues) -> Result<(), String> {
    said("the snow values", &s.standard)?;
    let g = &s.ground;
    said("the snow on the ground", &g.source)?;
    if !positive(g.base) || !positive(g.altitude) || !(g.least.is_finite() && g.least >= 0.0) {
        return Err(format!(
            "the snow on the ground: {} N/m², {} m, at least {} N/m²",
            g.base, g.altitude, g.least
        ));
    }
    if let Some(l) = &g.up_to {
        said("the snow's altitude limit", &l.clause)?;
        said("the snow's altitude limit", &l.above)?;
        if !positive(l.altitude) {
            return Err(format!(
                "the snow's altitude limit: {} m (above 0)",
                l.altitude
            ));
        }
    }
    for (what, c) in [("μ", &s.shape), ("C_e", &s.exposure), ("C_T", &s.thermal)] {
        said(what, &c.clause)?;
        if !positive(c.value) {
            return Err(format!("{what}: {} (above 0)", c.value));
        }
    }
    Ok(())
}

impl WasmHost {
    /// The wind and snow values of the plugin in `dir` (its
    /// `structure-load-values` export), checked. None: the plugin has no
    /// such export — for the caller to say what is then not covered.
    /// Errors name the plugin and the value that is none.
    ///
    /// Expected cost: one instance of the plugin; to be asked once and
    /// kept, not per structure.
    pub fn structure_load_values(&self, dir: &Path) -> Result<Option<LoadValues>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, LOAD_VALUES_EXPORT)? else {
            return Ok(None);
        };
        let export = guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        p.store.set_epoch_deadline(p.limits.deadline_ticks());
        let wind = export
            .call_wind(&mut p.store)
            .map_err(|e| classify(e, &p.manifest, "structure-load-values", p.limits))?;
        let snow = export
            .call_snow(&mut p.store)
            .map_err(|e| classify(e, &p.manifest, "structure-load-values", p.limits))?;
        let name = &p.manifest.plugin.name;
        let refused =
            |e: String| PluginError::Runtime(format!("plugin {name}: structure-load-values: {e}"));
        wind.as_ref().map_or(Ok(()), check_wind).map_err(refused)?;
        snow.as_ref().map_or(Ok(()), check_snow).map_err(refused)?;
        Ok(Some(LoadValues { wind, snow }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wind() -> WindValues {
        let curve = || Inclination {
            angles: vec![0.0, 30.0, 60.0],
            rows: vec![vec![1.0, 0.9, 0.7]],
            table: "Table 1".into(),
            page: "p. 1".into(),
            profiles: "bars".into(),
            name: "k".into(),
        };
        let shaft = || ShaftCoefficient {
            coefficient: 1.1,
            source: "Table 2".into(),
        };
        let coefficient = |back_legs_up_to| ForceCoefficient {
            shape: "double_angle".into(),
            back_legs_up_to,
            coefficient: 1.7,
            reference: ReferenceWidth::LargerExtent,
            source: "Table 3".into(),
        };
        WindValues {
            standard: "Code 1".into(),
            coefficients: vec![coefficient(Some(0.4)), coefficient(None)],
            plate: 1.9,
            sharp_edged: curve(),
            round: curve(),
            round_shaft: shaft(),
            polygonal_shaft: shaft(),
        }
    }

    /// Values that cannot be applied are refused, with which.
    #[test]
    fn the_wind_values_are_checked() {
        assert_eq!(check_wind(&wind()), Ok(()));
        type Change = fn(&mut WindValues);
        let bad: [(&str, Change); 9] = [
            ("the wind values", |w| w.standard.clear()),
            ("double_angle: NaN", |w| {
                w.coefficients[1].coefficient = f64::NAN
            }),
            ("not said where", |w| w.coefficients[0].source.clear()),
            ("given twice", |w| w.coefficients.swap(0, 1)),
            ("plate", |w| w.plate = 0.0),
            ("sharp-edged", |w| w.sharp_edged.angles[0] = 5.0),
            ("round bars", |w| w.round.rows[0].truncate(2)),
            ("round bars", |w| w.round.rows.clear()),
            ("polygonal pole", |w| w.polygonal_shaft.coefficient = -1.0),
        ];
        for (says, change) in bad {
            let mut w = wind();
            change(&mut w);
            let e = check_wind(&w).unwrap_err();
            assert!(e.contains(says), "{says}: {e}");
        }
    }

    #[test]
    fn the_snow_values_are_checked() {
        let c = |value| SnowCoefficient {
            value,
            clause: "1.2".into(),
            condition: String::new(),
        };
        let snow = |base, shape| SnowValues {
            standard: "Code 1".into(),
            ground: GroundSnow {
                base,
                altitude: 500.0,
                least: 0.0,
                source: "(1)".into(),
                up_to: None,
            },
            shape: c(shape),
            exposure: c(1.0),
            thermal: c(1.0),
        };
        assert_eq!(check_snow(&snow(500.0, 0.7)), Ok(()));
        assert!(check_snow(&snow(f64::INFINITY, 0.7)).is_err());
        let mut limited = snow(500.0, 0.7);
        let mut limit = |altitude, clause: &str| {
            limited.ground.up_to = Some(AltitudeLimit {
                altitude,
                clause: clause.into(),
                above: "a study".into(),
            });
            check_snow(&limited)
        };
        assert_eq!(limit(1500.0, "1.3"), Ok(()));
        assert!(limit(f64::NAN, "1.3").unwrap_err().contains("altitude"));
        assert!(limit(1500.0, " ").unwrap_err().contains("not said"));
        let e = check_snow(&snow(500.0, 0.0)).unwrap_err();
        assert!(e.contains("μ"), "{e}");
    }
}
