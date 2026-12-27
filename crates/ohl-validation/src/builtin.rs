// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Calculations shipped with OpenOHL, exposed to the validation runner.

use nalgebra::Vector3;
use ohl_core::units::{
    Angle, Area, Density, Force, ForcePerLength, Length, MassPerLength, Quantity, Stress,
    Temperature,
};
use ohl_sagtension::LoadedSpan;
use ohl_sagtension::catenary::{SpanGeometry, default_solver_budget, tension_for_sag};
use ohl_sagtension::criteria::default_criteria_budget;
use ohl_sagtension::loaded::default_loaded_budget;
use ohl_sagtension::{
    Catenary, ElasticCable, InstalledSpan, LoadState, TensionCriterion, TensionLimit,
    TensionSection, governing_tension, ruling_span,
};
use ohl_weather::WeatherCase;
use ohl_wirefe::catenary_element::default_element_budget;
use ohl_wirefe::{CableElement, CableProperties, Model, Node, default_fe_budget};
use ohl_wireloads::VerticalLoads;

use crate::{Calculation, Inputs, Outputs, Registry};

pub(crate) fn register(registry: &mut Registry) {
    registry.register(Box::new(UnitsConvert));
    registry.register(Box::new(CatenarySpan));
    registry.register(Box::new(CatenaryTensionForSag));
    registry.register(Box::new(ChangeOfState));
    registry.register(Box::new(GoverningTension));
    registry.register(Box::new(WeatherWireLoad));
    registry.register(Box::new(CrsTransform));
    registry.register(Box::new(Section));
    registry.register(Box::new(LoadedShape));
    registry.register(Box::new(LoadedChangeOfState));
    registry.register(Box::new(WireFeSpan));
    registry.register(Box::new(WireFePointLoad));
    registry.register(Box::new(Nonlinear));
    registry.register(Box::new(NonlinearCriteria));
    registry.register(Box::new(Sagging));
    registry.register(Box::new(Riser));
    registry.register(Box::new(ThermalSteady));
    registry.register(Box::new(SpottingLevel));
    registry.register(Box::new(StructureFe));
    registry.register(Box::new(StructureFePoint));
    registry.register(Box::new(StructurePole));
    registry.register(Box::new(StructureMemberWind));
    registry.register(Box::new(StructureWindRule));
    registry.register(Box::new(StructureEquipment));
    registry.register(Box::new(SectionProperties));
    registry.register(Box::new(GallopingEllipses));
    registry.register(Box::new(GallopingSpan));
    registry.register(Box::new(CatenaryFit));
    registry.register(Box::new(ClearanceSurface));
    registry.register(Box::new(FallIn));
    registry.register(Box::new(SwingArcCase));
    registry.register(Box::new(SwingArcClearance));
    registry.register(Box::new(JumperBand));
    registry.register(Box::new(SafetyVolumeCase));
    registry.register(Box::new(SpanCasesSection));
    registry.register(Box::new(BrokenWireSection));
    registry.register(Box::new(SpanRulesLoads));
    registry.register(Box::new(LocalWindSpan));
    registry.register(Box::new(FlexibleSupport));
}

/// The swing band's margin of a case: its `band_margin` (a length, since
/// 2026-10-21), else the default [`ohl_clearance::positions::BAND_MARGIN`].
fn band_margin_input(inputs: &Inputs) -> Result<f64, String> {
    if inputs.contains_key("band_margin") {
        quantity_input::<Length>(inputs, "band_margin").map(|l| l.si())
    } else {
        Ok(ohl_clearance::positions::BAND_MARGIN)
    }
}

/// The jumpers' swing band margin of a case: its `jumper_band_margin` (a
/// length, since 2026-10-21), else the default
/// [`ohl_clearance::positions::JUMPER_BAND_MARGIN`] (0 m).
fn jumper_band_margin_input(inputs: &Inputs) -> Result<f64, String> {
    if inputs.contains_key("jumper_band_margin") {
        quantity_input::<Length>(inputs, "jumper_band_margin").map(|l| l.si())
    } else {
        Ok(ohl_clearance::positions::JUMPER_BAND_MARGIN)
    }
}

fn float_input(inputs: &Inputs, name: &str) -> Result<f64, String> {
    let value = inputs
        .get(name)
        .ok_or_else(|| format!("missing input \"{name}\""))?;
    value
        .as_float()
        .or_else(|| value.as_integer().map(|i| i as f64))
        .ok_or_else(|| format!("input \"{name}\" must be a number"))
}

/// Reads an input given as text with a unit, e.g. `span = "300 m"`.
fn quantity_input<Q: Quantity>(inputs: &Inputs, name: &str) -> Result<Q, String> {
    string_input(inputs, name)?
        .parse()
        .map_err(|e| format!("input \"{name}\": {e}"))
}

fn outputs<const N: usize>(values: [(&str, f64); N]) -> Outputs {
    values.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

fn string_input<'a>(inputs: &'a Inputs, name: &str) -> Result<&'a str, String> {
    inputs
        .get(name)
        .ok_or_else(|| format!("missing input \"{name}\""))?
        .as_str()
        .ok_or_else(|| format!("input \"{name}\" must be a string"))
}

/// `units.convert`: converts `value` (text with unit) of kind `quantity` to unit `to`.
struct UnitsConvert;

impl Calculation for UnitsConvert {
    fn id(&self) -> &'static str {
        "units.convert"
    }

    fn description(&self) -> &'static str {
        "Unit conversion of a quantity (inputs: quantity, value, to; output: value)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let converted = ohl_core::units::convert(
            string_input(inputs, "quantity")?,
            string_input(inputs, "value")?,
            string_input(inputs, "to")?,
        )
        .map_err(|e| e.to_string())?;
        Ok(Outputs::from([("value".to_owned(), converted)]))
    }
}

/// `catenary.span`: exact catenary of one span.
struct CatenarySpan;

impl Calculation for CatenarySpan {
    fn id(&self) -> &'static str {
        "catenary.span"
    }

    fn description(&self) -> &'static str {
        "Catenary of one span (inputs: span, rise, horizontal_tension, weight)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let geometry = SpanGeometry::inclined(
            quantity_input::<Length>(inputs, "span")?,
            quantity_input::<Length>(inputs, "rise")?,
        );
        let solution = Catenary::new(
            quantity_input::<Force>(inputs, "horizontal_tension")?,
            quantity_input::<ForcePerLength>(inputs, "weight")?,
        )
        .and_then(|c| c.solve(geometry))
        .map_err(|e| e.to_string())?;
        Ok(outputs([
            ("sag_m", solution.sag().meters()),
            ("midspan_sag_m", solution.midspan_sag().meters()),
            ("length_m", solution.length().meters()),
            ("tension_left_n", solution.tension_left().newtons()),
            ("tension_right_n", solution.tension_right().newtons()),
            ("low_point_x_m", solution.low_point_x().meters()),
        ]))
    }
}

/// `catenary.tension_for_sag`: horizontal tension giving a maximum sag.
struct CatenaryTensionForSag;

impl Calculation for CatenaryTensionForSag {
    fn id(&self) -> &'static str {
        "catenary.tension_for_sag"
    }

    fn description(&self) -> &'static str {
        "Horizontal tension for a given sag (inputs: span, rise, weight, sag)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let geometry = SpanGeometry::inclined(
            quantity_input::<Length>(inputs, "span")?,
            quantity_input::<Length>(inputs, "rise")?,
        );
        let catenary = tension_for_sag(
            geometry,
            quantity_input::<ForcePerLength>(inputs, "weight")?,
            quantity_input::<Length>(inputs, "sag")?,
            &default_solver_budget(),
        )
        .map_err(|e| e.to_string())?;
        Ok(outputs([(
            "horizontal_tension_n",
            catenary.horizontal_tension.newtons(),
        )]))
    }
}

/// A cable state from `inputs`: the resultant per metre `load_key`, the
/// temperature `temperature_key`, the cable's own weight `weight` (part of
/// the load, conserved by the change of state) and the wind: optional input
/// `load_key` with "load" replaced by "wind" (the horizontal part, default
/// 0). The rest of the vertical load is ice.
fn load_state(
    inputs: &Inputs,
    load_key: &str,
    temperature_key: &str,
    weight: ForcePerLength,
) -> Result<LoadState, String> {
    let wind_key = load_key.replace("load", "wind");
    let wind = if inputs.contains_key(&wind_key) {
        quantity_input::<ForcePerLength>(inputs, &wind_key)?
    } else {
        ForcePerLength::ZERO
    };
    Ok(LoadState {
        load: quantity_input::<ForcePerLength>(inputs, load_key)?,
        weight,
        wind,
        temperature: quantity_input::<Temperature>(inputs, temperature_key)?,
    })
}

/// The cable's own weight per metre: input `weight`, or else the load of
/// `default_key` (the known state, bare).
fn own_weight(inputs: &Inputs, default_key: &str) -> Result<ForcePerLength, String> {
    quantity_input::<ForcePerLength>(inputs, "weight")
        .or_else(|_| quantity_input::<ForcePerLength>(inputs, default_key))
}

/// With optional input `weight_temperature` (the data sheet's reference
/// temperature of the own weight): `state` with its own weight taken per
/// metre of unstressed cable at `known` instead,
/// \\( w\\, e^{-\alpha (t_{known} - t_w)} \\) (decision
/// 2026-10-21), the load's own weight part with it (ice and wind as
/// given). Without it the weight is the known state's, as given.
fn weight_at_known(
    inputs: &Inputs,
    state: LoadState,
    alpha: f64,
    known: Temperature,
) -> Result<LoadState, String> {
    if !inputs.contains_key("weight_temperature") {
        return Ok(state);
    }
    let reference = quantity_input::<Temperature>(inputs, "weight_temperature")?;
    let (q, w, h) = (state.load.si(), state.weight.si(), state.wind.si());
    let at = w * (-alpha * (known - reference).kelvin()).exp();
    let vertical = (q - h).max(0.0).sqrt() * (q + h).sqrt() - w + at;
    Ok(LoadState {
        load: ForcePerLength::from_si(vertical.hypot(h)),
        weight: ForcePerLength::from_si(at),
        ..state
    })
}

/// `sagtension.change_of_state`: single span, linear elastic + thermal.
struct ChangeOfState;

impl Calculation for ChangeOfState {
    fn id(&self) -> &'static str {
        "sagtension.change_of_state"
    }

    fn description(&self) -> &'static str {
        "Single-span change of state (inputs: span, rise, axial_stiffness, thermal_expansion, \
         known_tension, known_load, known_temperature, load, temperature; optional weight, \
         wind, known_wind, weight_temperature)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let geometry = SpanGeometry::inclined(
            quantity_input::<Length>(inputs, "span")?,
            quantity_input::<Length>(inputs, "rise")?,
        );
        let cable = ElasticCable {
            axial_stiffness: quantity_input::<Force>(inputs, "axial_stiffness")?,
            thermal_expansion: float_input(inputs, "thermal_expansion")?,
        };
        let weight = own_weight(inputs, "known_load")?;
        let known = load_state(inputs, "known_load", "known_temperature", weight)?;
        let state = load_state(inputs, "load", "temperature", weight)?;
        let (alpha, t) = (cable.thermal_expansion, known.temperature);
        let known = weight_at_known(inputs, known, alpha, t)?;
        let state = weight_at_known(inputs, state, alpha, t)?;
        let solution = InstalledSpan::from_known_state(
            geometry,
            cable,
            known,
            quantity_input::<Force>(inputs, "known_tension")?,
        )
        .and_then(|span| span.solve(state, &default_solver_budget()))
        .map_err(|e| e.to_string())?;
        Ok(outputs([
            (
                "horizontal_tension_n",
                solution.catenary.horizontal_tension.newtons(),
            ),
            ("sag_m", solution.sag().meters()),
            ("length_m", solution.length().meters()),
            ("tension_left_n", solution.tension_left().newtons()),
            ("tension_right_n", solution.tension_right().newtons()),
        ]))
    }
}

/// `sagtension.governing_tension`: stringing tension from tension criteria.
struct GoverningTension;

fn criterion_input(table: &Inputs, weight: ForcePerLength) -> Result<TensionCriterion, String> {
    let label = string_input(table, "label")?.to_owned();
    let state = load_state(table, "load", "temperature", weight)?;
    let limit = match string_input(table, "limit")? {
        "support_ratio" => TensionLimit::SupportTensionRatio(float_input(table, "value")?),
        "horizontal_ratio" => TensionLimit::HorizontalTensionRatio(float_input(table, "value")?),
        "horizontal" => TensionLimit::HorizontalTension(quantity_input::<Force>(table, "value")?),
        "catenary_constant" => {
            TensionLimit::CatenaryConstant(quantity_input::<Length>(table, "value")?)
        }
        other => return Err(format!("unknown limit \"{other}\"")),
    };
    Ok(TensionCriterion {
        label,
        state,
        limit,
    })
}

impl Calculation for GoverningTension {
    fn id(&self) -> &'static str {
        "sagtension.governing_tension"
    }

    fn description(&self) -> &'static str {
        "Governing stringing tension (inputs: span, rise, axial_stiffness, thermal_expansion, \
         rated_tensile_strength, reference_load, reference_temperature, criteria[])"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let geometry = SpanGeometry::inclined(
            quantity_input::<Length>(inputs, "span")?,
            quantity_input::<Length>(inputs, "rise")?,
        );
        let cable = ElasticCable {
            axial_stiffness: quantity_input::<Force>(inputs, "axial_stiffness")?,
            thermal_expansion: float_input(inputs, "thermal_expansion")?,
        };
        let weight = own_weight(inputs, "reference_load")?;
        let reference = load_state(inputs, "reference_load", "reference_temperature", weight)?;
        let criteria = inputs
            .get("criteria")
            .and_then(|v| v.as_array())
            .ok_or("input \"criteria\" must be an array of tables")?
            .iter()
            .map(|v| {
                v.as_table()
                    .ok_or("each criterion must be a table".to_owned())
                    .and_then(|t| criterion_input(t, weight))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let result = governing_tension(
            &[geometry],
            cable,
            quantity_input::<Force>(inputs, "rated_tensile_strength")?,
            reference,
            &criteria,
            &default_criteria_budget(),
        )
        .map_err(|e| e.to_string())?;
        let mut out = outputs([
            ("reference_tension_n", result.reference_tension.newtons()),
            ("governing_index", result.governing as f64),
        ]);
        for (i, c) in result.criteria.iter().enumerate() {
            out.insert(format!("utilisation_{i}"), c.utilisation);
        }
        Ok(out)
    }
}

