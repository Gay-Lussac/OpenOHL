// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The validation cases of `benchmarks/`: published worked examples and
//! measured load tests.

use std::path::Path;

use ohl_foundation_calc::beam::{Beam, Head, Stretch, Yielding};
use ohl_foundation_calc::bearing::{Ground, effective};
use ohl_foundation_calc::broms::{Clay, LEFT_OUT, Sand, clay_carries, sand_carries};
use ohl_foundation_calc::ivey::{self, Strength};
use ohl_foundation_calc::movement::HalfSpace;
use ohl_foundation_calc::springs::{Body, Load, Side};
use ohl_foundation_calc::uplift::{Part, at_rest, side_friction};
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

/// A footing pulled up in one layer without water: the pad's area and
/// perimeter, its depth, the concrete's weight and volume.
fn pulled_up(i: &Inputs) -> Result<Outputs, String> {
    let (area, depth) = (n(i, "area_m2")?, n(i, "depth_m")?);
    let (weight, phi) = (
        n(i, "weight_kn_m3")? * 1e3,
        n(i, "friction_deg")?.to_radians(),
    );
    let sides = Part {
        from: 0.0,
        to: depth,
        friction: [0.0, at_rest(phi) * weight * depth],
    };
    let force = n(i, "concrete_kn")? * 1e3
        + (area * depth - n(i, "concrete_m3")?) * weight
        + side_friction(n(i, "perimeter_m")?, &[sides]);
    Ok([("uplift_kn".to_owned(), force / 1e3)].into())
}

/// A stiff rectangle on an elastic body given by its shear modulus or by
/// E / (1 − ν²): its stiffness, and how far a load settles it.
fn half_space(i: &Inputs) -> Result<Outputs, String> {
    let nu = n(i, "poisson")?;
    let sides = [n(i, "side_x_m")?, n(i, "side_y_m")?];
    let of = |shear: f64| HalfSpace::new(2.0 * (1.0 - nu) / (1.0 - 2.0 * nu) * shear * 1e6, nu);
    if let Ok(plane) = n(i, "plane_mpa") {
        let ground = of(plane * (1.0 - nu) / 2.0);
        let settles = n(i, "down_kn")? * 1e3 / ground.upright(sides);
        return Ok([("settles_mm".to_owned(), settles * 1e3)].into());
    }
    let upright = of(n(i, "shear_upright_mpa")?).upright(sides);
    let [x, _] = of(n(i, "shear_x_mpa")?).turning(sides);
    let [_, y] = of(n(i, "shear_y_mpa")?).turning(sides);
    Ok([
        ("upright_kn_m".to_owned(), upright / 1e3),
        ("tips_x_knm".to_owned(), x / 1e3),
        ("tips_y_knm".to_owned(), y / 1e3),
    ]
    .into())
}

