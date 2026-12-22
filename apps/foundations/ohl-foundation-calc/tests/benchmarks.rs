// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The validation cases of `benchmarks/`: published worked examples and
//! measured load tests.

use std::path::Path;

use ohl_foundation_calc::broms::{Clay, Sand};
use ohl_foundation_calc::ivey::{self, Strength};
use ohl_foundation_calc::springs::{Body, Load, Side};
use ohl_foundation_calc::{hays, sulzberger};
use ohl_validation::{Calculation, Inputs, Outputs, Registry, Report, load_cases};

/// A number of the case.
fn n(i: &Inputs, key: &str) -> Result<f64, String> {
    i.get(key)
        .and_then(toml_number)
        .ok_or_else(|| format!("no {key}"))
}

fn toml_number(v: &toml::Value) -> Option<f64> {
    v.as_float().or(v.as_integer().map(|v| v as f64))
}

type Run = fn(&Inputs) -> Result<Outputs, String>;

struct Method(&'static str, Run);

impl Calculation for Method {
    fn id(&self) -> &'static str {
        self.0
    }
    fn description(&self) -> &'static str {
        "a method of the foundations application"
    }
    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        self.1(inputs)
    }
}

/// The horizontal force `height` up at which `factor` of the force and its
/// moment is 1, kN.
fn force(height: f64, factor: impl Fn(f64, f64) -> f64) -> f64 {
    factor(1.0, height) / 1e3
}

fn clay(i: &Inputs) -> Result<Outputs, String> {
    let (width, depth) = (n(i, "width_m")?, n(i, "depth_m")?);
    let (strength, height) = (n(i, "strength_kpa")? * 1e3, n(i, "height_m")?);
    let pier = hays::Pier {
        width,
        depth,
        strength,
        weight: n(i, "weight_kn_m3")? * 1e3,
    };
    let broms = Clay {
        width,
        depth,
        strength,
    };
    Ok([
        (
            "hays_force_kn".to_owned(),
            force(height, |h, m| pier.failure(h, m).factor),
        ),
        (
            "broms_force_kn".to_owned(),
            force(height, |h, m| broms.factor(h, m)),
        ),
    ]
    .into())
}

fn sand(i: &Inputs) -> Result<Outputs, String> {
    let s = Sand {
        width: n(i, "width_m")?,
        depth: n(i, "depth_m")?,
        weight: n(i, "weight_kn_m3")? * 1e3,
        friction_angle: n(i, "friction_deg")?.to_radians(),
    };
    let f = force(n(i, "height_m")?, |h, m| s.factor(h, m));
    Ok([("broms_force_kn".to_owned(), f)].into())
}

fn ivey_pier(i: &Inputs) -> Result<Outputs, String> {
    let strength = |part: &str| -> Result<Strength, String> {
        Ok(Strength {
            cohesion: n(i, &format!("cohesion_{part}_kpa"))? * 1e3,
            friction_angle: n(i, &format!("friction_{part}_deg"))?.to_radians(),
        })
    };
    let pier = ivey::Pier {
        diameter: n(i, "width_m")?,
        depth: n(i, "depth_m")?,
        weight: n(i, "weight_kn_m3")? * 1e3,
        above: strength("above")?,
        below: strength("below")?,
        vertical: n(i, "vertical_kn")? * 1e3,
    };
    let (factor, a) = pier.factor(1.0, n(i, "height_m")?);
    Ok([
        ("ivey_force_kn".to_owned(), factor / 1e3),
        ("rotation_depth_m".to_owned(), a),
    ]
    .into())
}

fn block(i: &Inputs) -> Result<Outputs, String> {
    let (width, depth) = (n(i, "width_m")?, n(i, "depth_m")?);
    let modulus = n(i, "side_modulus_mn_m3")? * 1e6;
    let tan = n(i, "rotation")?;
    let formula = sulzberger::Block {
        along: width,
        across: width,
        depth,
        side_modulus: modulus,
        base_modulus: 0.0,
        vertical: 0.0,
    };
    let body = Body {
        depth,
        push_width: [width; 2],
        sides: vec![Side {
            from: 0.0,
            to: depth,
            growth: modulus / depth,
        }],
        base: Vec::new(),
        base_modulus: 0.0,
    };
    let unit = Load {
        moment: [0.0, 1.0],
        ..Load::default()
    };
    Ok([
        ("formula_nm".to_owned(), formula.moment(tan)),
        ("springs_nm".to_owned(), body.factor_at(&unit, tan)?),
    ]
    .into())
}

#[test]
fn published_examples_and_measured_tests() {
    let mut registry = Registry::new();
    for (id, run) in [
        ("foundation.clay", clay as Run),
        ("foundation.sand", sand),
        ("foundation.ivey", ivey_pier),
        ("foundation.sulzberger", block),
    ] {
        registry.register(Box::new(Method(id, run)));
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks");
    let report = Report::run(&registry, load_cases(&folder).unwrap());
    println!("{}", report.to_markdown());
    assert!(report.passed() >= 16);
    assert!(report.all_passed(), "{}", report.to_markdown());
}