/// `crs.transform`: a point from one coordinate system to another.
struct CrsTransform;

impl Calculation for CrsTransform {
    fn id(&self) -> &'static str {
        "crs.transform"
    }

    fn description(&self) -> &'static str {
        "Coordinate transformation (inputs: from, to — EPSG:<code> or proj4; x, y; geographic \
         in degrees, longitude first); outputs x, y"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let from = ohl_crs::Crs::parse(string_input(inputs, "from")?)?;
        let to = ohl_crs::Crs::parse(string_input(inputs, "to")?)?;
        let t = ohl_crs::Transformation::new(&from, &to, ohl_crs::Heights::Keep);
        let p = t.point([float_input(inputs, "x")?, float_input(inputs, "y")?, 0.0])?;
        Ok(outputs([("x", p[0]), ("y", p[1])]))
    }
}

/// `weather.wire_load`: ice and wind loads on a wire.
struct WeatherWireLoad;

impl Calculation for WeatherWireLoad {
    fn id(&self) -> &'static str {
        "weather.wire_load"
    }

    fn description(&self) -> &'static str {
        "Ice and wind load on a wire (inputs: diameter, weight, temperature, ice_thickness \
         or ice_load, ice_density (optional: glaze ice), wind_pressure); outputs the loads \
         and iced_diameter_mm"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let optional = |k: &str| inputs.contains_key(k);
        let case = WeatherCase {
            ice_thickness: if optional("ice_thickness") {
                quantity_input::<Length>(inputs, "ice_thickness")?
            } else {
                Length::ZERO
            },
            ice_load: optional("ice_load")
                .then(|| quantity_input::<ForcePerLength>(inputs, "ice_load"))
                .transpose()?,
            ice_density: optional("ice_density")
                .then(|| quantity_input::<Density>(inputs, "ice_density"))
                .transpose()?,
            wind_pressure: quantity_input::<Stress>(inputs, "wind_pressure")?,
            ..WeatherCase::still(
                "validation",
                quantity_input::<Temperature>(inputs, "temperature")?,
            )
        };
        case.validate()?;
        let weight = quantity_input::<MassPerLength>(inputs, "weight")?.weight();
        let diameter = quantity_input::<Length>(inputs, "diameter")?;
        let load = case.wire_load(diameter, weight);
        Ok(outputs([
            ("vertical_n_per_m", load.vertical.newtons_per_meter()),
            ("horizontal_n_per_m", load.horizontal.newtons_per_meter()),
            ("resultant_n_per_m", load.resultant().newtons_per_meter()),
            ("swing_angle_deg", load.swing_angle().degrees()),
            (
                "iced_diameter_mm",
                case.iced_diameter(diameter).millimeters(),
            ),
        ]))
    }
}

/// `sagtension.section`: tension section, exact equal horizontal tension.
struct Section;

impl Calculation for Section {
    fn id(&self) -> &'static str {
        "sagtension.section"
    }

    fn description(&self) -> &'static str {
        "Tension section (inputs: spans[{span, rise}], axial_stiffness, thermal_expansion, \
         known_tension, known_load, known_temperature, load, temperature)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let spans = inputs
            .get("spans")
            .and_then(|v| v.as_array())
            .ok_or("input \"spans\" must be an array of tables")?
            .iter()
            .map(|v| {
                let t = v.as_table().ok_or("each span must be a table")?;
                Ok(SpanGeometry::inclined(
                    quantity_input::<Length>(t, "span")?,
                    quantity_input::<Length>(t, "rise")?,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let cable = ElasticCable {
            axial_stiffness: quantity_input::<Force>(inputs, "axial_stiffness")?,
            thermal_expansion: float_input(inputs, "thermal_expansion")?,
        };
        let weight = own_weight(inputs, "known_load")?;
        let known = load_state(inputs, "known_load", "known_temperature", weight)?;
        let state = load_state(inputs, "load", "temperature", weight)?;
        let rs = ruling_span(&spans).map_err(|e| e.to_string())?;
        let solution = TensionSection::from_known_state(
            spans,
            cable,
            known,
            quantity_input::<Force>(inputs, "known_tension")?,
        )
        .and_then(|section| section.solve(state, &default_solver_budget()))
        .map_err(|e| e.to_string())?;
        Ok(outputs([
            (
                "horizontal_tension_n",
                solution.horizontal_tension.newtons(),
            ),
            ("ruling_span_m", rs.meters()),
        ]))
    }
}

fn table_array<'a>(inputs: &'a Inputs, name: &str) -> Result<Vec<&'a Inputs>, String> {
    inputs
        .get(name)
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("input \"{name}\" must be an array of tables"))?
        .iter()
        .map(|v| {
            v.as_table()
                .ok_or_else(|| format!("each entry of \"{name}\" must be a table"))
        })
        .collect()
}

fn loaded_span_input(inputs: &Inputs) -> Result<LoadedSpan, String> {
    let point = table_array(inputs, "points")?
        .into_iter()
        .map(|t| {
            Ok((
                quantity_input::<Length>(t, "x")?,
                quantity_input::<Force>(t, "load")?,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let distributed = table_array(inputs, "distributed")?
        .into_iter()
        .map(|t| {
            Ok((
                quantity_input::<Length>(t, "from")?,
                quantity_input::<Length>(t, "to")?,
                quantity_input::<ForcePerLength>(t, "load")?,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(LoadedSpan {
        geometry: SpanGeometry::inclined(
            quantity_input::<Length>(inputs, "span")?,
            quantity_input::<Length>(inputs, "rise")?,
        ),
        base_load: quantity_input::<ForcePerLength>(inputs, "base_load")?,
        weight: own_weight(inputs, "base_load")?,
        loads: VerticalLoads { point, distributed },
    })
}

/// `sagtension.loaded_span`: shape of a span with point/distributed loads.
struct LoadedShape;

impl Calculation for LoadedShape {
    fn id(&self) -> &'static str {
        "sagtension.loaded_span"
    }

    fn description(&self) -> &'static str {
        "Span with vertical point/distributed loads at a given H (inputs: span, rise, \
         horizontal_tension, base_load, points[{x, load}], distributed[{from, to, load}])"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let span = loaded_span_input(inputs)?;
        let solution = span
            .shape(
                quantity_input::<Force>(inputs, "horizontal_tension")?,
                &default_solver_budget(),
            )
            .map_err(|e| e.to_string())?;
        Ok(outputs([
            ("length_m", solution.length().meters()),
            ("sag_m", solution.max_sag().1.meters()),
            ("tension_left_n", solution.tension_left().newtons()),
            ("tension_right_n", solution.tension_right().newtons()),
        ]))
    }
}

/// `sagtension.loaded_change_of_state`: strung bare, solved with loads.
struct LoadedChangeOfState;

impl Calculation for LoadedChangeOfState {
    fn id(&self) -> &'static str {
        "sagtension.loaded_change_of_state"
    }

    fn description(&self) -> &'static str {
        "Cable strung bare (known_tension, known_temperature), solved with loads at temperature"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let loaded = loaded_span_input(inputs)?;
        let cable = ElasticCable {
            axial_stiffness: quantity_input::<Force>(inputs, "axial_stiffness")?,
            thermal_expansion: float_input(inputs, "thermal_expansion")?,
        };
        let inner = default_solver_budget();
        let bare = LoadedSpan::unloaded(loaded.geometry, loaded.weight);
        let reference_temperature = quantity_input::<Temperature>(inputs, "known_temperature")?;
        let temperature = quantity_input::<Temperature>(inputs, "temperature")?;
        let solution = bare
            .unstrained_length(
                quantity_input::<Force>(inputs, "known_tension")?,
                cable,
                &inner,
            )
            .and_then(|l0| {
                loaded.solve_state(
                    cable,
                    l0,
                    reference_temperature,
                    temperature,
                    &default_loaded_budget(),
                    &inner,
                )
            })
            .map_err(|e| e.to_string())?;
        Ok(outputs([(
            "horizontal_tension_n",
            solution.horizontal_tension.newtons(),
        )]))
    }
}

fn vector_input<Q: Quantity>(inputs: &Inputs, prefix: &str) -> Result<Vector3<f64>, String> {
    Ok(Vector3::new(
        quantity_input::<Q>(inputs, &format!("{prefix}_x"))?.si(),
        quantity_input::<Q>(inputs, &format!("{prefix}_y"))?.si(),
        quantity_input::<Q>(inputs, &format!("{prefix}_z"))?.si(),
    ))
}

/// `wirefe.span`: one exact elastic catenary element between fixed ends.
struct WireFeSpan;

impl Calculation for WireFeSpan {
    fn id(&self) -> &'static str {
        "wirefe.span"
    }

    fn description(&self) -> &'static str {
        "Elastic catenary element (inputs: unstressed_length, chord_{x,y,z}, axial_stiffness, \
         load_{x,y,z}); also the downward pull vertical_j_n on the far end and the point of half \
         the unstressed length, half_{x,z}_m"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let props = CableProperties {
            unstressed_length: quantity_input::<Length>(inputs, "unstressed_length")?.si(),
            axial_stiffness: quantity_input::<Force>(inputs, "axial_stiffness")?.si(),
            load: vector_input::<ForcePerLength>(inputs, "load")?,
        };
        let chord = vector_input::<Length>(inputs, "chord")?;
        let state = props
            .solve(chord, None, &default_element_budget())
            .map_err(|e| e.to_string())?;
        let half = props.point_at(chord, &state, props.unstressed_length / 2.0);
        Ok(outputs([
            ("horizontal_n", state.horizontal),
            ("tension_i_n", state.tension_i),
            ("tension_j_n", state.tension_j),
            ("vertical_j_n", -state.force_j.z),
            ("half_x_m", half.x),
            ("half_z_m", half.z),
        ]))
    }
}

/// `wirefe.point_load`: a level span split by a free node carrying a load.
struct WireFePointLoad;

impl Calculation for WireFePointLoad {
    fn id(&self) -> &'static str {
        "wirefe.point_load"
    }

    fn description(&self) -> &'static str {
        "Level span with a point load at unstressed arc length load_position (two elements, \
         Newton); bare_{x,z}_m: the point without the load, moved_{x,z}_m: by how much the load \
         moves it"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let span = quantity_input::<Length>(inputs, "span")?.si();
        let l0 = quantity_input::<Length>(inputs, "unstressed_length")?.si();
        let at = quantity_input::<Length>(inputs, "load_position")?.si();
        let p = quantity_input::<Force>(inputs, "point_load")?.si();
        let w = quantity_input::<ForcePerLength>(inputs, "weight")?.si();
        let ea = quantity_input::<Force>(inputs, "axial_stiffness")?.si();
        let props = |length: f64| CableProperties {
            unstressed_length: length,
            axial_stiffness: ea,
            load: Vector3::new(0.0, 0.0, -w),
        };
        let mut load_node = Node::free(Vector3::new(span * at / l0, 0.0, -5.0));
        load_node.load = Vector3::new(0.0, 0.0, -p);
        let model = Model {
            nodes: vec![
                Node::fixed(Vector3::zeros()),
                load_node,
                Node::fixed(Vector3::new(span, 0.0, 0.0)),
            ],
            cables: vec![
                CableElement::new(0, 1, props(at)),
                CableElement::new(1, 2, props(l0 - at)),
            ],
            trusses: vec![],
        };
        let s = model
            .solve(&default_fe_budget())
            .map_err(|e| e.to_string())?;
        // Where the point hangs without the load.
        let mut bare = model;
        bare.nodes[1].load = Vector3::zeros();
        let bare = bare
            .solve(&default_fe_budget())
            .map_err(|e| e.to_string())?;
        let moved = s.positions[1] - bare.positions[1];
        Ok(outputs([
            ("horizontal_n", s.cables[0].horizontal),
            ("tension_i_n", s.cables[0].tension_i),
            ("tension_j_n", s.cables[1].tension_j),
            ("load_point_x_m", s.positions[1].x),
            ("load_point_z_m", s.positions[1].z),
            ("bare_x_m", bare.positions[1].x),
            ("bare_z_m", bare.positions[1].z),
            ("moved_x_m", moved.x),
            ("moved_z_m", moved.z),
        ]))
    }
}

/// `sagtension.sagging`: the sagging outputs of a section of a linear wire.
struct Sagging;