/// A base on sand pressed off its centre and along it: the effective sides,
/// the pressure on them, sliding, and what it carries over what it does
/// without either (`tan_inclination`: of the load).
fn bearing(i: &Inputs) -> Result<Outputs, String> {
    let ground = Ground {
        weight: n(i, "weight_kn_m3")? * 1e3,
        stress: n(i, "stress_kpa")? * 1e3,
        cohesion: 0.0,
        friction_angle: n(i, "friction_deg")?.to_radians(),
        slope: 0.0,
    };
    let sides = [n(i, "side_x_m")?, n(i, "side_y_m")?];
    let off = [n(i, "off_x_m")?, n(i, "off_y_m")?];
    let down = n(i, "down_kn")? * 1e3;
    let push = down * n(i, "tan_inclination")?;
    let of = effective(sides, off);
    let area = of[0] * of[1];
    let least = ground.carries_pushed(sides, off, [push, 0.0], down);
    Ok([
        ("effective_x_m".to_owned(), of[0]),
        ("effective_y_m".to_owned(), of[1]),
        ("pressure_kpa".to_owned(), down / area / 1e3),
        (
            "reduction".to_owned(),
            least / ground.carries(sides, [0.0; 2]),
        ),
        (
            "sliding".to_owned(),
            ground.carries_along(down + n(i, "weight_kn")? * 1e3, area) / push,
        ),
    ]
    .into())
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
    let up = n(i, "height_m")?;
    let ground = Beam {
        stretches: vec![Stretch {
            from: 0.0,
            to: s.depth,
            bending: [1.0; 2],
            springs: [1.0; 2],
            limits: Some([
                0.0,
                sand_carries(s.friction_angle, s.weight * s.depth, s.width),
            ]),
        }],
        down: 0.0,
    };
    let whole = |force, moment| ground.holds(Head { force, moment });
    Ok([
        (
            "broms_force_kn".to_owned(),
            force(up, |h, m| s.factor(h, m)),
        ),
        ("equilibrium_force_kn".to_owned(), force(up, whole)),
    ]
    .into())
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
            constant: 0.0,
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

/// A pole that bends, of one stiffness on springs `constant + growth z` per
/// metre of depth; the toe free. `head_upright`: kept from leaning at its
/// head (half of an endless beam under twice the force).
fn beam(i: &Inputs) -> Result<Outputs, String> {
    let or_zero = |key: &str| {
        if i.contains_key(key) {
            n(i, key)
        } else {
            Ok(0.0)
        }
    };
    let depth = n(i, "depth_m")?;
    let spring = [0.0, depth].map(|z| {
        Ok::<f64, String>((or_zero("springs_kn_m2")? + or_zero("growth_kn_m3")? * z) * 1e3)
    });
    let [top, toe] = spring;
    let solved = Beam {
        stretches: vec![Stretch {
            from: 0.0,
            to: depth,
            bending: [n(i, "bending_knm2")? * 1e3; 2],
            springs: [top?, toe?],
            limits: None,
        }],
        down: or_zero("down_kn")? * 1e3,
    }
    .solve()
    .map_err(|e| e.to_string())?;
    let force = or_zero("force_kn")? * 1e3;
    let mut moment = or_zero("moment_knm")? * 1e3 + force * or_zero("height_m")?;
    if i.contains_key("head_upright") {
        let k = solved.stiffness();
        moment = force * k.force_per_lean / k.force_per_shift;
    }
    let head = Head { force, moment };
    let at = solved.at(0.0, head);
    let (z, most) = solved.largest(|z| solved.at(z, head).moment.abs());
    let mut out: Outputs = [
        ("shift_mm".to_owned(), at.shift * 1e3),
        ("lean_mrad".to_owned(), at.lean * 1e3),
        ("largest_moment_knm".to_owned(), most / 1e3),
        ("its_depth_m".to_owned(), z),
    ]
    .into();
    // The failure method's moment in sand beside it.
    if i.contains_key("friction_deg") {
        let s = Sand {
            width: n(i, "width_m")?,
            depth,
            weight: n(i, "weight_kn_m3")? * 1e3,
            friction_angle: n(i, "friction_deg")?.to_radians(),
        };
        let m = s.largest_moment(force, moment).1;
        out.insert("broms_moment_knm".to_owned(), m / 1e3);
    }
    Ok(out)
}

/// A pole in ground that yields at Broms' pressures, sand (`friction_deg`,
/// `weight_kn_m3`) or clay (`strength_kpa`), the force `height_m` above the
/// surface: shift there and at the surface, largest moment, and how many
/// times the load the ground holds.
fn yielding(i: &Inputs) -> Result<Outputs, String> {
    let or_zero = |key: &str| {
        if i.contains_key(key) {
            n(i, key)
        } else {
            Ok(0.0)
        }
    };
    let (width, depth, up) = (n(i, "width_m")?, n(i, "depth_m")?, or_zero("height_m")?);
    let (constant, growth) = (
        or_zero("springs_kn_m2")? * 1e3,
        or_zero("growth_kn_m3")? * 1e3,
    );
    let sand = i.contains_key("friction_deg");
    let carried = |mid: f64, z: f64| -> Result<f64, String> {
        Ok(if sand {
            sand_carries(
                n(i, "friction_deg")?.to_radians(),
                n(i, "weight_kn_m3")? * 1e3 * z,
                width,
            )
        } else {
            clay_carries(n(i, "strength_kpa")? * 1e3, mid, width)
        })
    };
    let bending = [n(i, "bending_knm2")? * 1e3; 2];
    let mut stretches = Vec::new();
    if up > 0.0 {
        stretches.push(Stretch {
            from: 0.0,
            to: up,
            bending,
            springs: [0.0; 2],
            limits: Some([0.0; 2]),
        });
    }
    let cuts = [0.0, LEFT_OUT * width, depth];
    for w in cuts.windows(2) {
        let mid = 0.5 * (w[0] + w[1]);
        stretches.push(Stretch {
            from: up + w[0],
            to: up + w[1],
            bending,
            springs: [w[0], w[1]].map(|z| constant + growth * z),
            limits: Some([carried(mid, w[0])?, carried(mid, w[1])?]),
        });
    }
    let beam = Beam {
        stretches,
        down: 0.0,
    };
    let head = Head {
        force: n(i, "force_kn")? * 1e3,
        moment: 0.0,
    };
    let none = Head {
        force: 0.0,
        moment: 0.0,
    };
    let mut out: Outputs = [("holds_times".to_owned(), beam.holds(head))].into();
    if let Ok(s) = beam.solve_yielding([head, none]) {
        out.insert("shift_at_force_mm".to_owned(), s.at(0.0, head).shift * 1e3);
        out.insert("shift_mm".to_owned(), s.at(up, head).shift * 1e3);
        let most = s.largest(|z| s.at(z, head).moment.abs()).1;
        out.insert("largest_moment_knm".to_owned(), most / 1e3);
    }
    Ok(out)
}

/// A pushed pile in two layers of sand, its head `buried_m` below the
/// surface, turning freely or (`head_upright`) not at all; what the ground
/// above the head weighs counts for the most the ground carries only with
/// `weighs_above`.
fn pile_head(i: &Inputs) -> Result<Outputs, String> {
    let (depth, buried, ends) = (
        n(i, "depth_m")?,
        n(i, "buried_m")?,
        n(i, "first_layer_to_m")?,
    );
    let width = n(i, "width_m")?;
    let weights = [n(i, "weight_kn_m3")? * 1e3, n(i, "weight_2_kn_m3")? * 1e3];
    let above = if i.contains_key("weighs_above") {
        weights[0] * buried
    } else {
        0.0
    };
    let stress = |z: f64| above + weights[0] * z.min(ends) + weights[1] * (z - ends).max(0.0);
    let layer = |from: f64, to: f64, growth: &str, angle: &str| {
        let (growth, angle) = (n(i, growth)? * 1e3, n(i, angle)?.to_radians());
        Ok::<_, String>(Stretch {
            from,
            to,
            bending: [n(i, "bending_knm2")? * 1e3; 2],
            springs: [from, to].map(|z| growth * (z + buried)),
            limits: Some([from, to].map(|z| sand_carries(angle, stress(z), width))),
        })
    };
    let beam = Beam {
        stretches: vec![
            layer(0.0, ends, "growth_kn_m3", "friction_deg")?,
            layer(ends, depth, "growth_2_kn_m3", "friction_2_deg")?,
        ],
        down: n(i, "down_kn")? * 1e3,
    };
    let force = n(i, "force_kn")? * 1e3;
    let none = Head {
        force: 0.0,
        moment: 0.0,
    };
    let mut pole = Yielding::new(&beam, depth);
    let (head, solved) = loop {
        let k = pole.answer().map_err(|e| e.to_string())?;
        let moment = if i.contains_key("head_upright") {
            force * k.force_per_lean / k.force_per_shift
        } else {
            0.0
        };
        let head = Head { force, moment };
        if pole.soften([head, none]) < 1e-6 * force {
            break (head, pole.solved([head, none]).map_err(|e| e.to_string())?);
        }
    };
    let most = solved.largest(|z| solved.at(z, head).moment.abs()).1;
    Ok([
        ("shift_mm".to_owned(), solved.at(0.0, head).shift * 1e3),
        ("largest_moment_knm".to_owned(), most / 1e3),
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
        ("foundation.beam", beam),
        ("foundation.yielding", yielding),
        ("foundation.pile_head", pile_head),
        ("foundation.uplift", pulled_up),
        ("foundation.bearing", bearing),
        ("foundation.half_space", half_space),
    ] {
        registry.register(Box::new(Method(id, run)));
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks");
    let report = Report::run(&registry, load_cases(&folder).unwrap());
    println!("{}", report.to_markdown());
    assert!(report.passed() >= 76);
    assert!(report.all_passed(), "{}", report.to_markdown());
}