impl Calculation for Sagging {
    fn id(&self) -> &'static str {
        "sagtension.sagging"
    }

    fn description(&self) -> &'static str {
        "Sagging outputs of a tension section, linear wire (inputs: spans [{span, rise}], \
         axial_stiffness, thermal_expansion, known_load (own weight), known_temperature, \
         known_tension, optional temperature (sagging, default the known), waves (default 1), \
         transit = {span (1-based), instrument_x, instrument_z, target_x}, clip_temperature, \
         blocks = sheaves (default: over frictionless sheaves) or equal_h (simplified)); \
         outputs per span i (from 0): h_i_n, sag_i_m, level_sag_i_m, inclined_correction_i_m, \
         sag_per_k_i_m, stopwatch_i_s, dyno_left_i_n, dyno_right_i_n, clip_offset_i_m (at the \
         structure after span i); h_n (equal H; over sheaves the spans' mean weighted by their \
         lengths); transit_angle_deg, transit_tangent_x_m, transit_target_m"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_sagtension::sagging;

        let spans = inputs
            .get("spans")
            .and_then(|v| v.as_array())
            .ok_or("input \"spans\" must be an array of tables")?
            .iter()
            .map(|v| {
                let t = v.as_table().ok_or("each span must be a table")?;
                Ok(SpanGeometry::inclined(
                    quantity_input::<Length>(t, "span")?,
                    quantity_input::<Length>(t, "rise")?,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let cable = ElasticCable {
            axial_stiffness: quantity_input::<Force>(inputs, "axial_stiffness")?,
            thermal_expansion: float_input(inputs, "thermal_expansion")?,
        };
        let weight = quantity_input::<ForcePerLength>(inputs, "known_load")?;
        let known_t = quantity_input::<Temperature>(inputs, "known_temperature")?;
        let section = TensionSection::from_known_state(
            spans.clone(),
            cable,
            LoadState::bare(weight, known_t),
            quantity_input::<Force>(inputs, "known_tension")?,
        )
        .map_err(|e| e.to_string())?;
        let budget = default_solver_budget();
        let sheaves = match inputs.get("blocks").and_then(|v| v.as_str()) {
            None | Some("sheaves") => true,
            Some("equal_h") => false,
            Some(other) => return Err(format!("blocks \"{other}\": sheaves or equal_h")),
        };
        let at = |t: Temperature| {
            let state = LoadState::bare(weight, t);
            if sheaves {
                section.solve_over_sheaves(state, &budget)
            } else {
                section.solve(state, &budget)
            }
            .map_err(|e| e.to_string())
        };
        let sag_t = if inputs.contains_key("temperature") {
            quantity_input::<Temperature>(inputs, "temperature")?
        } else {
            known_t
        };
        let waves = if inputs.contains_key("waves") {
            float_input(inputs, "waves")? as u32
        } else {
            1
        };
        let solved = at(sag_t)?;
        let dt = 0.5;
        let per_k = sagging::temperature_correction(
            &at(Temperature::from_celsius(sag_t.celsius() - dt))?,
            &at(Temperature::from_celsius(sag_t.celsius() + dt))?,
            dt,
        );
        let mut out = outputs([("h_n", solved.horizontal_tension.newtons())]);
        for (i, sp) in solved.spans.iter().enumerate() {
            out.insert(format!("h_{i}_n"), sp.catenary.horizontal_tension.newtons());
            out.insert(format!("sag_{i}_m"), sp.sag().meters());
            out.insert(format!("level_sag_{i}_m"), sagging::level_sag(sp).meters());
            out.insert(
                format!("inclined_correction_{i}_m"),
                sagging::inclined_correction(sp).meters(),
            );
            out.insert(format!("sag_per_k_{i}_m"), per_k[i]);
            out.insert(
                format!("stopwatch_{i}_s"),
                sagging::stopwatch_time(sp, waves),
            );
            out.insert(
                format!("dyno_left_{i}_n"),
                sagging::dynamometer(sp, true).newtons(),
            );
            out.insert(
                format!("dyno_right_{i}_n"),
                sagging::dynamometer(sp, false).newtons(),
            );
        }
        if let Some(t) = inputs.get("transit").and_then(|v| v.as_table()) {
            let k = float_input(t, "span")? as usize;
            let sp = solved
                .spans
                .get(k.wrapping_sub(1))
                .ok_or("transit: no such span")?;
            let sight = sagging::angle_of_sight(
                sp,
                quantity_input::<Length>(t, "instrument_x")?,
                quantity_input::<Length>(t, "instrument_z")?,
                quantity_input::<Length>(t, "target_x")?,
            )
            .map_err(|e| e.to_string())?;
            out.insert("transit_angle_deg".into(), sight.angle.to_degrees());
            out.insert("transit_tangent_x_m".into(), sight.tangent_x.meters());
            out.insert("transit_target_m".into(), sight.target_elevation.meters());
        }
        if inputs.contains_key("clip_temperature") {
            let clip_t = quantity_input::<Temperature>(inputs, "clip_temperature")?;
            let clipped = at(clip_t)?;
            let offsets = sagging::clipping_offsets(
                &section.span_unstressed_lengths(&solved, &LoadState::bare(weight, sag_t)),
                &section.span_unstressed_lengths(&clipped, &LoadState::bare(weight, clip_t)),
            );
            for (i, o) in offsets.iter().enumerate() {
                out.insert(format!("clip_offset_{i}_m"), *o);
            }
        }
        Ok(out)
    }
}

/// `jumper.riser`: a vertical riser (a jumper given by its tension,
/// [`ohl_line::jumper::taut_riser`]): cut for its tension at the top in
/// still air, then in a horizontal wind with that length.
struct Riser;

impl Calculation for Riser {
    fn id(&self) -> &'static str {
        "jumper.riser"
    }

    fn description(&self) -> &'static str {
        "A vertical riser given by its tension (inputs: height, tension at the top, weight per \
         metre, axial_stiffness, wind per metre across it); outputs cut_length_m, top_n, \
         bottom_n (still air), wind_mid_deflection_m (at mid-height), wind_top_n, wind_bottom_n"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let h = quantity_input::<Length>(inputs, "height")?.si();
        let t = quantity_input::<Force>(inputs, "tension")?.si();
        let w = quantity_input::<ForcePerLength>(inputs, "weight")?.si();
        let ea = quantity_input::<Force>(inputs, "axial_stiffness")?.si();
        let q = quantity_input::<ForcePerLength>(inputs, "wind")?.si();
        let (a, b) = ([0.0, 0.0, h], [0.0, 0.0, 0.0]);
        let norm = |f: [f64; 3]| f.iter().map(|x| x * x).sum::<f64>().sqrt();
        let (l, _, still) = ohl_line::jumper::taut_riser(a, b, t, w, ea, [0.0, 0.0, -w])?;
        let (_, points, windy) = ohl_line::jumper::taut_riser(a, b, t, w, ea, [q, 0.0, -w])?;
        // The deflection at mid-height, between the nodes around it.
        let mid = points
            .windows(2)
            .find(|p| p[0][2] >= h / 2.0 && p[1][2] <= h / 2.0)
            .map(|p| {
                let f = (p[0][2] - h / 2.0) / (p[0][2] - p[1][2]);
                p[0][0] + f * (p[1][0] - p[0][0])
            })
            .ok_or("no node pair around mid-height")?;
        Ok(outputs([
            ("cut_length_m", l),
            ("top_n", norm(still[0])),
            ("bottom_n", norm(still[1])),
            ("wind_mid_deflection_m", mid),
            ("wind_top_n", norm(windy[0])),
            ("wind_bottom_n", norm(windy[1])),
        ]))
    }
}

/// `sagtension.nonlinear_criteria`: the stringing tension from tension
/// criteria on the non-linear model, each in a condition.
struct NonlinearCriteria;

impl Calculation for NonlinearCriteria {
    fn id(&self) -> &'static str {
        "sagtension.nonlinear_criteria"
    }

    fn description(&self) -> &'static str {
        "Governing stringing tension on the non-linear model (inputs: cable table, span, \
         known_load, known_temperature (the reference state), creep_*, max_* (the cases of the \
         permanent sets), criteria[] = {label, load, temperature, optional wind, condition \
         (initial, creep, load), limit, value}); outputs reference_tension_n, governing_index, \
         utilisation_i"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_cables::mechanics::Mechanics;
        use ohl_sagtension::criteria::{
            Condition, NonlinearCases, NonlinearCriterion, governing_tension_nonlinear,
        };

        let cable: ohl_cables::Cable = inputs
            .get("cable")
            .ok_or("missing input \"cable\"")?
            .clone()
            .try_into()
            .map_err(|e| format!("input \"cable\": {e}"))?;
        cable.validate().map_err(|e| e.to_string())?;
        let mechanics = Mechanics::from_cable(&cable).map_err(|e| e.to_string())?;
        let weight = own_weight(inputs, "known_load")?;
        let state = |load: &str, temperature: &str| load_state(inputs, load, temperature, weight);
        let cases = NonlinearCases {
            reference: state("known_load", "known_temperature")?,
            creep: state("creep_load", "creep_temperature")?,
            max_load: state("max_load", "max_temperature")?,
        };
        let criteria = inputs
            .get("criteria")
            .and_then(|v| v.as_array())
            .ok_or("input \"criteria\" must be an array of tables")?
            .iter()
            .map(|v| {
                let t = v.as_table().ok_or("each criterion must be a table")?;
                let condition = match string_input(t, "condition")? {
                    "initial" => Condition::Initial,
                    "creep" => Condition::AfterCreep,
                    "load" => Condition::AfterLoad,
                    other => return Err(format!("unknown condition \"{other}\"")),
                };
                Ok(NonlinearCriterion {
                    criterion: criterion_input(t, weight)?,
                    condition,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let result = governing_tension_nonlinear(
            &[SpanGeometry::level(quantity_input::<Length>(
                inputs, "span",
            )?)],
            &mechanics,
            cable.rated_tensile_strength,
            cases,
            &criteria,
            &default_criteria_budget(),
        )
        .map_err(|e| e.to_string())?;
        let mut out = outputs([
            ("reference_tension_n", result.reference_tension.newtons()),
            ("governing_index", result.governing as f64),
        ]);
        for (i, c) in result.criteria.iter().enumerate() {
            out.insert(format!("utilisation_{i}"), c.utilisation);
        }
        Ok(out)
    }
}

/// `sagtension.nonlinear`: initial and final conditions with a non-linear cable.
struct Nonlinear;

impl Calculation for Nonlinear {
    fn id(&self) -> &'static str {
        "sagtension.nonlinear"
    }

    fn description(&self) -> &'static str {
        "Level span with non-linear stress-strain/creep: initial and both final states \
         (inputs: cable table, span, known_*, creep_*, max_*, load, temperature, optional \
         wind / max_wind); outputs h_initial_n, h_final_n and final_cause (the governing final \
         state in this case: 1 after load, 0 after creep), h_final_creep_n, h_final_load_n, \
         the sags, final_cause_global (the longer at the creep tension), \
         load_final_over_initial and beyond_range \
         (the number of warnings: a state beyond the curves' max_strain)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_cables::mechanics::{MaterialState, Mechanics};
        use ohl_sagtension::nonlinear::{
            FinalCause, NonlinearSection, final_states, governing_final,
        };

        let cable: ohl_cables::Cable = inputs
            .get("cable")
            .ok_or("missing input \"cable\"")?
            .clone()
            .try_into()
            .map_err(|e| format!("input \"cable\": {e}"))?;
        cable.validate().map_err(|e| e.to_string())?;
        let mechanics = Mechanics::from_cable(&cable).map_err(|e| e.to_string())?;
        let weight = own_weight(inputs, "known_load")?;
        // The wind of each state: `known_wind`, `creep_wind`, `max_wind`,
        // `wind` (optional).
        let state = |load: &str, temperature: &str| load_state(inputs, load, temperature, weight);
        let budget = default_solver_budget();
        let spans = vec![SpanGeometry::level(quantity_input::<Length>(
            inputs, "span",
        )?)];
        let known = state("known_load", "known_temperature")?;
        let known_tension = quantity_input::<Force>(inputs, "known_tension")?;
        // A gap-type conductor: its outer strands unloaded in the known
        // (stringing) state.
        let section = if cable.is_gap() {
            NonlinearSection::from_known_state_gap(spans, mechanics, known, known_tension)
        } else {
            NonlinearSection::from_known_state(
                spans,
                mechanics,
                known,
                known_tension,
                &MaterialState::Initial,
            )
        }
        .map_err(|e| e.to_string())?;
        let states = final_states(
            &section,
            state("creep_load", "creep_temperature")?,
            state("max_load", "max_temperature")?,
            &budget,
        )
        .map_err(|e| e.to_string())?;
        let target = state("load", "temperature")?;
        let initial = section
            .solve(target, &MaterialState::Initial, &budget)
            .map_err(|e| e.to_string())?;
        let fin = governing_final(&section, &states, target, &budget).map_err(|e| e.to_string())?;
        let mut warnings = section
            .range_warnings(&initial, &target, &MaterialState::Initial)
            .map_err(|e| e.to_string())?
            .len();
        for (solution, cause) in [
            (&fin.after_creep, FinalCause::Creep),
            (&fin.after_load, FinalCause::Load),
        ] {
            warnings += section
                .range_warnings(solution, &target, states.state(cause))
                .map_err(|e| e.to_string())?
                .len();
        }
        let cause = |c: FinalCause| if c == FinalCause::Load { 1.0 } else { 0.0 };
        Ok(outputs([
            ("h_initial_n", initial.horizontal_tension.newtons()),
            ("h_final_n", fin.solution().horizontal_tension.newtons()),
            ("sag_initial_m", initial.spans[0].sag().meters()),
            ("sag_final_m", fin.solution().spans[0].sag().meters()),
            ("final_cause", cause(fin.governing)),
            ("final_cause_global", cause(states.longer)),
            (
                "h_final_creep_n",
                fin.after_creep.horizontal_tension.newtons(),
            ),
            (
                "h_final_load_n",
                fin.after_load.horizontal_tension.newtons(),
            ),
            ("sag_final_creep_m", fin.after_creep.spans[0].sag().meters()),
            ("sag_final_load_m", fin.after_load.spans[0].sag().meters()),
            (
                "load_final_over_initial",
                fin.after_load.horizontal_tension / initial.horizontal_tension,
            ),
            ("beyond_range", warnings as f64),
        ]))
    }
}

/// `thermal.steady`: steady-state thermal rating of a conductor.
struct ThermalSteady;

impl Calculation for ThermalSteady {
    fn id(&self) -> &'static str {
        "thermal.steady"
    }

    fn description(&self) -> &'static str {
        "Steady-state thermal rating (inputs: method, diameter, ac_resistance [{temperature, \
         resistance}], optional kind (cable kind, default acsr: scales a single resistance), \
         emissivity, absorptivity, optional roughness, ambient = one .ohlta case, \
         and max_temperature or current A; outputs: current_a, temperature_c, \
         resistance_ohm_per_m, heat terms W/m, solar_altitude_deg, solar_azimuth_deg)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_thermal::{Conductor, Method};
        let method = Method::parse(string_input(inputs, "method")?)?;
        let ac_resistance: Vec<ohl_cables::ResistanceAt> = inputs
            .get("ac_resistance")
            .ok_or("missing input \"ac_resistance\"")?
            .clone()
            .try_into()
            .map_err(|e| format!("input \"ac_resistance\": {e}"))?;
        let kind: ohl_cables::CableKind = match inputs.get("kind") {
            Some(v) => v
                .clone()
                .try_into()
                .map_err(|e| format!("input \"kind\": {e}"))?,
            None => ohl_cables::CableKind::Acsr,
        };
        let conductor = Conductor {
            diameter: quantity_input::<Length>(inputs, "diameter")?.si(),
            kind,
            electrical: ohl_cables::Electrical {
                ac_resistance,
                emissivity: Some(float_input(inputs, "emissivity")?),
                solar_absorptivity: Some(float_input(inputs, "absorptivity")?),
                ..Default::default()
            },
            heat_capacity: Vec::new(),
            roughness: match inputs.get("roughness") {
                Some(_) => float_input(inputs, "roughness")?,
                None => ohl_thermal::DEFAULT_ROUGHNESS,
            },
            defaults: [
                ohl_thermal::DEFAULT_EMISSIVITY,
                ohl_thermal::DEFAULT_ABSORPTIVITY,
                ohl_thermal::ambient::DEFAULT_ALBEDO,
            ],
        };
        let ambient = inputs
            .get("ambient")
            .and_then(|v| v.as_table())
            .ok_or("input \"ambient\" must be a table (one .ohlta case)")?;
        let mut file = toml::Table::new();
        file.insert(
            "case".into(),
            toml::Value::Array(vec![toml::Value::Table(ambient.clone())]),
        );
        let text = toml::to_string(&file).map_err(|e| e.to_string())?;
        let ambient = ohl_thermal::AmbientCases::parse(&text)?.cases.remove(0);
        let balance = if inputs.contains_key("max_temperature") {
            let t = quantity_input::<Temperature>(inputs, "max_temperature")?.celsius();
            ohl_thermal::ampacity(method, &conductor, &ambient, t)
        } else {
            ohl_thermal::temperature(
                method,
                &conductor,
                &ambient,
                float_input(inputs, "current")?,
                &ohl_thermal::default_steady_budget(),
            )
        }
        .map_err(|e| e.to_string())?;
        let mut out = outputs([
            ("current_a", balance.current),
            ("temperature_c", balance.temperature),
            (
                "resistance_ohm_per_m",
                conductor.resistance(balance.temperature),
            ),
            ("joule_w_per_m", balance.joule),
            ("solar_w_per_m", balance.solar.heat),
            ("convection_w_per_m", balance.convection),
            ("radiation_w_per_m", balance.radiation),
            ("irradiance_w_per_m2", balance.solar.irradiance),
        ]);
        if let Some(sun) = balance.solar.sun {
            out.insert("solar_altitude_deg".into(), sun.altitude);
            out.insert("solar_azimuth_deg".into(), sun.azimuth);
        }
        Ok(out)
    }
}

/// `structures.fe`: a structure model (`.ohlfe` text) under its own loads.
struct StructureFe;

impl Calculation for StructureFe {
    fn id(&self) -> &'static str {
        "structures.fe"
    }

    fn description(&self) -> &'static str {
        "Structure model under its own loads (inputs: model = .ohlfe text, optional \
         sections = .ohlsec text whose profiles the model's members name, optional bolts = \
         .ohlb text (the bolt library a member's default bolt is picked from), optional \
         self_weight factor, optional end_releases and bolt_slip = true: the joint options of \
         the analysis); outputs u_<node>_<dof> (m, rad), n_<member> (N), \
         r_<node>_<dof> (N, N m), usage_<member>, slack_<member> (cables and tension-only \
         members: 1 slack, 0 taut), bowed_<member> (tension-only members: 1 at their own \
         buckling load), iterations, passes (solves of the tension-only members' active-set \
         iterations; 0: none), slip_passes (solves of the bolt slip; 0: none), and with the \
         model's [analysis] climbing_load climbing_<member> (the climbing check's usage, \
         alone: first yield)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        // A section library given (2026-11-24: members of library
        // profiles, e.g. angles whose legs the checks read).
        let library = match inputs.get("sections") {
            Some(_) => ohl_sections::SectionLibrary::parse(string_input(inputs, "sections")?)?,
            None => ohl_sections::SectionLibrary::default(),
        };
        let mut model =
            ohl_structures_fe::Model::parse_with(string_input(inputs, "model")?, &library)?;
        // A bolt library given (2026-11-26: the default bolt of a member
        // without bolts in its data is picked from it).
        if inputs.get("bolts").is_some() {
            model.bolt_library =
                ohl_structures::bolts::BoltLibrary::parse(string_input(inputs, "bolts")?)?;
        }
        // The joint options of the analysis (stage 4.4, 2026-11-23): end
        // releases and bolt slip from the members' bolts.
        let flag = |name: &str| inputs.get(name).and_then(toml::Value::as_bool);
        model.analysis.end_releases = flag("end_releases").unwrap_or(false);
        model.analysis.bolt_slip = flag("bolt_slip").unwrap_or(false);
        ohl_structures_fe::joint_stiffness::apply(&mut model);
        // A plugin's method (a code bundled as a plugin by its old name,
        // `sia263-2013`; 2026-11-18): found as a run finds it and called
        // once, so a code's benchmarks run through its plugin; not found:
        // refused, never checked by another method.
        let model = ohl_member_check::find(model, None)?;
        let weight = match inputs.get("self_weight") {
            Some(_) => float_input(inputs, "self_weight")?,
            None => 0.0,
        };
        let loads = ohl_structures_fe::Loads {
            nodal: model.loads.clone(),
            self_weight: weight,
            ..Default::default()
        };
        let (s, mut usage) =
            ohl_structures_fe::analyse(&model, &loads, 1.0, &ohl_structures_fe::default_budget())
                .map_err(|e| e.to_string())?;
        if let Some(c) = ohl_member_check::check(
            &model,
            &[ohl_member_check::Solved {
                name: "model",
                strength: 1.0,
                self_weight: weight,
                solution: &s,
                moved: None,
            }],
        )
        .transpose()?
        {
            usage = c.usage.into_iter().next().unwrap_or_default();
        }
        let dofs = ohl_structures_fe::solve::DOF_NAMES;
        let mut out = Outputs::new();
        for (n, d) in model.nodes.iter().zip(&s.displacements) {
            for (k, v) in d.iter().enumerate() {
                out.insert(format!("u_{}_{}", n.id, dofs[k]), *v);
            }
        }
        for (m, f) in model.members.iter().zip(&s.members) {
            out.insert(format!("n_{}", m.id), f.axial);
            if matches!(
                m.kind,
                ohl_structures_fe::MemberKind::Cable | ohl_structures_fe::MemberKind::Tension
            ) {
                out.insert(format!("slack_{}", m.id), f64::from(u8::from(f.slack)));
            }
            if m.kind == ohl_structures_fe::MemberKind::Tension {
                out.insert(format!("bowed_{}", m.id), f64::from(u8::from(f.bowed)));
            }
        }
        for r in &s.reactions {
            let id = &model.nodes[r.node].id;
            for k in 0..3 {
                out.insert(format!("r_{id}_{}", dofs[k]), r.force[k]);
                out.insert(format!("r_{id}_{}", dofs[3 + k]), r.moment[k]);
            }
        }
        for u in &usage {
            if let Some(x) = u.usage {
                out.insert(format!("usage_{}", model.members[u.member].id), x);
            }
        }
        // The optional climbing check (alone, not a load case; every
        // member since 2026-11-25).
        for c in ohl_structures_fe::check::climbing_check(&model) {
            if let Some(x) = c.usage {
                out.insert(format!("climbing_{}", model.members[c.member].id), x);
            }
        }
        out.insert("iterations".into(), s.iterations as f64);
        out.insert("passes".into(), f64::from(s.passes));
        out.insert("slip_passes".into(), f64::from(s.slip_passes));
        Ok(out)
    }
}

/// `structures.fe_point`: a structure type (`.ohls` text holding its
/// members) under one load at one of its attachment points, through the
/// point's link to its joint (its offset's moment; a point a file places
/// along a member is on a joint inserted there, the member split).
struct StructureFePoint;

impl Calculation for StructureFePoint {
    fn id(&self) -> &'static str {
        "structures.fe_point"
    }

    fn description(&self) -> &'static str {
        "Structure type under a load at an attachment point (inputs: structure = .ohls \
         text, point = its label, force_x, force_y, force_z in N, structure axes); outputs \
         u_<node>_<dof>, r_<node>_<dof>, n_<member> as structures.fe, moment_x, moment_y, \
         moment_z (N m: the moment of the point's offset), moment_applied (1: a frame \
         carries it)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let model =
            ohl_structures_fe::Model::from_structure_type(string_input(inputs, "structure")?)?;
        // Its design code's plugin found first (2026-11-18: every code is
        // one), so that a tension-only member is capped as a run caps it.
        let model = ohl_member_check::find(model, None)?;
        let label = string_input(inputs, "point")?;
        let force = [
            float_input(inputs, "force_x")?,
            float_input(inputs, "force_y")?,
            float_input(inputs, "force_z")?,
        ];
        let at = model
            .point_load(label, force)
            .ok_or_else(|| format!("no attachment point {label} in the model"))?;
        let loads = ohl_structures_fe::Loads {
            nodal: at.loads.clone(),
            self_weight: 0.0,
            ..Default::default()
        };
        let (s, _) =
            ohl_structures_fe::analyse(&model, &loads, 1.0, &ohl_structures_fe::default_budget())
                .map_err(|e| e.to_string())?;
        let dofs = ohl_structures_fe::solve::DOF_NAMES;
        let mut out = Outputs::new();
        for (k, d) in s.displacements.iter().enumerate() {
            for (c, v) in d.iter().enumerate() {
                out.insert(format!("u_{}_{}", model.node_name(k), dofs[c]), *v);
            }
        }
        for (m, f) in model.members.iter().zip(&s.members) {
            out.insert(format!("n_{}", m.id), f.axial);
        }
        for r in &s.reactions {
            let id = &model.nodes[r.node].id;
            for k in 0..3 {
                out.insert(format!("r_{id}_{}", dofs[k]), r.force[k]);
                out.insert(format!("r_{id}_{}", dofs[3 + k]), r.moment[k]);
            }
        }
        for (k, c) in ["x", "y", "z"].iter().enumerate() {
            out.insert(format!("moment_{c}"), at.moment[k]);
        }
        out.insert(
            "moment_applied".into(),
            f64::from(u8::from(at.moment_applied)),
        );
        Ok(out)
    }
}

/// `spotting.level`: optimum spotting on level ground with a dead-end and
/// a tangent type of the same height.
struct SpottingLevel;

impl Calculation for SpottingLevel {
    fn id(&self) -> &'static str {
        "spotting.level"
    }

    fn description(&self) -> &'static str {
        "Optimum spotting on level ground (inputs: length, height, clearance, \
         horizontal_tension, weight, step, dead_end_cost, tangent_cost)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_spotting::{Candidate, Problem, default_budget, spot};
        let length = quantity_input::<Length>(inputs, "length")?.si();
        let height = quantity_input::<Length>(inputs, "height")?.si();
        let candidate = |id: &str, cost: f64, dead_end: bool| Candidate {
            structure_type: id.into(),
            extension: None,
            height,
            cost,
            dead_end,
            capacity: None,
            swings: Vec::new(),
        };
        let problem = Problem {
            ground: vec![[0.0, 0.0], [length, 0.0]],
            required: Vec::new(),
            forbidden: Vec::new(),
            candidates: vec![
                candidate("dead-end", float_input(inputs, "dead_end_cost")?, true),
                candidate("tangent", float_input(inputs, "tangent_cost")?, false),
            ],
            step: quantity_input::<Length>(inputs, "step")?.si(),
            max_span: length,
            min_span: 0.0,
            clearance: quantity_input::<Length>(inputs, "clearance")?.si(),
            horizontal_tension: quantity_input::<Force>(inputs, "horizontal_tension")?.si(),
            weight: quantity_input::<ForcePerLength>(inputs, "weight")?.si(),
            design_cos: 1.0,
            wind_pressure: 0.0,
            cases: Vec::new(),
            uplift: false,
            obstacles: Default::default(),
            span_cost: 0.0,
            wire_cost_per_m: 0.0,
        };
        let r = spot(&problem, &default_budget()).map_err(|e| e.to_string())?;
        Ok(outputs([
            ("structures", r.structures.len() as f64),
            ("total_cost", r.total),
            (
                "longest_span_m",
                r.spans.iter().map(|s| s.length).fold(0.0, f64::max),
            ),
        ]))
    }
}

/// `galloping.ellipses`: the ellipse of one method (`major = major_sag · D
/// + major_constant`, `minor = minor_of_major · A`) at fraction `at` of a
/// span, and the distance to the same ellipse of a second wire offset by
/// (`offset_right`, `offset_up`).
struct GallopingEllipses;

impl Calculation for GallopingEllipses {
    fn id(&self) -> &'static str {
        "galloping.ellipses"
    }

    fn description(&self) -> &'static str {
        "Galloping ellipse of a span and the gap to a second wire's (inputs: sag, span, diameter, \
         loops, major_sag, major_constant, minor_of_major, tilt_deg, centre_above_rest, at, \
         offset_right, offset_up)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::galloping::{Along, AxisFormula, Method, ellipse_distance};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let method = Method {
            name: "validation".into(),
            loops: float_input(inputs, "loops")? as u32,
            major: AxisFormula {
                sag: float_input(inputs, "major_sag")?,
                constant: len("major_constant")?,
                ..AxisFormula::default()
            },
            minor: AxisFormula {
                major: float_input(inputs, "minor_of_major")?,
                ..AxisFormula::default()
            },
            tilt_deg: float_input(inputs, "tilt_deg")?,
            centre_above_rest: float_input(inputs, "centre_above_rest")?,
            along: Along::Sine,
        };
        let e = method.ellipse(
            len("sag")?,
            len("span")?,
            len("diameter")?,
            float_input(inputs, "at")?,
        );
        let other = e.moved([len("offset_right")?, len("offset_up")?]);
        Ok(outputs([
            ("major_m", 2.0 * e.semi_major),
            ("minor_m", 2.0 * e.semi_minor),
            ("centre_right_m", e.centre[0]),
            ("centre_up_m", e.centre[1]),
            ("distance_m", ellipse_distance(&e, &other)),
        ]))
    }
}

/// `galloping.span`: the whole check on one span of two alike wires side
/// by side (parabolas of sag `sag` in their own plane, swung `swing_deg`
/// sideways, `offset_right` apart), by one method (`major_sag` times D
/// plus `major_constant` for the major axis A, `minor_of_major` times A
/// for the minor, untilted, centred on the wire) of `loops` loops
/// compared at `stations`
/// (`ohl_clearance::galloping::check`): the smallest gap, where, and the
/// sag and major axis the ellipse was sized from.
struct GallopingSpan;

impl Calculation for GallopingSpan {
    fn id(&self) -> &'static str {
        "galloping.span"
    }

    fn description(&self) -> &'static str {
        "Galloping check of one span of two alike wires side by side (inputs: sag in the \
         wire's plane, span, swing_deg, offset_right, loops, stations, major_sag, \
         major_constant, minor_of_major); outputs distance_m, at (fraction of the span), \
         sag_m (the sag sized from), major_m"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::galloping::{
            Along, AxisFormula, GallopingParams, GallopingWire, Method, check, swung_sag,
        };
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let (sag, span, offset) = (len("sag")?, len("span")?, len("offset_right")?);
        let swing = float_input(inputs, "swing_deg")?.to_radians();
        let stations = float_input(inputs, "stations")? as usize;
        let method = Method {
            name: "validation".into(),
            loops: float_input(inputs, "loops")? as u32,
            major: AxisFormula {
                sag: float_input(inputs, "major_sag")?,
                constant: len("major_constant")?,
                ..AxisFormula::default()
            },
            minor: AxisFormula {
                major: float_input(inputs, "minor_of_major")?,
                ..AxisFormula::default()
            },
            tilt_deg: 0.0,
            centre_above_rest: 0.0,
            along: Along::Sine,
        };
        // Along +x, the right being −y; 401 points, the sag below the
        // level chord at 30 m in the plane swung by `swing`.
        let wire = |section: &str, right: f64| {
            let points: Vec<[f64; 3]> = (0..=400)
                .map(|k| {
                    let t = f64::from(k) / 400.0;
                    let drop = 4.0 * sag * t * (1.0 - t);
                    [
                        t * span,
                        -right + drop * swing.sin(),
                        30.0 - drop * swing.cos(),
                    ]
                })
                .collect();
            // As galloping_wires: the larger of the vertical sag and the
            // swung plane's.
            let vertical = sag * swing.cos();
            GallopingWire {
                sag: vertical.max(swung_sag(&points)),
                wire: ohl_clearance::checks::Wire {
                    section: section.into(),
                    span: 0,
                    circuit: "c".into(),
                    phase: section.into(),
                    potential: None,
                    bundle: vec![],
                    points,
                    ends: vec![format!("T1:{section}"), format!("T2:{section}")],
                    surface_radius: 0.0,
                    polyline_error: 0.0,
                    other_shape: false,
                    under: None,
                },
                diameter: 0.03,
                target: false,
            }
        };
        let wires = [wire("A", 0.0), wire("B", offset)];
        let params = GallopingParams {
            name: String::new(),
            methods: vec![method],
            required: None,
            pair_voltage: ohl_clearance::rules::PairVoltage::Higher,
            stations,
            cases: vec![],
            calculation: None,
        };
        let pairs = check(&params, &wires, &ohl_core::budget::Budget::new())?;
        let p = pairs.first().ok_or("no pair checked")?;
        Ok(outputs([
            ("distance_m", p.distance),
            ("at", p.at),
            ("sag_m", wires[0].sag),
            ("major_m", p.axes[0][0]),
        ]))
    }
}

/// `structures.member_wind`: the member wind on a structure model with
/// the wind factors of a section library (drag per shape, face drag and
/// shielding by solidity), and the faces it finds.
struct StructureMemberWind;

impl Calculation for StructureMemberWind {
    fn id(&self) -> &'static str {
        "structures.member_wind"
    }

    fn description(&self) -> &'static str {
        "Member wind with faces, solidity and shielding (inputs: model = .ohlfe text, sections \
         = .ohlsec text with its [wind] table or none, wind_pressure, wind_direction in degrees \
         from x towards y); outputs fx, fy, fz (N, the sum), faces, shielded (members), \
         solidity_max (of the faces), shielding_min (the smallest factor applied, 1: none)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let library = ohl_sections::SectionLibrary::parse(string_input(inputs, "sections")?)?;
        let model = ohl_structures_fe::Model::parse_with(string_input(inputs, "model")?, &library)?;
        let q = quantity_input::<Stress>(inputs, "wind_pressure")?.si();
        let a = float_input(inputs, "wind_direction")?.to_radians();
        let setup = ohl_structures_fe::wind::MemberWindSetup::new(
            &model,
            library.wind.as_ref(),
            ohl_member_check::load_values::wind(),
        );
        let w = setup.wind(q, [a.cos(), a.sin(), 0.0]);
        let total = w.total();
        Ok(outputs([
            ("fx", total[0]),
            ("fy", total[1]),
            ("fz", total[2]),
            ("faces", setup.faces().len() as f64),
            (
                "shielded",
                w.members.iter().filter(|r| r.shielded_by.is_some()).count() as f64,
            ),
            (
                "solidity_max",
                setup.faces().iter().map(|f| f.solidity).fold(0.0, f64::max),
            ),
            (
                "shielding_min",
                w.members.iter().map(|r| r.shielding).fold(1.0, f64::min),
            ),
        ]))
    }
}

/// `sections.properties`: a cross-section's properties computed from its
/// shape by the section library (no values given in the file).
struct SectionProperties;

impl Calculation for SectionProperties {
    fn id(&self) -> &'static str {
        "sections.properties"
    }

    fn description(&self) -> &'static str {
        "Cross-section properties (inputs: sections = .ohlsec text, section = its id); outputs \
         area_m2, centroid_y_m, centroid_z_m (from the outline box's lower left), iy_m4, iz_m4, \
         iyz_m4, iu_m4, iv_m4, it_m4, wel_y_m3, wel_z_m3, wpl_y_m3, wpl_z_m3, wind_width_m (wind \
         along y), and for a built-up section part_area_m2, part_gyration_v_m (one angle's)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let library = ohl_sections::SectionLibrary::parse(string_input(inputs, "sections")?)?;
        let id = string_input(inputs, "section")?;
        let s = library
            .section(id)
            .ok_or_else(|| format!("no section \"{id}\""))?;
        let p = s.properties();
        let mut out = outputs([
            ("area_m2", p.area),
            ("centroid_y_m", p.centroid[0]),
            ("centroid_z_m", p.centroid[1]),
            ("iy_m4", p.iy),
            ("iz_m4", p.iz),
            ("iyz_m4", p.iyz),
            ("iu_m4", p.iu),
            ("iv_m4", p.iv),
            ("wind_width_m", s.wind_width(Angle::from_degrees(0.0))),
        ]);
        let part = s.part_properties();
        // What a shape leaves unknown (a general section's moduli) is left
        // out.
        for (k, v) in [
            ("it_m4", p.it),
            ("wel_y_m3", p.wel_y),
            ("wel_z_m3", p.wel_z),
            ("wpl_y_m3", p.wpl_y),
            ("wpl_z_m3", p.wpl_z),
            ("part_area_m2", part.as_ref().map(|q| q.area)),
            ("part_gyration_v_m", part.as_ref().map(|q| q.gyration_v)),
        ] {
            if let Some(v) = v {
                out.insert(k.to_owned(), v);
            }
        }
        Ok(out)
    }
}

/// `structures.pole`: the pole check under one load and a wind pressure.
struct StructurePole;

impl Calculation for StructurePole {
    fn id(&self) -> &'static str {
        "structures.pole"
    }

    fn description(&self) -> &'static str {
        "Pole check (inputs: pole = .ohlp text, load_point_{x,y,z}, load_{x,y,z}, wind_pressure, \
         optional p_delta); outputs ground_moment_nm, wind_moment_nm, ground_capacity_nm, \
         ground_usage, usage, amplification"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let pole = ohl_structures_fe::Pole::parse(string_input(inputs, "pole")?)?
            .with_wind_values(ohl_member_check::load_values::wind());
        let at = vector_input::<Length>(inputs, "load_point")?;
        let f = vector_input::<Force>(inputs, "load")?;
        let load = ohl_structures_fe::PoleLoad {
            point: [at.x, at.y, at.z],
            force: [f.x, f.y, f.z],
            moment: [0.0; 3],
        };
        let wind = quantity_input::<Stress>(inputs, "wind_pressure")?.si();
        let p_delta = inputs
            .get("p_delta")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let loading = ohl_structures_fe::PoleLoading {
            name: "structures.pole",
            loads: &[load],
            wind: [wind, 0.0],
            strength: 1.0,
            self_weight: 1.0,
            lean: [0.0; 2],
        };
        // Its shaft by its design code's plugin, where one checks it.
        let c = ohl_structures_fe::check_pole_cases(
            &pole,
            &[loading],
            p_delta,
            &ohl_member_check::pole::find(&pole, None),
            &ohl_structures_fe::default_budget(),
        )
        .pop()
        .ok_or("no load case")??;
        let cap = pole.capacity_at(0.0);
        Ok(outputs([
            ("ground_moment_nm", c.ground_moment),
            ("wind_moment_nm", c.wind_moment),
            ("ground_capacity_nm", cap),
            ("ground_usage", c.ground_moment / cap),
            ("usage", c.usage),
            ("amplification", c.amplification),
        ]))
    }
}

/// `loads.structure_wind`: the wind on a structure's own body in a load
/// case (`ohl_loads::LoadCase::structure_wind`) and on a wind band of it.
struct StructureWindRule;

impl Calculation for StructureWindRule {
    fn id(&self) -> &'static str {
        "loads.structure_wind"
    }

    fn description(&self) -> &'static str {
        "The structures' wind of a load case (inputs: load_cases = .ohllc text with one case, \
         weather_pressure, band_area, band_drag); outputs pressure_pa, factor, factored_pa, \
         wire_factored_pa (the wires': weather × transverse), band_force_n, band_factored_n"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let cases = ohl_loads::LoadCases::parse(string_input(inputs, "load_cases")?)?;
        let case = cases.cases.first().ok_or("no load case")?;
        let pressure = quantity_input::<Stress>(inputs, "weather_pressure")?;
        let weather: WeatherCase = toml::from_str(&format!(
            "name = \"{}\"\ntemperature = \"15 °C\"\nwind_pressure = \"{} Pa\"\n",
            case.weather,
            pressure.si()
        ))
        .map_err(|e| e.to_string())?;
        let area = quantity_input::<Area>(inputs, "band_area")?.si();
        let drag = float_input(inputs, "band_drag")?;
        let body = case.structure_wind(&weather);
        let band = body.pressure * drag * area;
        Ok(outputs([
            ("pressure_pa", body.pressure),
            ("factor", body.factor),
            ("factored_pa", body.factored()),
            ("wire_factored_pa", pressure.si() * case.transverse),
            ("band_force_n", band),
            ("band_factored_n", band * body.factor),
        ]))
    }
}

/// `structures.equipment`: a structure type with its `[[equipment]]` under
/// the wires' loads at one point and a load case, as a line's check runs it.
struct StructureEquipment;

impl Calculation for StructureEquipment {
    fn id(&self) -> &'static str {
        "structures.equipment"
    }

    fn description(&self) -> &'static str {
        "The member or pole check of a structure with equipment (inputs: structure = .ohls text, \
         load_cases = .ohllc text with one case, weather_pressure, point, load_{x,y,z} at it, \
         factored: across, along, down); outputs usage, relieving (1: a check without a part of \
         the equipment's loads governs)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let cases = ohl_loads::LoadCases::parse(string_input(inputs, "load_cases")?)?;
        let case = cases.cases.first().ok_or("no load case")?;
        let weather: WeatherCase = toml::from_str(&format!(
            "name = \"{}\"\ntemperature = \"15 °C\"\nwind_pressure = \"{} Pa\"\n",
            case.weather,
            quantity_input::<Stress>(inputs, "weather_pressure")?.si()
        ))
        .map_err(|e| e.to_string())?;
        let f = vector_input::<Force>(inputs, "load")?;
        let at = [(string_input(inputs, "point")?.to_owned(), [f.x, f.y, f.z])];
        let check = ohl_loads::equipment::check_alone(
            string_input(inputs, "structure")?,
            &at,
            case,
            Some(&weather),
        )?;
        let relieving = ["without", "from the other side"]
            .iter()
            .any(|w| check.governs.contains(w));
        Ok(outputs([
            ("usage", check.usage),
            ("relieving", f64::from(u8::from(relieving))),
        ]))
    }
}

/// `wirefit.catenary_fit`: a catenary fitted to points sampled on a known
/// one (`from` to `to` every `step` along the span).
struct CatenaryFit;

impl Calculation for CatenaryFit {
    fn id(&self) -> &'static str {
        "wirefit.catenary_fit"
    }

    fn description(&self) -> &'static str {
        "Catenary fitted to points of a known catenary (inputs: catenary_constant, low_point_s, \
         low_point_z, span, from, to, step)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::wirefit::{PlaneCatenary, fit_catenary};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let truth = PlaneCatenary {
            c: len("catenary_constant")?,
            s0: len("low_point_s")?,
            z0: len("low_point_z")?,
        };
        let (from, to, step) = (len("from")?, len("to")?, len("step")?);
        if !(step > 0.0 && to > from) {
            return Err("step must be positive and to above from".into());
        }
        let n = ((to - from) / step).round() as usize;
        let s: Vec<f64> = (0..=n).map(|k| from + k as f64 * step).collect();
        let z: Vec<f64> = s.iter().map(|&v| truth.z(v)).collect();
        let fit = fit_catenary(&s, &z, &ohl_core::budget::Budget::new().max_iterations(200))?;
        Ok(outputs([
            ("catenary_m", fit.curve.c),
            ("low_point_s_m", fit.curve.s0),
            ("low_point_z_m", fit.curve.z0),
            ("sag_m", fit.curve.sag(0.0, len("span")?)),
            ("rms_m", fit.rms),
        ]))
    }
}

/// `clearance.surface`: clearances of a level span to its conductor's
/// surface. The wire is a catenary of `span`, constant `catenary` (H/w)
/// and attachments `height` above flat ground, as 64 pieces even in x (a
/// vertex at the low point), of a conductor of `diameter` with
/// `ice_thickness` (radial, glaze ice). Outputs: the surface radius and
/// the polyline's bound (`ohl_line::solve::polyline_error`), the vertical
/// and radial clearance to the ground and the radial clearance to a point
/// `point_offset` across the low point at its height — each to the
/// surface, less the bound.
struct ClearanceSurface;

impl Calculation for ClearanceSurface {
    fn id(&self) -> &'static str {
        "clearance.surface"
    }

    fn description(&self) -> &'static str {
        "Clearances of a level span to the conductor's surface (inputs: span, catenary, height, \
         diameter, ice_thickness, point_offset); outputs surface_radius_m, polyline_error_m, \
         ground_vertical_m, ground_radial_m, point_radial_m"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::checks::{PointCheck, WireSet, ground_check};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let (span, c, height) = (len("span")?, len("catenary")?, len("height")?);
        let offset = len("point_offset")?;
        if !(span > 0.0 && c > 0.0 && height > 0.0 && offset > 0.0) {
            return Err("span, catenary, height and point_offset must be above 0".into());
        }
        let case = WeatherCase {
            ice_thickness: quantity_input::<Length>(inputs, "ice_thickness")?,
            ..WeatherCase::still("validation", Temperature::from_celsius(0.0))
        };
        let radius = case.iced_diameter(quantity_input(inputs, "diameter")?).si() / 2.0;
        let sag = c * ((span / (2.0 * c)).cosh() - 1.0);
        let points: Vec<Vector3<f64>> = (0..=64)
            .map(|k| {
                let x = span * k as f64 / 64.0;
                let z = height - sag + c * (((x - span / 2.0) / c).cosh() - 1.0);
                Vector3::new(x, 0.0, z)
            })
            .collect();
        let error = ohl_line::solve::polyline_error(&points, c);
        let wire = ohl_clearance::Wire {
            section: "S".into(),
            span: 0,
            circuit: String::new(),
            phase: String::new(),
            potential: None,
            bundle: Vec::new(),
            points: points.iter().map(|p| [p.x, p.y, p.z]).collect(),
            ends: Vec::new(),
            surface_radius: radius,
            polyline_error: error,
            other_shape: false,
            under: None,
        };
        let flat = |x: f64, y: f64| ohl_terrain::SurveyPoint {
            x,
            y,
            z: 0.0,
            code: String::new(),
            line: String::new(),
        };
        let ground = ohl_terrain::Terrain::from_points(
            &[
                flat(-10.0, -50.0),
                flat(span + 10.0, -50.0),
                flat(span + 10.0, 50.0),
                flat(-10.0, 50.0),
            ],
            None,
        )
        .map_err(|e| e.to_string())?;
        let rules = ohl_clearance::RuleSet::parse(&format!(
            "[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = {height}\nradial = {height}\n\
             [[rule]]\nname = \"p\"\ntarget = \"points\"\nclasses = [1]\nradial = {offset}\n"
        ))?;
        let g = &ground_check(&rules.rules[0], std::slice::from_ref(&wire), &ground)[0];
        let set = WireSet::new(vec![wire], offset + 10.0);
        let mut points_check = PointCheck::new(&rules.rules[1], &[1], &set);
        points_check.visit(&set, span / 2.0, offset, height - sag, 1);
        let hit = |h: Option<ohl_clearance::Hit>| h.map_or(f64::NAN, |h| h.distance);
        Ok(outputs([
            ("surface_radius_m", radius),
            ("polyline_error_m", error),
            ("ground_vertical_m", hit(g.vertical)),
            ("ground_radial_m", hit(g.radial)),
            ("point_radial_m", hit(points_check.results[0].radial)),
        ]))
    }
}

/// `vegetation.fall_in`: a tree at the origin (base on the ground) of
/// height `tree_height` above it, grown by `growth`, root-ball fraction
/// `root_ball`, allowance `allowance`, falling towards a straight level
/// wire along y at x = `wire_x`, z = `wire_z` (no radius). The ground:
/// `level`, a `slope` (z = slope · x) or a `ridge` (level, 5 m high at
/// x = 10 between x = 8 and 12). Outputs: the resting angle along +x and
/// the fall-in margin.
struct FallIn;

impl Calculation for FallIn {
    fn id(&self) -> &'static str {
        "vegetation.fall_in"
    }

    fn description(&self) -> &'static str {
        "A tree falling about its root ball towards a straight wire (inputs: ground, slope, \
         tree_height, growth, root_ball, allowance, wire_x, wire_z); outputs theta_min_deg, \
         fall_margin_m"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::vegetation::{VegetationCheck, VegetationParams};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let num = |k: &str| float_input(inputs, k);
        let ground = string_input(inputs, "ground")?;
        let slope = if ground == "slope" {
            num("slope")?
        } else {
            0.0
        };
        let pts: Vec<[f64; 3]> = match ground {
            "level" | "slope" => [
                [-200.0, -200.0],
                [200.0, -200.0],
                [200.0, 200.0],
                [-200.0, 200.0],
            ]
            .into_iter()
            .map(|[x, y]| [x, y, slope * x])
            .collect(),
            "ridge" => [
                (-50.0, 0.0),
                (8.0, 0.0),
                (10.0, 5.0),
                (12.0, 0.0),
                (80.0, 0.0),
            ]
            .into_iter()
            .flat_map(|(x, z)| [[x, -50.0, z], [x, 50.0, z]])
            .collect(),
            other => return Err(format!("ground \"{other}\": level, slope or ridge")),
        };
        let terrain = ohl_terrain::Terrain::from_xyz(&pts, None).map_err(|e| e.to_string())?;
        let (h, growth, k) = (len("tree_height")?, len("growth")?, num("root_ball")?);
        let (wx, wz) = (len("wire_x")?, len("wire_z")?);
        let wire = ohl_clearance::Wire {
            section: "S".into(),
            span: 0,
            circuit: String::new(),
            phase: String::new(),
            potential: None,
            bundle: Vec::new(),
            points: (0..=100)
                .map(|i| [wx, -100.0 + 2.0 * i as f64, wz])
                .collect(),
            ends: Vec::new(),
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        };
        let params = VegetationParams {
            clearance: 0.0,
            growth_per_year: growth,
            years: 1.0,
            fall_in: true,
            root_ball: k,
            fall_allowance: len("allowance")?,
            max_tree_height: h + 1.0,
            // The case's ground has its points far from the tree.
            max_base_ground_distance: None,
            ..VegetationParams::default()
        };
        let mut check = VegetationCheck::new(vec![wire], &[5], params);
        let z0 = terrain.height(0.0, 0.0).ok_or("no ground at the tree")?;
        check.visit(Some(&terrain), 0.0, 0.0, z0 + h, 5);
        let r = check.finish().remove(0);
        let margin = r
            .worst_fall
            .and_then(|v| v.fall_margin)
            .ok_or("no fall found")?;
        let tree = ohl_clearance::fall::Tree::new([0.0, 0.0, z0], h + growth, k);
        let theta = tree.theta_min(&terrain, [1.0, 0.0]);
        Ok(outputs([
            ("theta_min_deg", theta.to_degrees()),
            ("fall_margin_m", margin),
        ]))
    }
}

/// `vegetation.swing_arc`: a level span along x from (0, 0, z) to
/// (`span`, 0, z), z = `attachment_height`, hanging as a parabola of sag
/// `still_sag` in still air and `blown_sag` blown by ±`blowout_angle`
/// about its axis (21 points each); the swing arc (a band from the
/// smallest to the largest radius) at the place of point (`point_s`,
/// `point_y`, `point_z`), the point's distance to it (to the centre line)
/// and its clearance (less the band's margin `band_margin`, optional,
/// default 0.15 m; a conductor of radius 0).
struct SwingArcCase;

impl Calculation for SwingArcCase {
    fn id(&self) -> &'static str {
        "vegetation.swing_arc"
    }

    fn description(&self) -> &'static str {
        "The swing arc of a level span and a point's distance to it (inputs: span, \
         attachment_height, still_sag, blown_sag, blowout_angle, point_s, point_y, point_z, \
         band_margin optional); outputs arc_radius_m, arc_inner_radius_m, arc_from_deg, \
         arc_to_deg, distance_m, clearance_m"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::positions::{Axis, SwingArc, WireShape};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let (span, z) = (len("span")?, len("attachment_height")?);
        let phi = float_input(inputs, "blowout_angle")?.to_radians();
        let axis = Axis::new([0.0, 0.0, z], [span, 0.0, z]).ok_or("a span of no length")?;
        let wire = |angle: f64, sag: f64| {
            let points = (0..=20)
                .map(|k| {
                    let x = span * k as f64 / 20.0;
                    let r = 4.0 * sag * (x / span) * (1.0 - x / span);
                    [x, -r * angle.sin(), z - r * angle.cos()]
                })
                .collect();
            WireShape::new(
                ohl_clearance::Wire {
                    section: "S".into(),
                    span: 0,
                    circuit: String::new(),
                    phase: String::new(),
                    potential: None,
                    bundle: Vec::new(),
                    points,
                    ends: Vec::new(),
                    surface_radius: 0.0,
                    polyline_error: 0.0,
                    other_shape: false,
                    under: None,
                },
                &axis,
            )
        };
        let (still, blown) = (len("still_sag")?, len("blown_sag")?);
        let arc = SwingArc::with_margin(
            axis,
            &wire(-phi, blown),
            &wire(0.0, still),
            &wire(phi, blown),
            band_margin_input(inputs)?,
        )
        .ok_or("no arc")?;
        let q = [len("point_s")?, len("point_y")?, len("point_z")?];
        let place = arc.place(q[0]);
        let (d, _) = arc.nearest(q);
        let shape = ohl_clearance::positions::Shape::Arc(arc);
        Ok(outputs([
            ("arc_radius_m", place.radius),
            ("arc_inner_radius_m", place.inner),
            ("arc_from_deg", place.from.to_degrees()),
            ("arc_to_deg", place.to.to_degrees()),
            ("distance_m", d),
            ("clearance_m", shape.off_surface(d)),
        ]))
    }
}

/// `clearance.swing_arc`: a span from (0, 0, z) to (`span`, 0, z +
/// `rise`), z = `attachment_height`, hanging in the plane square to its
/// axis as a parabola of sag `still_sag` (measured square to the axis)
/// in still air and `blown_sag` blown by ±`blowout_angle` about its axis
/// (21 points each); the point (`point_x`, `point_y`, `point_z`)'s
/// radial distance to the swing arc and its vertical clearance to it in
/// the vertical zone of half width `band` and depth `depth` (the
/// vertical and radial clearance checks' swing arc).
struct SwingArcClearance;

impl Calculation for SwingArcClearance {
    fn id(&self) -> &'static str {
        "clearance.swing_arc"
    }

    fn description(&self) -> &'static str {
        "The vertical and radial clearance of a point to a span's swing arc (inputs: span, \
         rise, attachment_height, still_sag, blown_sag, blowout_angle, point_x, point_y, \
         point_z, band, depth); outputs radial_m, vertical_m, vertical_angle_deg"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::positions::{Axis, SwingArc, WireShape};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let (span, rise, z) = (len("span")?, len("rise")?, len("attachment_height")?);
        let phi = float_input(inputs, "blowout_angle")?.to_radians();
        let axis = Axis::new([0.0, 0.0, z], [span, 0.0, z + rise]).ok_or("a span of no length")?;
        let wire = |angle: f64, sag: f64| {
            let points = (0..=20)
                .map(|k| {
                    let t = k as f64 / 20.0;
                    let r = 4.0 * sag * t * (1.0 - t);
                    let (c, s) = (angle.cos(), angle.sin());
                    std::array::from_fn(|i| {
                        axis.a1[i]
                            + t * (axis.a2[i] - axis.a1[i])
                            + r * (c * axis.down[i] + s * axis.right[i])
                    })
                })
                .collect();
            WireShape::new(
                ohl_clearance::Wire {
                    section: "S".into(),
                    span: 0,
                    circuit: String::new(),
                    phase: String::new(),
                    potential: None,
                    bundle: Vec::new(),
                    points,
                    ends: Vec::new(),
                    surface_radius: 0.0,
                    polyline_error: 0.0,
                    other_shape: false,
                    under: None,
                },
                &axis,
            )
        };
        let (still, blown) = (len("still_sag")?, len("blown_sag")?);
        let arc = SwingArc::new(
            axis,
            &wire(-phi, blown),
            &wire(0.0, still),
            &wire(phi, blown),
        )
        .ok_or("no arc")?;
        let q = [len("point_x")?, len("point_y")?, len("point_z")?];
        let (d, _) = arc.nearest(q);
        let v = arc
            .vertical(q, len("band")?, len("depth")?)
            .ok_or("the point is not under or over the arc within the band")?;
        Ok(outputs([
            ("radial_m", d),
            ("vertical_m", v.gap),
            ("vertical_angle_deg", v.angle.to_degrees()),
        ]))
    }
}

/// `clearance.jumper_band`: a jumper between two end clamps (0, 0, z) and
/// (`gap`, 0, z + `rise`), z = `clamp_height`, hanging as a parabola of
/// sag `still_sag` (measured square to the line through its clamps) in
/// still air and `blown_sag` blown by ±`blowout_angle` about that line
/// (13 points each; the blown positions' clamps shifted by `clamp_shift`
/// across the line, to the left, as a dead end's clamp moves with the
/// wind: the band's axis is through the clamps blown to the left); its
/// swing band ([`ohl_clearance::positions::jumper_band`], widened by
/// the jumpers' margin `jumper_band_margin`, optional, default
/// [`ohl_clearance::positions::JUMPER_BAND_MARGIN`], 0 m, since
/// 2026-10-21) at the place of the point
/// (`point_x`, `point_y`, `point_z`), the point's distance to it (to the
/// centre line) and its clearance (less the margin; a conductor of
/// radius 0).
struct JumperBand;

impl Calculation for JumperBand {
    fn id(&self) -> &'static str {
        "clearance.jumper_band"
    }

    fn description(&self) -> &'static str {
        "A jumper's swing band about the line through its end clamps and a point's distance \
         to it (inputs: gap, rise, clamp_height, still_sag, blown_sag, blowout_angle, \
         clamp_shift, point_x, point_y, point_z, jumper_band_margin optional); outputs \
         axis_length_m, band_radius_m, band_inner_radius_m, band_from_deg, band_to_deg, \
         distance_m, clearance_m"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::positions::{Axis, Shape, jumper_band};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let (gap, rise, z) = (len("gap")?, len("rise")?, len("clamp_height")?);
        let shift = len("clamp_shift")?;
        let phi = float_input(inputs, "blowout_angle")?.to_radians();
        // The line through the clamps in still air; blown, both clamps
        // `shift` to the left (+y looking along +x), the shape about the
        // line through them.
        let wire = |angle: f64, sag: f64, dy: f64| -> Result<ohl_clearance::Wire, String> {
            let axis = Axis::new([0.0, dy, z], [gap, dy, z + rise]).ok_or("clamps together")?;
            let points = (0..=12)
                .map(|k| {
                    let t = k as f64 / 12.0;
                    let r = 4.0 * sag * t * (1.0 - t);
                    let (c, s) = (angle.cos(), angle.sin());
                    std::array::from_fn(|i| {
                        axis.a1[i]
                            + t * (axis.a2[i] - axis.a1[i])
                            + r * (c * axis.down[i] + s * axis.right[i])
                    })
                })
                .collect();
            Ok(ohl_clearance::Wire {
                section: "jumper:J".into(),
                span: 0,
                circuit: String::new(),
                phase: String::new(),
                potential: None,
                bundle: Vec::new(),
                points,
                ends: Vec::new(),
                surface_radius: 0.0,
                polyline_error: 0.0,
                other_shape: false,
                under: None,
            })
        };
        let (still, blown) = (len("still_sag")?, len("blown_sag")?);
        let left = wire(-phi, blown, shift)?;
        let right = wire(phi, blown, shift)?;
        let band = jumper_band(
            Some(&left),
            &wire(0.0, still, 0.0)?,
            Some(&right),
            jumper_band_margin_input(inputs)?,
        )
        .ok_or("no band")?;
        let q = [len("point_x")?, len("point_y")?, len("point_z")?];
        let place = band.place(band.axis.along(q));
        let (d, _) = band.nearest(q);
        let length = band.axis.length;
        let shape = Shape::Arc(band);
        Ok(outputs([
            ("axis_length_m", length),
            ("band_radius_m", place.radius),
            ("band_inner_radius_m", place.inner),
            ("band_from_deg", place.from.to_degrees()),
            ("band_to_deg", place.to.to_degrees()),
            ("distance_m", d),
            ("clearance_m", shape.off_surface(d)),
        ]))
    }
}

/// `line.span_cases`: a section of two level 300 m spans solved by the
/// line's solver ([`ohl_line::solve::solve_section_span_cases`]) with
/// span 0 in a weather case of its own. Dead-end clamps fixed at
/// (0, 0, 27) and (600, 0, 27) m; in the middle a suspension string from
/// (300, 0, 30) m, 3 m, 800 N, axial stiffness 5e7 N. Cable: one
/// component, EA = 400 mm² × 86.6 GPa = 34.64 MN, α = 18.9e-6 /K,
/// 1.6285 kg/m, 28 mm; strung at 28 kN at 15 °C in the blocks. The
/// section's case: still air at `temperature`, no ice; span 0's: still
/// air at `span_temperature` with `span_ice_load` (glaze ice). Outputs:
/// both spans' horizontal tensions, the middle clamp's position along
/// the line and height, the string's swing along the line (positive
/// towards span 1) and its force.
struct SpanCasesSection;

impl Calculation for SpanCasesSection {
    fn id(&self) -> &'static str {
        "line.span_cases"
    }

    fn description(&self) -> &'static str {
        "Two level spans and a suspension string, span 0 in its own weather case (inputs: \
         temperature, span_temperature, span_ice_load); outputs h0_n, h1_n, clamp_x_m, \
         clamp_z_m, swing_deg, string_n"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_line::solve::{SpanCases, solve_section_span_cases};
        let cable: ohl_cables::Cable = toml::from_str(
            r#"
id = "span-cases"
name = "Synthetic homogeneous test cable"
kind = "aaac"
source = "Synthetic test data, not a real conductor"
diameter = "28 mm"
mass_per_length = "1.6285 kg/m"
rated_tensile_strength = "120 kN"
outer = { area = "400 mm²", modulus = "86.6 GPa", thermal_expansion = 18.9e-6 }
"#,
        )
        .map_err(|e| e.to_string())?;
        let line = ohl_line::Line::from_json(
            r#"{
  "format": "ohl-line", "version": 6, "name": "span cases", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 27], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 30]}],
     "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0,
                  "weight": 800.0, "stiffness": 5e7}],
     "wires": [{"label": "W1", "position": [300, 0, 27], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [600, 0, 27], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "span-cases", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 28000.0, "temperature": 15.0}}]
}"#,
        )
        .map_err(|e| e.to_string())?;
        let base = WeatherCase::still(
            "base",
            quantity_input::<Temperature>(inputs, "temperature")?,
        );
        let mut own = WeatherCase::still(
            "span 0",
            quantity_input::<Temperature>(inputs, "span_temperature")?,
        );
        let ice = quantity_input::<ForcePerLength>(inputs, "span_ice_load")?;
        if ice.si() > 0.0 {
            own.ice_load = Some(ice);
        }
        let cases = SpanCases::uniform(base).with_span(0, own);
        let shape = solve_section_span_cases(
            &line,
            &line.sections[0],
            &cable,
            &cases,
            &default_fe_budget(),
        )
        .map_err(|e| e.to_string())?;
        let clamp = shape.clamps[1];
        let string = shape.strings[1].first().ok_or("no string")?;
        let (top, bottom) = (string.top, string.bottom);
        let swing = (bottom[0] - top[0]).atan2(top[2] - bottom[2]).to_degrees();
        Ok(outputs([
            ("h0_n", shape.spans[0].horizontal_tension),
            ("h1_n", shape.spans[1].horizontal_tension),
            ("clamp_x_m", clamp[0]),
            ("clamp_z_m", clamp[2]),
            ("swing_deg", swing),
            ("string_n", string.force),
        ]))
    }
}

/// The cable of the two-span validation sections, as written
/// ([`two_span_cable`]).
const TWO_SPAN_CABLE: &str = r#"
id = "span-cases"
name = "Synthetic homogeneous test cable"
kind = "aaac"
source = "Synthetic test data, not a real conductor"
diameter = "28 mm"
mass_per_length = "1.6285 kg/m"
rated_tensile_strength = "120 kN"
outer = { area = "400 mm²", modulus = "86.6 GPa", thermal_expansion = 18.9e-6 }
"#;

/// The cable of the two-span validation sections (`line.span_cases`,
/// `line.broken_wire`, `line.local_wind`, `line.flexible_support`):
/// synthetic, one component.
fn two_span_cable() -> Result<ohl_cables::Cable, String> {
    toml::from_str(TWO_SPAN_CABLE).map_err(|e| e.to_string())
}

/// `loads.span_rules`: the section of `line.span_cases` (two level 300 m
/// spans, a suspension string at T2; strung at 28 kN at 15 °C) in a load
/// case with span rules (`[[case.spans]]`, load case file version 8,
/// decided 2026-11-29): the weather case still air at `temperature` with
/// `ice_load` (glaze ice) on every span, the rule `ice = 0` on the spans
/// ahead of the structure (as written, no mirror). The structure loads
/// ([`ohl_loads::structure_loads`]) at T2's string top: along the line
/// (positive ahead) and down. The same line state as `line.span_cases`
/// with span 0 iced: the case's path through the loads must give its
/// spans' tensions' difference at T2.
struct SpanRulesLoads;

impl Calculation for SpanRulesLoads {
    fn id(&self) -> &'static str {
        "loads.span_rules"
    }

    fn description(&self) -> &'static str {
        "Two level spans and a suspension string, a load case with the ice behind T2 only \
         (inputs: temperature, ice_load); outputs along_n, down_n (the load on T2)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        let line = two_span_line()?;
        let mut library = ohl_cables::Library::default();
        library
            .add_toml(
                std::path::Path::new("span-cases.ohlw"),
                &format!(
                    "format = \"ohl-wire\"\nversion = 1\n[[cable]]\n{}",
                    TWO_SPAN_CABLE
                ),
            )
            .map_err(|e| e.to_string())?;
        let mut weather = WeatherCase::still(
            "iced",
            quantity_input::<Temperature>(inputs, "temperature")?,
        );
        weather.ice_load = Some(quantity_input::<ForcePerLength>(inputs, "ice_load")?);
        let cases = ohl_loads::LoadCases::parse(
            "format = \"ohl-load-cases\"\nversion = 8\n[[case]]\nname = \"behind\"\n\
             weather = \"iced\"\nmirror = false\n[[case.spans]]\nside = \"ahead\"\nice = 0.0\n",
        )?;
        let r = ohl_loads::structure_loads(
            &line,
            &library,
            &[weather],
            &cases.cases,
            &default_fe_budget(),
        )?;
        let l = r[0]
            .loads
            .iter()
            .find(|l| l.structure == "T2" && l.point == "A1")
            .ok_or("no load at T2")?;
        Ok(outputs([("along_n", l.local[1]), ("down_n", l.local[2])]))
    }
}

/// `line.broken_wire`: the section of `line.span_cases` (two level 300 m
/// spans, dead-end wire points fixed at (0, 0, 27) and (600, 0, 27) m, a
/// suspension string from (300, 0, 30) m, 3 m, 800 N, 5e7 N; strung at
/// 28 kN at 15 °C in the blocks) in still air at `temperature`, the wire
/// of span `span` (1 or 2) broken
/// ([`ohl_line::solve::solve_section_broken`], roadmap O9). Outputs: the
/// remaining span's horizontal tension, the middle clamp's position along
/// the line and height, the string's swing along the line (positive
/// towards span 2) and force, and the load on T2 (the string's top) along
/// the line (positive towards T3) and down.
///
/// With `bundle` (the section's number of subconductors, default 1) and
/// `subconductors` (how many of them break, default all): some
/// subconductors of the bundle broken
/// ([`ohl_line::solve::solve_section_breaks`], roadmap O22 item 7); then
/// also `h_broken_n`, the tension per wire left in the broken span (0
/// with the whole phase broken); with `hanging = true` the broken
/// subconductors hanging in the spacers of the wires left
/// ([`ohl_line::solve::Break::hanging`], 2026-11-25) instead of gone.
struct BrokenWireSection;

impl Calculation for BrokenWireSection {
    fn id(&self) -> &'static str {
        "line.broken_wire"
    }

    fn description(&self) -> &'static str {
        "Two level spans and a suspension string, the wire of one span broken (inputs: \
         temperature, span 1 or 2; optional bundle and subconductors: some subconductors of a \
         bundle broken, and hanging = true: hanging in the spacers of the wires left); outputs h_n (the remaining span, per wire), h_broken_n (the broken \
         span, per wire left), clamp_x_m, clamp_z_m, swing_deg, string_n, along_n, down_n (the \
         load on the middle structure)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_line::solve::{Break, Coupling, solve_section_breaks};
        let cable = two_span_cable()?;
        let mut line = two_span_line()?;
        let span = float_input(inputs, "span")? as usize;
        if !(1..=2).contains(&span) {
            return Err("span: 1 or 2".into());
        }
        // A bundle, and how many of its subconductors break (none given:
        // one wire, the whole phase).
        let optional = |name: &str| -> Result<Option<u32>, String> {
            inputs
                .contains_key(name)
                .then(|| float_input(inputs, name).map(|x| x as u32))
                .transpose()
        };
        if let Some(bundle) = optional("bundle")? {
            line.sections[0].bundle = bundle;
        }
        let subconductors = optional("subconductors")?;
        let hanging = inputs
            .get("hanging")
            .and_then(toml::Value::as_bool)
            .unwrap_or(false);
        let case = WeatherCase::still(
            "case",
            quantity_input::<Temperature>(inputs, "temperature")?,
        );
        let shape = solve_section_breaks(
            &line,
            &line.sections[0],
            &cable,
            &case,
            &[Break {
                span: span - 1,
                subconductors,
                hanging,
            }],
            &default_fe_budget(),
            &Coupling::default(),
        )
        .map_err(|e| e.to_string())?;
        let clamp = shape.clamps[1];
        let string = shape.strings[1].first().ok_or("no string")?;
        let (top, bottom) = (string.top, string.bottom);
        let swing = (bottom[0] - top[0]).atan2(top[2] - bottom[2]).to_degrees();
        let on_t2 = shape.attachment_loads[1].iter().fold([0.0; 3], |a, l| {
            [a[0] + l.force[0], a[1] + l.force[1], a[2] + l.force[2]]
        });
        Ok(outputs([
            ("h_n", shape.spans[2 - span].horizontal_tension),
            ("h_broken_n", shape.spans[span - 1].horizontal_tension),
            ("clamp_x_m", clamp[0]),
            ("clamp_z_m", clamp[2]),
            ("swing_deg", swing),
            ("string_n", string.force),
            ("along_n", on_t2[0]),
            ("down_n", -on_t2[2]),
        ]))
    }
}

/// `line.flexible_support`: one level 300 m span of the `line.span_cases`
/// cable between wire points fixed at (0, 0, 27) and (300, 0, 27) m,
/// strung at 28 kN at 15 °C, the second on a spring of `stiffness` N/m
/// along the span (calculation level 3, the line's interface loop
/// [`ohl_line::solve::flexible::solve_line_flexible`] with its default
/// tolerances), in still air at `temperature`. Outputs: the horizontal
/// tension, the spring's move along the line (negative towards the span)
/// and the number of passes.
struct FlexibleSupport;

impl Calculation for FlexibleSupport {
    fn id(&self) -> &'static str {
        "line.flexible_support"
    }

    fn description(&self) -> &'static str {
        "One level span with one end on a spring along it, solved by the line's interface loop \
         at calculation level 3 (inputs: temperature, stiffness N/m); outputs h_n, move_m, passes"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_line::solve::flexible::{
            FlexibleOptions, LinearStructure, Structures, reference_forces, solve_line_flexible,
        };
        let cable = two_span_cable()?;
        let line = ohl_line::Line::from_json(
            r#"{
  "format": "ohl-line", "version": 6, "name": "spring", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 27], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [300, 0, 27], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "span-cases", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 28000.0, "temperature": 15.0}}]
}"#,
        )
        .map_err(|e| e.to_string())?;
        let mut library = ohl_cables::Library::default();
        library
            .add_toml(
                std::path::Path::new("span-cases.ohlw"),
                &format!(
                    "format = \"ohl-wire\"\nversion = 1\n[[cable]]\n{}",
                    TWO_SPAN_CABLE
                ),
            )
            .map_err(|e| e.to_string())?;
        if library.get(&cable.id) != Some(&cable) {
            return Err("the span-cases cable did not read".into());
        }
        let k = float_input(inputs, "stiffness")?;
        if !(k > 0.0 && k.is_finite()) {
            return Err("stiffness: a positive number of N/m".into());
        }
        let budget = default_fe_budget();
        let reference = reference_forces(&line, &library, &budget);
        let f_ref = *reference
            .forces
            .get(&("T2".to_owned(), "W1".to_owned()))
            .ok_or("no force at T2 in the stringing state")?;
        let mut flexibility = nalgebra::DMatrix::<f64>::zeros(3, 3);
        flexibility[(0, 0)] = 1.0 / k;
        let structures = Structures {
            flexible: vec![LinearStructure {
                structure: "T2".into(),
                labels: vec!["W1".into()],
                flexibility,
                reference: vec![f_ref],
                body: vec![[0.0; 3]],
                feet: Vec::new(),
                approximate: false,
                notes: Vec::new(),
            }],
            ..Structures::default()
        };
        let case = WeatherCase::still(
            "case",
            quantity_input::<Temperature>(inputs, "temperature")?,
        );
        let solved = solve_line_flexible(
            &line,
            &library,
            &case,
            &budget,
            &structures,
            &FlexibleOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        let shape = solved.sections[0].as_ref().map_err(|e| e.to_string())?;
        Ok(outputs([
            ("h_n", shape.spans[0].horizontal_tension),
            ("move_m", solved.points[0].displacement[0]),
            ("passes", solved.passes.len() as f64),
        ]))
    }
}

/// The two-span line of `line.span_cases` and `line.broken_wire`.
fn two_span_line() -> Result<ohl_line::Line, String> {
    ohl_line::Line::from_json(
        r#"{
  "format": "ohl-line", "version": 6, "name": "span cases", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 27], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 30]}],
     "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0,
                  "weight": 800.0, "stiffness": 5e7}],
     "wires": [{"label": "W1", "position": [300, 0, 27], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [600, 0, 27], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "span-cases", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 28000.0, "temperature": 15.0}}]
}"#,
    )
    .map_err(|e| e.to_string())
}

/// `line.local_wind`: one level 300 m span between wire points fixed at
/// (0, 0, 27) and (300, 0, 27) m, clipped in with an unstressed length of
/// 300.5 m at 20 °C (the cable of `line.span_cases`, its weight as its
/// data sheet gives it at 20 °C), in a case at 20 °C with wind `wind`
/// from the right and the span's local wind factor `factor`
/// ([`ohl_line::Section::wind_factors`], roadmap O15). Outputs: the
/// horizontal tension (across the load), the blowout of the span's middle
/// from vertical (degrees, to the left) and its distance off the chord.
struct LocalWindSpan;

impl Calculation for LocalWindSpan {
    fn id(&self) -> &'static str {
        "line.local_wind"
    }

    fn description(&self) -> &'static str {
        "One level span between fixed points, clipped in, in a wind case with a local wind \
         factor on the span (inputs: wind, factor); outputs h_n, blowout_deg, sag_m (in the \
         plane of the load, at mid-span)"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_line::solve::solve_section;
        let cable = two_span_cable()?;
        let mut line = ohl_line::Line::from_json(
            r#"{
  "format": "ohl-line", "version": 6, "name": "local wind", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 27], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [300, 0, 27], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "span-cases", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1}],
    "stringing": {"kind": "unstressed_lengths", "lengths": [300.5], "temperature": 20.0}}]
}"#,
        )
        .map_err(|e| e.to_string())?;
        let factor = float_input(inputs, "factor")?;
        line.sections[0].set_wind_factor(0, 0, factor);
        line.validate().map_err(|e| e.to_string())?;
        let case = WeatherCase {
            wind_pressure: quantity_input::<Stress>(inputs, "wind")?,
            ..WeatherCase::still("wind", Temperature::from_celsius(20.0))
        };
        let shape = solve_section(
            &line,
            &line.sections[0],
            &cable,
            &case,
            &default_fe_budget(),
        )
        .map_err(|e| e.to_string())?;
        let span = &shape.spans[0];
        let (a, b) = (shape.clamps[0], shape.clamps[1]);
        let off = [0, 1, 2].map(|k| span.mid_point[k] - 0.5 * (a[k] + b[k]));
        let blowout = off[1].atan2(-off[2]).to_degrees();
        let sag = off.iter().map(|x| x * x).sum::<f64>().sqrt();
        Ok(outputs([
            ("h_n", span.horizontal_tension),
            ("blowout_deg", blowout),
            ("sag_m", sag),
        ]))
    }
}

/// The number of pieces of a mesh: triangles joined through shared
/// vertices.
fn mesh_pieces(mesh: &ohl_clearance::safety_volume::Mesh) -> usize {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<usize> = (0..mesh.vertices.len()).collect();
    for t in &mesh.triangles {
        let a = root(&mut parent, t[0] as usize);
        for &k in &t[1..] {
            let b = root(&mut parent, k as usize);
            parent[b] = a;
        }
    }
    let mut roots: Vec<usize> = mesh
        .triangles
        .iter()
        .map(|t| root(&mut parent, t[0] as usize))
        .collect();
    roots.sort_unstable();
    roots.dedup();
    roots.len()
}

/// `safety_volume.mesh`: the safety volume of a straight level wire
/// along x (`length`, 30 m up, conductor radius `radius`, distance
/// `distance`, tolerance `tolerance`; `shape` `still`: the wire alone, a
/// capsule; `arc`: the swing arc of the wire turned rigidly by
/// ±`blowout_angle` about an axis `arc_radius` above it, hanging in still
/// air `still_radius` below it (optional, else `arc_radius`): a band,
/// widened by `band_margin` (optional, default 0.15 m);
/// `dead_end`: two such wires end to end with a gap of `gap` between their
/// ends, joined or not (`jumper` 1 or 0) by a jumper sagging `jumper_sag`).
/// Outputs: the mesh's open edges, whether every sampled point of the
/// exact surface is inside, its volume over the capsule's (`still`), at
/// mid-span the section's reach to the side and below the axis and the
/// least depth of its top below the axis (`arc`), the mesh's pieces
/// (`dead_end`).
struct SafetyVolumeCase;

impl Calculation for SafetyVolumeCase {
    fn id(&self) -> &'static str {
        "safety_volume.mesh"
    }

    fn description(&self) -> &'static str {
        "The safety volume of a straight wire, still, on a swing arc or at a dead end with a \
         jumper (inputs: shape, length, radius, distance, tolerance, arc_radius, still_radius, \
         blowout_angle, band_margin, gap, jumper, jumper_sag); outputs open_edges, exact_inside, \
         volume_ratio, lateral_m, below_m, top_below_m, pieces"
    }

    fn run(&self, inputs: &Inputs) -> Result<Outputs, String> {
        use ohl_clearance::positions::{Axis, PositionKind, Positions, Shape, SwingArc, WireShape};
        use ohl_clearance::rules::Requirement;
        use ohl_clearance::safety_volume::{SafetyParams, build};
        let len = |k: &str| quantity_input::<Length>(inputs, k).map(|l| l.si());
        let (l, r, d, tol) = (
            len("length")?,
            len("radius")?,
            len("distance")?,
            len("tolerance")?,
        );
        let z0 = 30.0;
        let wire = |y: f64, z: f64| ohl_clearance::Wire {
            section: "S".into(),
            span: 0,
            circuit: "c".into(),
            phase: "L1".into(),
            potential: None,
            bundle: Vec::new(),
            points: (0..=10).map(|k| [l * k as f64 / 10.0, y, z]).collect(),
            ends: Vec::new(),
            surface_radius: r,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        };
        let params = SafetyParams {
            distance: Requirement::Fixed(d),
            tolerance: tol,
            ..SafetyParams::default()
        };
        let reach = d + r;
        let budget =
            ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(600));
        match string_input(inputs, "shape")? {
            "still" => {
                let v = build(
                    &Positions::of_wires("still", vec![wire(0.0, z0)]),
                    &params,
                    &budget,
                )?;
                let m = &v.volumes[0].mesh;
                let exact = std::f64::consts::PI * reach * reach * (l + 4.0 / 3.0 * reach);
                let mut inside = true;
                for i in 0..=20 {
                    for j in 0..16 {
                        let a = std::f64::consts::TAU * f64::from(j) / 16.0;
                        let x = l * f64::from(i) / 20.0;
                        inside &= m.contains([x, reach * a.cos(), z0 + reach * a.sin()]);
                    }
                }
                Ok(outputs([
                    ("open_edges", m.open_edges() as f64),
                    ("exact_inside", f64::from(u8::from(inside))),
                    ("volume_ratio", m.volume() / exact),
                ]))
            }
            "arc" => {
                let ra = len("arc_radius")?;
                let phi = float_input(inputs, "blowout_angle")?.to_radians();
                let axis = Axis::new([0.0, 0.0, z0], [l, 0.0, z0]).ok_or("no axis")?;
                let rs = if inputs.contains_key("still_radius") {
                    len("still_radius")?
                } else {
                    ra
                };
                let turned =
                    |p: f64, r: f64| WireShape::new(wire(-r * p.sin(), z0 - r * p.cos()), &axis);
                let arc = SwingArc::with_margin(
                    axis,
                    &turned(-phi, ra),
                    &turned(0.0, rs),
                    &turned(phi, ra),
                    band_margin_input(inputs)?,
                )
                .ok_or("no arc")?;
                let mut pos = Positions::default();
                pos.cases.push("wind".into());
                let k = pos.add_span(wire(0.0, z0 - rs), axis);
                pos.add(k, 0, PositionKind::Arc, Shape::Arc(arc));
                let v = build(&pos, &params, &budget)?;
                let m = &v.volumes[0].mesh;
                // The section at mid-span: where the edges cross x = l/2.
                let (mut lateral, mut below) = (0.0f64, 0.0f64);
                let mut top = f64::INFINITY;
                let x = 0.5 * l;
                for t in &m.triangles {
                    let c = m.corners(t);
                    for e in 0..3 {
                        let (a, b) = (c[e], c[(e + 1) % 3]);
                        if (a[0] - x) * (b[0] - x) < 0.0 {
                            let s = (x - a[0]) / (b[0] - a[0]);
                            lateral = lateral.max((a[1] + s * (b[1] - a[1])).abs());
                            below = below.max(z0 - (a[2] + s * (b[2] - a[2])));
                            top = top.min(z0 - (a[2] + s * (b[2] - a[2])));
                        }
                    }
                }
                let mut inside = true;
                for k in 0..=20 {
                    let p = -phi + 2.0 * phi * f64::from(k) / 20.0;
                    inside &= m.contains([x, -(ra + reach) * p.sin(), z0 - (ra + reach) * p.cos()]);
                }
                Ok(outputs([
                    ("open_edges", m.open_edges() as f64),
                    ("exact_inside", f64::from(u8::from(inside))),
                    ("lateral_m", lateral),
                    ("below_m", below),
                    ("top_below_m", top),
                ]))
            }
            "dead_end" => {
                let gap = len("gap")?;
                let sag = len("jumper_sag")?;
                let a = wire(0.0, z0);
                let mut b = wire(0.0, z0);
                b.section = "T".into();
                for p in &mut b.points {
                    p[0] += l + gap;
                }
                let mut wires = vec![a.clone(), b];
                if float_input(inputs, "jumper")? > 0.0 {
                    wires.push(ohl_clearance::Wire {
                        section: "jumper:J".into(),
                        points: (0..=12)
                            .map(|k| {
                                let t = f64::from(k) / 12.0;
                                [l + gap * t, 0.0, z0 - 4.0 * sag * t * (1.0 - t)]
                            })
                            .collect(),
                        ..a
                    });
                }
                let v = build(&Positions::of_wires("still", wires), &params, &budget)?;
                let m = &v.volumes[0].mesh;
                Ok(outputs([
                    ("open_edges", m.open_edges() as f64),
                    ("pieces", mesh_pieces(m) as f64),
                ]))
            }
            other => Err(format!("shape \"{other}\": still, arc or dead_end")),
        }
    }
}
