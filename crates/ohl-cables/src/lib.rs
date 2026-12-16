// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Cables and conductors: properties, composite behaviour and libraries.
//!
//! A cable is made of an **outer** component (e.g. the aluminium layers of
//! an ACSR) and an optional **core** (e.g. the steel core). Each component
//! has its own area, elastic modulus and thermal expansion; the composite
//! behaviour follows from equal strain in both components:
//!
//! - axial stiffness: \\( EA = E_o A_o + E_c A_c \\)
//! - thermal expansion: \\( \alpha = (E_o A_o \alpha_o + E_c A_c \alpha_c) / EA \\)
//!
//! This is the linear-elastic model; components may also carry non-linear
//! stress-strain and creep curves (see [`mechanics`]).
//!
//! Libraries are TOML files where values carry their units:
//!
//! ```toml
//! [[cable]]
//! id = "acsr-drake-26-7"
//! name = "Drake 795 kcmil 26/7 ACSR"
//! kind = "acsr"
//! diameter = "1.108 in"
//! mass_per_length = "1.094 lbm/ft"  # 1094 lb per 1000 ft
//! rated_tensile_strength = "31200 lbf"
//! outer = { area = "0.6245 in²", modulus = "55 GPa", thermal_expansion = 23.0e-6 }
//! core = { area = "0.1019 in²", modulus = "190 GPa", thermal_expansion = 11.5e-6 }
//! ```

pub mod hot_creep;
pub mod mechanics;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use ohl_core::units::{
    Area, Force, ForcePerLength, Length, MassPerLength, ResistancePerLength, Stress, Temperature,
};
use serde::Deserialize;

/// Family of cable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CableKind {
    /// Aluminium conductor, steel reinforced.
    Acsr,
    /// Aluminium conductor, steel supported (annealed aluminium).
    Acss,
    /// All-aluminium conductor.
    Aac,
    /// All-aluminium-alloy conductor.
    Aaac,
    /// Aluminium conductor, alloy reinforced.
    Acar,
    /// Aluminium conductor, composite core.
    Accc,
    /// Optical ground wire.
    Opgw,
    /// All-dielectric self-supporting optical cable.
    Adss,
    /// Steel wire (shield wire, guy).
    Steel,
    /// Anything else.
    Other,
}

impl CableKind {
    /// Temperature coefficient of resistance at 20 °C, 1/K, of the
    /// material that carries the current: 0.00403 for aluminium and its
    /// alloys (the aluminium-conductor kinds, and OPGW, whose outer wires
    /// are aluminium alloy or aluminium-clad), 0.0045 for steel wire;
    /// `None` where the material is unknown (`other`) or there is no
    /// conductor (`adss`).
    pub fn resistance_temperature_coefficient(self) -> Option<f64> {
        match self {
            CableKind::Acsr
            | CableKind::Acss
            | CableKind::Aac
            | CableKind::Aaac
            | CableKind::Acar
            | CableKind::Accc
            | CableKind::Opgw => Some(0.00403),
            CableKind::Steel => Some(0.0045),
            CableKind::Adss | CableKind::Other => None,
        }
    }
}

/// One material component of a cable.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    /// Cross-sectional area.
    pub area: Area,
    /// Elastic (final) modulus.
    pub modulus: Stress,
    /// Linear thermal expansion coefficient, 1/K.
    pub thermal_expansion: f64,
    /// Non-linear stress-strain and creep curves (none = linear with `modulus`).
    #[serde(default)]
    pub stress_strain: Option<mechanics::StressStrainData>,
    /// Number of strands (wires) of this component, e.g. 26 for the
    /// aluminium of a 26/7 ACSR: their diameter follows from the area. Used
    /// for the fully slipped bending stiffness ([`Cable::bending_stiffness_min`]).
    #[serde(default)]
    pub strands: Option<u32>,
}

impl Component {
    /// Axial stiffness \\( E A \\).
    pub fn axial_stiffness(&self) -> Force {
        self.modulus * self.area
    }
}

/// A cable or conductor.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cable {
    /// Unique identifier within the libraries, e.g. `"acsr-drake-26-7"`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Family.
    pub kind: CableKind,
    /// Where the data comes from (data sheet, standard, …).
    #[serde(default)]
    pub source: Option<String>,
    /// Overall diameter.
    pub diameter: Length,
    /// Mass per unit length, as the data sheet gives it: per metre of
    /// unstressed cable at [`Cable::reference_temperature`].
    pub mass_per_length: MassPerLength,
    /// The data sheet's reference temperature of `mass_per_length` (wire
    /// library version 2). None: [`DEFAULT_REFERENCE_TEMPERATURE_C`].
    #[serde(default)]
    pub reference_temperature: Option<Temperature>,
    /// Rated tensile strength (RTS / RBS / UTS).
    pub rated_tensile_strength: Force,
    /// Outer component (whole cable for homogeneous cables).
    pub outer: Component,
    /// Core component, for bimetallic and composite cables.
    #[serde(default)]
    pub core: Option<Component>,
    /// Electrical and thermal data (optional).
    #[serde(default)]
    pub electrical: Option<Electrical>,
    /// How sag and tension are modelled (default: non-linear).
    #[serde(default)]
    pub model: CableModel,
    /// Linear models: the permanent stretch due to creep as an equivalent
    /// temperature increase, °C.
    #[serde(default)]
    pub creep_temperature_shift: Option<f64>,
    /// Linear model with creep proportional to tension: the creep weather
    /// case tension at which the stretch equals `creep_temperature_shift`.
    #[serde(default)]
    pub creep_shift_tension: Option<Force>,
    /// Bimetallic cables: what the outer strands do above the transition
    /// temperature. None: the line's choice (Criteria › Bimetallic
    /// conductor model, [`BimetallicModel`]), compression by default.
    #[serde(default)]
    pub bimetallic_behavior: Option<BimetallicBehavior>,
    /// `bimetallic_behavior = "compression"`: the largest virtual
    /// compressive stress of the outer strands (their actual stress × outer
    /// area / total area); default [`DEFAULT_MAX_VIRTUAL_COMPRESSION`].
    #[serde(default)]
    pub max_virtual_compression: Option<Stress>,
    /// Its law of creep at elevated temperature (`[cable.hot_creep]`,
    /// wire library version 3; roadmap O22 item 6): none — no such creep is
    /// counted. Every coefficient is the user's, from the law's `source`:
    /// no law is built in ([`hot_creep`]).
    #[serde(default)]
    pub hot_creep: Option<hot_creep::HotCreep>,
    /// The longest piece of it delivered in one length — one drum (wire
    /// library version 4, 2026-12-02): the bill of materials' drum
    /// proposal packs the sections' wires onto drums of this length
    /// (`ohl_bom`). None: no limit, nothing proposed or checked. Read by no
    /// calculation.
    #[serde(default)]
    pub max_length: Option<Length>,
}

/// The bimetallic conductor model of a line: what the outer strands of its
/// bimetallic cables do above the transition temperature, for the cables
/// whose wire library entry does not say (as older cable files): bird cage
/// (no compression) or compression up to a largest virtual stress (actual
/// stress × outer area / total area).
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BimetallicModel {
    /// Bird cage or compression (default).
    #[serde(default)]
    pub behavior: BimetallicBehavior,
    /// Compression: the largest virtual compressive stress (default
    /// [`DEFAULT_MAX_VIRTUAL_COMPRESSION`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_virtual_compression: Option<Stress>,
}

impl BimetallicModel {
    /// Whether it is the default (compression, default stress).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// `cable` as the line models it: its own behaviour when its wire
    /// library entry gives one, else this model's (borrowed when nothing
    /// changes).
    pub fn apply<'a>(&self, cable: &'a Cable) -> std::borrow::Cow<'a, Cable> {
        if cable.core.is_none() || cable.bimetallic_behavior.is_some() || self.is_default() {
            return std::borrow::Cow::Borrowed(cable);
        }
        let mut c = cable.clone();
        c.bimetallic_behavior = Some(self.behavior);
        if c.max_virtual_compression.is_none() {
            c.max_virtual_compression = self.max_virtual_compression;
        }
        std::borrow::Cow::Owned(c)
    }

    /// Checks the stress, and that the behaviour is one a line may choose
    /// (a gap type is a wire type's own property).
    pub fn validate(&self) -> Result<(), String> {
        if self.behavior == BimetallicBehavior::Gap {
            return Err(
                "bimetallic model: \"gap\" is a wire type's property (its wire file's \
                 bimetallic_behavior), not a line's choice"
                    .into(),
            );
        }
        if self
            .max_virtual_compression
            .is_some_and(|s| !(s.si().is_finite() && s.si() >= 0.0))
        {
            return Err("bimetallic model: the virtual compressive stress must be ≥ 0".into());
        }
        Ok(())
    }
}

/// What the outer strands of a bimetallic cable (e.g. aluminium over a
/// steel core) do above the transition temperature, where their larger
/// thermal expansion leaves them without tension: a property of the
/// conductor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BimetallicBehavior {
    /// The outer strands go into compression, up to the cable's
    /// `max_virtual_compression`.
    #[default]
    Compression,
    /// The outer strands take no compression (bird cage): the core
    /// carries the whole tension.
    BirdCage,
    /// A gap-type conductor (wire library version 3; roadmap O22 item 7):
    /// the outer layers slide on the core and the conductor is strung by
    /// tensioning the core alone, so the outer strands carry **nothing in
    /// the stringing state** of each section — the knee point is its
    /// stringing temperature. Above it the core alone; below it the outer
    /// strands pick up load from zero ([`mechanics::Mechanics::with_outer_offset`]).
    /// A wire type's property only: never a line's choice.
    Gap,
}

impl BimetallicBehavior {
    /// The name in the files.
    pub fn as_str(self) -> &'static str {
        match self {
            BimetallicBehavior::Compression => "compression",
            BimetallicBehavior::BirdCage => "bird_cage",
            BimetallicBehavior::Gap => "gap",
        }
    }
}

/// The bimetallic model a cable is computed with above its knee point
/// ([`Cable::bimetallic_model`]): what its results must say
/// ([`BimetallicUse::note`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BimetallicUse {
    /// The outer strands take compression without limit (the default):
    /// the composite's expansion above the knee point — the largest hot
    /// sag of the models, the lowest tension.
    Unlimited,
    /// Compression up to this virtual stress (on the total area), the
    /// core alone beyond.
    Limited(Stress),
    /// No compression: the core alone above the knee point — the smallest
    /// hot sag of the models.
    BirdCage,
    /// A gap-type conductor: the outer strands unloaded at each section's
    /// stringing state, the core alone above its stringing temperature —
    /// a smaller hot sag still, valid only for a conductor installed so.
    Gap,
}

impl BimetallicUse {
    /// Whether the hot sags of this model are the largest of the models
    /// (on the safe side for clearances): only without a limit.
    pub fn is_safe_for_sag(self) -> bool {
        self == BimetallicUse::Unlimited
    }

    /// Short name for a table cell: `compression`, `limited 20 MPa`,
    /// `bird cage`.
    pub fn label(self) -> String {
        match self {
            BimetallicUse::Unlimited => "compression".to_owned(),
            BimetallicUse::Limited(s) => format!("limited {} MPa", megapascals(s.si())),
            BimetallicUse::BirdCage => "bird cage".to_owned(),
            BimetallicUse::Gap => "gap type".to_owned(),
        }
    }

    /// What a result of wire type `wire` says of its bimetallic model;
    /// `sections`: the sections it is strung in, named after it (empty:
    /// none named). The default says itself and its bound; the two other
    /// models start with "NOT ON THE SAFE SIDE: " — their hot sag is
    /// smaller than the default's (0.12 m in 10.6 m on the benchmark span
    /// `tbbim-002` / `tbbim-003`, 300 m at 150 °C).
    pub fn note(self, wire: &str, sections: &str) -> String {
        let of = if sections.is_empty() {
            String::new()
        } else {
            format!(" ({sections})")
        };
        let model = match self {
            BimetallicUse::Unlimited => {
                return format!(
                    "wire type {wire}{of}: outer strands take compression without limit above \
                     the knee point (the default) — the largest hot sag of the models, on the \
                     safe side for clearances"
                );
            }
            BimetallicUse::Limited(s) => {
                format!("with compression limited to {} MPa", megapascals(s.si()))
            }
            BimetallicUse::BirdCage => "as a bird cage".to_owned(),
            BimetallicUse::Gap => {
                return format!(
                    "NOT ON THE SAFE SIDE: gap-type wire {wire}{of}: the outer strands taken as \
                     unloaded at each section's stringing state (the core tensioned alone), the \
                     core alone above its stringing temperature — a conductor installed otherwise \
                     sags more when hot, so its clearances can be smaller than shown; its jumpers \
                     are taken as a bird cage. Use the default model (outer strands in \
                     compression) unless it is installed as a gap type"
                );
            }
        };
        format!(
            "NOT ON THE SAFE SIDE: wire type {wire}{of} modelled {model}: above the knee point \
             its hot sag is smaller than with the outer strands in compression (0.12 m in 10.6 m \
             on the 300 m benchmark span at 150 °C), so its clearances can be smaller than \
             shown. Use the default model (outer strands in compression without limit) unless \
             tests or the maker give the compression they take"
        )
    }
}

/// A stress (Pa) in MPa as the bimetallic notes print it: three
/// significant digits at most, no trailing zeros.
pub fn megapascals(pascals: f64) -> String {
    let mpa = pascals / 1e6;
    let text = if mpa >= 100.0 {
        format!("{mpa:.0}")
    } else if mpa >= 10.0 {
        format!("{mpa:.1}")
    } else {
        format!("{mpa:.2}")
    };
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// Default largest virtual compressive stress of the outer strands, Pa:
/// 10⁷ psi (68 947.4 MPa), in practice no limit.
pub const DEFAULT_MAX_VIRTUAL_COMPRESSION: f64 = 68_947.4e6;

/// How a cable's sag and tension are modelled (the cable models of line
/// design programs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CableModel {
    /// Separate polynomials for the initial and creep behaviour of the
    /// outer and core materials ([`mechanics`]); a component without them
    /// is linear elastic, without creep.
    #[default]
    Nonlinear,
    /// Linear elastic; permanent stretch due to creep proportional to the
    /// creep weather case tension: the strain of `creep_temperature_shift`
    /// at `creep_shift_tension`, scaled by the tension.
    LinearCreepTension,
    /// Linear elastic; permanent stretch due to creep given as a temperature
    /// increase (`creep_temperature_shift`).
    LinearCreepTemperature,
}

impl CableModel {
    /// Its name in files and lists.
    pub fn as_str(self) -> &'static str {
        match self {
            CableModel::Nonlinear => "nonlinear",
            CableModel::LinearCreepTension => "linear_creep_tension",
            CableModel::LinearCreepTemperature => "linear_creep_temperature",
        }
    }
}

/// A resistance at a temperature.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResistanceAt {
    /// Conductor temperature.
    pub temperature: Temperature,
    /// Resistance per unit length.
    pub resistance: ResistancePerLength,
}

/// Electrical and thermal data of a cable (`[cable.electrical]`), linked to
/// the line's sections through their `cable`. The electrical systems
/// (voltages, phases) are part of the line, not of the cable.
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Electrical {
    /// AC resistance at one or more temperatures (linear between them; one
    /// value is scaled with the material's temperature coefficient, see
    /// [`Electrical::ac_resistance_at`]).
    #[serde(default)]
    pub ac_resistance: Vec<ResistanceAt>,
    /// DC resistance at a temperature.
    #[serde(default)]
    pub dc_resistance: Option<ResistanceAt>,
    /// Geometric mean radius (for inductance).
    #[serde(default)]
    pub geometric_mean_radius: Option<Length>,
    /// Emissivity of the surface, 0–1 (thermal rating).
    #[serde(default)]
    pub emissivity: Option<f64>,
    /// Solar absorptivity of the surface, 0–1 (thermal rating).
    #[serde(default)]
    pub solar_absorptivity: Option<f64>,
}

impl Electrical {
    /// AC resistance at `t` of a cable of kind `kind`.
    ///
    /// - Two or more given temperatures: linear through the two nearest
    ///   (extrapolated beyond them along the same line).
    /// - One given temperature \\( T_1 \\): scaled with the temperature
    ///   coefficient \\( \alpha_{20} \\) of the kind's material
    ///   ([`CableKind::resistance_temperature_coefficient`]),
    ///   \\( R(T) = R(T_1) \frac{1 + \alpha_{20}(T - 20)}{1 + \alpha_{20}(T_1 - 20)} \\);
    ///   for a kind without a known coefficient only `t` = \\( T_1 \\)
    ///   has a value (`None` elsewhere).
    /// - No data: `None`.
    pub fn ac_resistance_at(&self, t: Temperature, kind: CableKind) -> Option<ResistancePerLength> {
        let mut pts: Vec<(f64, f64)> = self
            .ac_resistance
            .iter()
            .map(|r| (r.temperature.celsius(), r.resistance.si()))
            .collect();
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let x = t.celsius();
        match pts.len() {
            0 => None,
            1 => {
                let (x1, y1) = pts[0];
                if x == x1 {
                    return Some(ResistancePerLength::from_si(y1));
                }
                let alpha = kind.resistance_temperature_coefficient()?;
                Some(ResistancePerLength::from_si(
                    y1 * (1.0 + alpha * (x - 20.0)) / (1.0 + alpha * (x1 - 20.0)),
                ))
            }
            n => {
                let k = pts.partition_point(|p| p.0 < x).clamp(1, n - 1);
                let ((x0, y0), (x1, y1)) = (pts[k - 1], pts[k]);
                Some(ResistancePerLength::from_si(
                    y0 + (y1 - y0) * (x - x0) / (x1 - x0),
                ))
            }
        }
    }

    fn validate(&self, diameter: Length) -> Result<(), String> {
        let mut temps: Vec<f64> = Vec::new();
        for r in self.ac_resistance.iter().chain(&self.dc_resistance) {
            if !(r.resistance.si().is_finite() && r.resistance.si() > 0.0) {
                return Err("resistances must be positive".into());
            }
        }
        for r in &self.ac_resistance {
            let t = r.temperature.celsius();
            if temps.iter().any(|x| (x - t).abs() < 1e-9) {
                return Err(format!("ac_resistance: temperature {t} °C given twice"));
            }
            temps.push(t);
        }
        if let Some(g) = self.geometric_mean_radius
            && !(g.si() > 0.0 && g.si() <= 0.5 * diameter.si())
        {
            return Err(format!(
                "geometric_mean_radius {:.3} mm must be positive and at most the radius",
                g.millimeters()
            ));
        }
        for (name, v) in [
            ("emissivity", self.emissivity),
            ("solar_absorptivity", self.solar_absorptivity),
        ] {
            if v.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
                return Err(format!("{name} must be between 0 and 1"));
            }
        }
        Ok(())
    }
}

impl Cable {
    fn components(&self) -> impl Iterator<Item = &Component> {
        std::iter::once(&self.outer).chain(self.core.as_ref())
    }

    /// Total cross-sectional area.
    pub fn area(&self) -> Area {
        self.components().map(|c| c.area).sum()
    }

    /// Weight per unit length under standard gravity, as the data sheet
    /// gives it: per metre of unstressed cable at
    /// [`Cable::mass_reference_temperature`]. The calculations take it at
    /// the stringing temperature ([`Cable::weight_at`]).
    pub fn weight(&self) -> ForcePerLength {
        self.mass_per_length.weight()
    }

    /// The temperature of the data sheet's mass per length: the cable's
    /// `reference_temperature`, else [`DEFAULT_REFERENCE_TEMPERATURE_C`].
    pub fn mass_reference_temperature(&self) -> Temperature {
        self.reference_temperature
            .unwrap_or_else(|| Temperature::from_celsius(DEFAULT_REFERENCE_TEMPERATURE_C))
    }

    /// The own weight per metre of unstressed cable at `temperature`: the
    /// data sheet's spread over the cable's free thermal length there,
    /// \( w_{ref}\, e^{-lpha (t - t_{ref})} \) (composite
    /// \( lpha \), the multiplicative thermal form of the linear
    /// calculations; decision 2026-10-21). The cable's mass does not
    /// change: a metre of it at a higher temperature holds less of it.
    pub fn weight_at(&self, temperature: Temperature) -> ForcePerLength {
        self.weight() * self.weight_factor_at(temperature)
    }

    /// \( e^{-lpha (t - t_{ref})} \): [`Cable::weight_at`] over the data
    /// sheet's weight.
    pub fn weight_factor_at(&self, temperature: Temperature) -> f64 {
        (-self.thermal_expansion() * (temperature - self.mass_reference_temperature()).kelvin())
            .exp()
    }

    /// The same cable with its mass per length per metre of unstressed
    /// cable at `temperature`, the mass's reference temperature then
    /// `temperature`, scaled by `factor` (the weight there over the data
    /// sheet's: [`Cable::weight_factor_at`] in the multiplicative form, the
    /// stress-strain curves' equivalent in the additive one). Applied again
    /// at the same temperature with the factor 1, it changes nothing.
    pub fn with_mass_at(&self, temperature: Temperature, factor: f64) -> Cable {
        Cable {
            mass_per_length: self.mass_per_length * factor,
            reference_temperature: Some(temperature),
            ..self.clone()
        }
    }

    /// Composite axial stiffness \\( EA = \sum E_i A_i \\).
    pub fn axial_stiffness(&self) -> Force {
        self.components().map(Component::axial_stiffness).sum()
    }

    /// Composite elastic modulus \\( EA / A \\).
    pub fn modulus(&self) -> Stress {
        Stress::from_si(self.axial_stiffness().si() / self.area().si())
    }

    /// Bending stiffness of the cable as a solid bar (strands locked
    /// together), N·m²: \\( EI_{max} = E \, \pi d^4 / 64 \\) with the
    /// composite modulus E and the overall diameter d.
    pub fn bending_stiffness_max(&self) -> f64 {
        let d = self.diameter.si();
        self.modulus().si() * std::f64::consts::PI * d.powi(4) / 64.0
    }

    /// Bending stiffness with the strands slipping on each other, each
    /// bending on its own, N·m²: \\( EI_{min} = \sum_i n_i E_i \, \pi d_i^4 / 64 \\)
    /// over the components, with \\( n_i \\) strands of diameter
    /// \\( d_i = \sqrt{4 A_i / (\pi n_i)} \\). None when a component's
    /// number of strands is not given.
    pub fn bending_stiffness_min(&self) -> Option<f64> {
        self.components()
            .map(|c| {
                let n = f64::from(c.strands?);
                let d2 = 4.0 * c.area.si() / (std::f64::consts::PI * n);
                Some(n * c.modulus.si() * std::f64::consts::PI * d2 * d2 / 64.0)
            })
            .sum()
    }

    /// Composite thermal expansion coefficient, 1/K, weighted by stiffness.
    pub fn thermal_expansion(&self) -> f64 {
        let weighted: f64 = self
            .components()
            .map(|c| c.axial_stiffness().si() * c.thermal_expansion)
            .sum();
        weighted / self.axial_stiffness().si()
    }

    /// Thermal strain of the cable without tension (a slack jumper), `dt`
    /// kelvin from the temperature where its components are unstressed. Both
    /// components share the strain and their forces balance:
    /// \\( \varepsilon = \bar\alpha\, \Delta t \\) with the composite
    /// expansion \\( \bar\alpha = \sum E_iA_i\alpha_i / \sum E_iA_i \\). Warmer,
    /// the outer strands of a bimetallic cable are pushed into compression;
    /// past their limit ([`Cable::outer_compression_limit_with_curves`], as the spans: none for a bird
    /// cage) they carry only that and the core sets the length:
    /// \\( \varepsilon = \alpha_c \Delta t + F_{lim} / E_cA_c \\).
    pub fn free_thermal_strain(&self, dt: f64) -> f64 {
        let composite = self.thermal_expansion() * dt;
        let Some(core) = &self.core else {
            return composite;
        };
        let outer_force =
            self.outer.axial_stiffness().si() * (composite - self.outer.thermal_expansion * dt);
        let limit = self.outer_compression_limit_with_curves();
        if outer_force >= -limit {
            composite
        } else {
            core.thermal_expansion * dt + limit / core.axial_stiffness().si()
        }
    }

    /// The largest compressive load of the outer strands, N, as the line
    /// sections use it: the bimetallic behaviour's limit, and the outer
    /// curves' own `max_compression` when lower (non-linear model).
    pub fn outer_compression_limit_with_curves(&self) -> f64 {
        mechanics::Mechanics::from_cable(self).map_or_else(
            |_| self.outer_compression_limit(),
            |m| m.outer_compression_limit(),
        )
    }

    /// The largest compressive load of the outer strands, N, as the
    /// cable's bimetallic behaviour says: unlimited without a core.
    pub fn outer_compression_limit(&self) -> f64 {
        if self.core.is_none() {
            return f64::INFINITY;
        }
        let virtual_stress = match self.bimetallic_behavior.unwrap_or_default() {
            // A gap type's outer strands carry no compression either.
            BimetallicBehavior::BirdCage | BimetallicBehavior::Gap => return 0.0,
            BimetallicBehavior::Compression => self
                .max_virtual_compression
                .map_or(DEFAULT_MAX_VIRTUAL_COMPRESSION, |s| s.si()),
        };
        // Virtual stress is on the total area.
        virtual_stress.abs() * self.area().si()
    }

    /// Which bimetallic model the cable is computed with above its knee
    /// point ([`BimetallicUse`]); none without a core. Taken from the
    /// limit the calculations use
    /// ([`Cable::outer_compression_limit_with_curves`]: the bimetallic
    /// behaviour's and the outer curves' own), so a cable whose curves
    /// forbid compression counts as a bird cage whatever its behaviour
    /// says. Without limit: a limit of at least ten times the rated
    /// tensile strength (the default's 10⁷ psi and anything like it; no
    /// strength given: the default's value or more).
    pub fn bimetallic_model(&self) -> Option<BimetallicUse> {
        self.core.as_ref()?;
        if self.is_gap() {
            return Some(BimetallicUse::Gap);
        }
        let limit = self.outer_compression_limit_with_curves();
        let area = self.area().si();
        let rts = self.rated_tensile_strength.si();
        let without_limit = if rts.is_finite() && rts > 0.0 {
            10.0 * rts
        } else {
            DEFAULT_MAX_VIRTUAL_COMPRESSION * area
        };
        Some(if limit <= 0.0 {
            BimetallicUse::BirdCage
        } else if limit >= without_limit {
            BimetallicUse::Unlimited
        } else {
            BimetallicUse::Limited(Stress::from_si(limit / area))
        })
    }

    /// Whether it is a gap-type conductor (`bimetallic_behavior = "gap"`,
    /// with a core).
    pub fn is_gap(&self) -> bool {
        self.core.is_some() && self.bimetallic_behavior == Some(BimetallicBehavior::Gap)
    }

    /// Checks that the data is physically plausible. Catches typos and unit
    /// mistakes in library files (e.g. mm² entered as m²).
    pub fn validate(&self) -> Result<(), CableError> {
        let error = |message: String| CableError::Invalid {
            id: self.id.clone(),
            message,
        };
        if self.bimetallic_behavior == Some(BimetallicBehavior::Gap) && self.core.is_none() {
            return Err(error(
                "bimetallic_behavior = \"gap\" needs a core (the part tensioned at stringing)"
                    .into(),
            ));
        }
        match self.model {
            CableModel::Nonlinear => {}
            CableModel::LinearCreepTemperature if self.creep_temperature_shift.is_none() => {
                return Err(error(
                    "linear_creep_temperature needs creep_temperature_shift".into(),
                ));
            }
            CableModel::LinearCreepTension
                if self.creep_temperature_shift.is_none()
                    || self.creep_shift_tension.is_none_or(|t| t.si() <= 0.0) =>
            {
                return Err(error(
                    "linear_creep_tension needs creep_temperature_shift and a positive \
                     creep_shift_tension"
                        .into(),
                ));
            }
            _ => {}
        }
        if self
            .max_virtual_compression
            .is_some_and(|s| !(s.si().is_finite() && s.si() >= 0.0))
        {
            return Err(error("max_virtual_compression must be a stress ≥ 0".into()));
        }
        if self.id.is_empty()
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(error(format!(
                "id \"{}\" must use only letters, digits, - and _",
                self.id
            )));
        }
        let positive = [
            ("diameter", self.diameter.si()),
            ("mass_per_length", self.mass_per_length.si()),
            ("rated_tensile_strength", self.rated_tensile_strength.si()),
        ];
        for (name, value) in positive {
            if !(value.is_finite() && value > 0.0) {
                return Err(error(format!("{name} must be positive, got {value}")));
            }
        }
        if let Some(e) = self
            .hot_creep
            .as_ref()
            .and_then(hot_creep::HotCreep::problem)
        {
            return Err(error(e));
        }
        if self
            .max_length
            .is_some_and(|l| !(l.si().is_finite() && l.si() > 0.0))
        {
            return Err(error("max_length must be a length above 0".into()));
        }
        if let Some(t) = self.reference_temperature
            && !(-100.0..=300.0).contains(&t.celsius())
        {
            return Err(error(format!(
                "reference_temperature = {} °C is outside -100–300 °C",
                t.celsius()
            )));
        }
        for (label, c) in [("outer", Some(&self.outer)), ("core", self.core.as_ref())] {
            let Some(c) = c else { continue };
            if !(c.area.si().is_finite() && c.area.si() > 0.0) {
                return Err(error(format!("{label}.area must be positive")));
            }
            let gpa = c.modulus.gigapascals();
            if !(1.0..=500.0).contains(&gpa) {
                return Err(error(format!(
                    "{label}.modulus = {gpa} GPa is outside 1–500 GPa (unit mistake?)"
                )));
            }
            if c.strands == Some(0) {
                return Err(error(format!("{label}.strands must be at least 1")));
            }
            if label == "core" && c.strands.is_some() != self.outer.strands.is_some() {
                return Err(error(
                    "strands: give them for the outer strands and the core, or for neither".into(),
                ));
            }
            if !(0.0..=50e-6).contains(&c.thermal_expansion) {
                return Err(error(format!(
                    "{label}.thermal_expansion = {} 1/K is outside 0–50e-6 (unit mistake?)",
                    c.thermal_expansion
                )));
            }
        }
        // A unit mistake is off by far more; a solid wire fills its circle
        // and rounded data may put it a hair over (50.3 mm² at 8.00 mm):
        // 1 % allowed (reported 2026-10-27).
        let circle = std::f64::consts::FRAC_PI_4 * self.diameter.si() * self.diameter.si();
        if self.area().si() > circle * 1.01 {
            return Err(error(format!(
                "area {:.1} mm² exceeds the area of the {:.2} mm diameter circle ({:.1} mm²)",
                self.area().square_millimeters(),
                self.diameter.millimeters(),
                circle * 1e6
            )));
        }
        if let Some(e) = &self.electrical {
            e.validate(self.diameter)
                .map_err(|m| error(format!("electrical: {m}")))?;
        }
        mechanics::Mechanics::from_cable(self)?;
        Ok(())
    }
}

/// Errors from cable data and libraries.
#[derive(Debug, Clone, PartialEq)]
pub enum CableError {
    /// A cable's data is not plausible.
    Invalid {
        /// Cable id.
        id: String,
        /// What is wrong.
        message: String,
    },
    /// A library file could not be read or parsed.
    Library {
        /// File concerned.
        path: PathBuf,
        /// What went wrong.
        message: String,
    },
}

impl fmt::Display for CableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { id, message } => write!(f, "wire type {id}: {message}"),
            Self::Library { path, message } => write!(f, "{}: {message}", path.display()),
        }
    }
}

impl std::error::Error for CableError {}

/// File extension of OpenOHL wire libraries (`*.ohlw`, "OHL wire").
///
/// The content is TOML. A dedicated extension (rather than reusing another
/// program's, e.g. another line design program's cable files) avoids confusing different formats.
pub const WIRE_FILE_EXTENSION: &str = "ohlw";

/// Value of the optional `format` header of wire libraries.
pub const WIRE_FILE_FORMAT: &str = "ohl-wire";

/// Latest wire library format version: 4 adds a cable's optional
/// `max_length` (the longest piece delivered in one length, one drum;
/// [`Cable::max_length`], 2026-12-02) — a file is of version 4 only when a
/// cable of it gives one; 3 adds a cable's optional law of
/// creep at elevated temperature (`[cable.hot_creep]`,
/// [`hot_creep::HotCreep`]; roadmap O22 item 6, 2026-11-11) and the
/// gap-type conductor (`bimetallic_behavior = "gap"`,
/// [`BimetallicBehavior::Gap`]; roadmap O22 item 7, the same raise) — a
/// file is of version 3 only when a cable of it uses one; 2 adds a cable's optional
/// `reference_temperature` (of its mass per length).
pub const WIRE_FILE_VERSION: u32 = 4;

/// The temperature of a data sheet's mass per length when the cable does
/// not give one, °C (decision 2026-10-21).
pub const DEFAULT_REFERENCE_TEMPERATURE_C: f64 = 20.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LibraryFile {
    /// `"ohl-wire"` (optional header identifying the file).
    #[serde(default)]
    format: Option<String>,
    /// Format version (optional; 1).
    #[serde(default)]
    version: Option<u32>,
}

/// A cable left out while a wire library was read ([`Library::skipped`]).
/// Shown as `wire type X left out: <reason>`, the file before it when the
/// library was read from several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The cable's id as its file gives it; none when it gives none, or
    /// not as text.
    pub id: Option<String>,
    /// The file it is in.
    pub file: PathBuf,
    /// Why it was left out: `does not read: …`, the check it fails, or
    /// its id given twice.
    pub reason: String,
    /// Whether the file is said: the library was read from several.
    several_files: bool,
}

impl fmt::Display for Skipped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.several_files {
            write!(f, "{}: ", self.file.display())?;
        }
        match &self.id {
            Some(id) => write!(f, "wire type {id} left out: {}", self.reason),
            None => write!(f, "a wire type without an id left out: {}", self.reason),
        }
    }
}

/// The cables left out, one text after another.
fn join(skipped: &[Skipped], between: &str) -> String {
    let lines: Vec<String> = skipped.iter().map(Skipped::to_string).collect();
    lines.join(between)
}

/// A set of cables loaded from library files, indexed by id.
#[derive(Debug, Clone, Default)]
pub struct Library {
    cables: BTreeMap<String, Cable>,
    /// The cables left out ([`Library::skipped`]).
    skipped: Vec<Skipped>,
    /// How many files were added.
    files: usize,
}

impl Library {
    /// Parses one library document and adds its cables, each validated.
    /// A cable that does not read or does not check, or whose id is
    /// taken, is **left out and listed** ([`Library::skipped`]), the
    /// others still added (decided 2026-10-27: what is imported is kept as
    /// it came, the rules checked afterwards; one faulty cable no longer
    /// stops a library). A file that is not a wire library is refused.
    pub fn add_toml(&mut self, path: &Path, text: &str) -> Result<(), CableError> {
        let library_error = |message: String| CableError::Library {
            path: path.to_owned(),
            message,
        };
        let mut table: toml::Table =
            toml::from_str(text).map_err(|e| library_error(e.to_string()))?;
        let cables = table.remove("cable");
        let file: LibraryFile = toml::Value::Table(table)
            .try_into()
            .map_err(|e: toml::de::Error| library_error(e.to_string()))?;
        ohl_core::files::check_header(
            file.format.as_deref(),
            file.version,
            WIRE_FILE_FORMAT,
            WIRE_FILE_VERSION,
            "wire library",
        )
        .map_err(library_error)?;
        let items = match cables {
            None => Vec::new(),
            Some(toml::Value::Array(a)) => a,
            Some(_) => return Err(library_error("cable: a list of [[cable]] tables".into())),
        };
        self.files += 1;
        for item in items {
            let id = item
                .get("id")
                .and_then(toml::Value::as_str)
                .filter(|id| !id.is_empty())
                .map(str::to_owned);
            if let Err(reason) = self.add(item) {
                self.skipped.push(Skipped {
                    id,
                    file: path.to_owned(),
                    reason,
                    several_files: false,
                });
            }
        }
        for s in &mut self.skipped {
            s.several_files = self.files > 1;
        }
        Ok(())
    }

    /// Adds one `[[cable]]`; why not when it is left out.
    fn add(&mut self, item: toml::Value) -> Result<(), String> {
        let cable: Cable = item
            .try_into()
            .map_err(|e: toml::de::Error| format!("does not read: {}", e.message()))?;
        cable.validate().map_err(|e| match e {
            CableError::Invalid { message, .. } => message,
            e => e.to_string(),
        })?;
        if self.cables.contains_key(&cable.id) {
            return Err("its id is given twice, the first kept".to_owned());
        }
        self.cables.insert(cable.id.clone(), cable);
        Ok(())
    }

    /// Checks one wire file **strictly** (an editor, a validation): as
    /// [`Library::add_toml`], but any wire type it would leave out is an
    /// error naming it — loading is tolerant, checking is not.
    pub fn check_toml(path: &Path, text: &str) -> Result<(), CableError> {
        let mut l = Self::default();
        l.add_toml(path, text)?;
        if l.skipped.is_empty() {
            Ok(())
        } else {
            Err(CableError::Library {
                path: path.to_owned(),
                message: join(&l.skipped, "; "),
            })
        }
    }

    /// The cables left out while loading, each with its reason (empty:
    /// none): not read, not checked, or an id given twice.
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }

    /// Loads a wire library file, or every `*.ohlw` file of a directory.
    pub fn load(path: &Path) -> Result<Self, CableError> {
        if path.is_dir() {
            return Self::load_dir(path);
        }
        let text = std::fs::read_to_string(path).map_err(|e| CableError::Library {
            path: path.to_owned(),
            message: e.to_string(),
        })?;
        let mut library = Self::default();
        library.add_toml(path, &text)?;
        Ok(library)
    }

    /// Loads every `*.ohlw` wire library in a directory (not recursive), in
    /// name order.
    pub fn load_dir(dir: &Path) -> Result<Self, CableError> {
        let io_error = |path: &Path, e: std::io::Error| CableError::Library {
            path: path.to_owned(),
            message: e.to_string(),
        };
        std::fs::read_dir(dir).map_err(|e| io_error(dir, e))?;
        let paths = ohl_core::files::files_with_extension(dir, WIRE_FILE_EXTENSION);
        let mut library = Self::default();
        for path in paths {
            let text = std::fs::read_to_string(&path).map_err(|e| io_error(&path, e))?;
            library.add_toml(&path, &text)?;
        }
        Ok(library)
    }

    /// Looks up a cable by id.
    pub fn get(&self, id: &str) -> Option<&Cable> {
        self.cables.get(id)
    }

    /// All cables, sorted by id.
    pub fn iter(&self) -> impl Iterator<Item = &Cable> {
        self.cables.values()
    }

    /// Number of cables.
    pub fn len(&self) -> usize {
        self.cables.len()
    }

    /// Whether the library is empty.
    pub fn is_empty(&self) -> bool {
        self.cables.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Why `text` (one wire file) is refused, or a cable of it left out
    /// (decided 2026-10-27: a faulty cable is left out and said, the file
    /// still read); none when everything loads.
    fn refused(text: &str) -> Option<String> {
        let mut l = Library::default();
        match l.add_toml(Path::new("t.ohlw"), text) {
            Err(e) => Some(e.to_string()),
            Ok(()) => (!l.skipped().is_empty()).then(|| join(l.skipped(), "; ")),
        }
    }

    fn assert_close(actual: f64, expected: f64, rel_tol: f64) {
        assert!(
            ((actual - expected) / expected).abs() <= rel_tol,
            "actual {actual}, expected {expected}"
        );
    }

    fn drake() -> Cable {
        let text = r#"
            [[cable]]
            id = "drake"
            name = "Drake"
            kind = "acsr"
            diameter = "28.14 mm"
            mass_per_length = "1.628 kg/m"
            rated_tensile_strength = "138.8 kN"
            outer = { area = "402.9 mm²", modulus = "55 GPa", thermal_expansion = 23.0e-6 }
            core = { area = "65.7 mm²", modulus = "190 GPa", thermal_expansion = 11.5e-6 }
        "#;
        let mut library = Library::default();
        library.add_toml(Path::new("t.toml"), text).unwrap();
        library.get("drake").unwrap().clone()
    }

    /// A slack cable's thermal strain uses the same outer compression limit
    /// as the spans: the curves' `max_compression = 0` makes it a bird cage
    /// when warmer (the core alone), whatever the bimetallic behaviour says.
    #[test]
    fn free_thermal_strain_takes_the_curves_compression_limit() {
        let text = r#"
            [[cable]]
            id = "nl"
            name = "non-linear, no outer compression (invented values)"
            kind = "acsr"
            diameter = "28.14 mm"
            mass_per_length = "1.628 kg/m"
            rated_tensile_strength = "138.8 kN"
            [cable.outer]
            area = "402.9 mm²"
            modulus = "55 GPa"
            thermal_expansion = 23.0e-6
            stress_strain = { stress_unit = "MPa", initial = [0.0, 300.0], final_modulus = 550.0, max_compression = 0.0 }
            [cable.core]
            area = "65.7 mm²"
            modulus = "190 GPa"
            thermal_expansion = 11.5e-6
            stress_strain = { stress_unit = "MPa", initial = [0.0, 1900.0], final_modulus = 1900.0 }
        "#;
        let mut library = Library::default();
        library.add_toml(Path::new("t.toml"), text).unwrap();
        let c = library.get("nl").unwrap();
        assert_eq!(c.outer_compression_limit_with_curves(), 0.0);
        assert!((c.free_thermal_strain(60.0) - 11.5e-6 * 60.0).abs() < 1e-15);
        // Colder: the composite expansion.
        assert!((c.free_thermal_strain(-30.0) - c.thermal_expansion() * -30.0).abs() < 1e-15);
        // The linear Drake (no curves): unlimited by default, composite.
        let d = drake();
        assert!((d.free_thermal_strain(60.0) - d.thermal_expansion() * 60.0).abs() < 1e-15);
    }

    /// Drake 26/7: as a solid bar E·πd⁴/64 with the composite modulus
    /// (~73.9 GPa); its strands slipping, Σ n·E·πdᵢ⁴/64 with 26 aluminium
    /// wires of 4.44 mm and 7 steel wires of 3.46 mm (from area and count).
    #[test]
    fn bending_stiffness_solid_and_slipped() {
        let mut c = drake();
        assert_close(c.modulus().si(), 73.93e9, 1e-3);
        assert_close(c.bending_stiffness_max(), 2275.5, 1e-3);
        assert_eq!(c.bending_stiffness_min(), None);
        c.outer.strands = Some(26);
        assert_eq!(
            c.bending_stiffness_min(),
            None,
            "the core's count is missing"
        );
        assert!(
            c.validate()
                .unwrap_err()
                .to_string()
                .contains("or for neither")
        );
        c.core.as_mut().unwrap().strands = Some(7);
        assert_close(c.bending_stiffness_min().unwrap(), 36.65, 1e-3);
        c.outer.strands = Some(0);
        assert!(c.validate().is_err());
    }

    /// A local wire library (`OHL_WIRE_DIR`) read, each cable's bending
    /// stiffness limits printed (local checks only).
    #[test]
    #[ignore = "local data"]
    fn local_library_bending_stiffness() {
        let Ok(dir) = ohl_core::env::var("OHL_WIRE_DIR") else {
            return;
        };
        let library = Library::load(Path::new(&dir)).unwrap();
        for c in library.cables.values() {
            println!(
                "{}: EI_max {:.0} N·m², 0.2× {:.0}, EI_min {}",
                c.id,
                c.bending_stiffness_max(),
                0.2 * c.bending_stiffness_max(),
                c.bending_stiffness_min()
                    .map_or("—".into(), |m| format!("{m:.1} N·m²"))
            );
        }
    }

    #[test]
    fn single_ac_resistance_scales_with_the_material() {
        let r = |t: f64, ohm_per_km: f64| ResistanceAt {
            temperature: Temperature::from_celsius(t),
            resistance: ResistancePerLength::from_ohms_per_kilometer(ohm_per_km),
        };
        let one = Electrical {
            ac_resistance: vec![r(25.0, 0.07283)],
            ..Electrical::default()
        };
        let at = |e: &Electrical, c: f64, kind: CableKind| {
            e.ac_resistance_at(Temperature::from_celsius(c), kind)
                .map(|r| r.ohms_per_kilometer())
        };
        // ACSR: aluminium's coefficient.
        let expected = 0.07283 * (1.0 + 0.00403 * 55.0) / (1.0 + 0.00403 * 5.0);
        assert!((at(&one, 75.0, CableKind::Acsr).unwrap() - expected).abs() < 1e-12);
        assert!((at(&one, 25.0, CableKind::Acsr).unwrap() - 0.07283).abs() < 1e-12);
        // Steel wire: steel's coefficient.
        let steel = 0.07283 * (1.0 + 0.0045 * 55.0) / (1.0 + 0.0045 * 5.0);
        assert!((at(&one, 75.0, CableKind::Steel).unwrap() - steel).abs() < 1e-12);
        // OPGW: aluminium's coefficient.
        assert!((at(&one, 75.0, CableKind::Opgw).unwrap() - expected).abs() < 1e-12);
        // Unknown material: only the given temperature.
        for kind in [CableKind::Other, CableKind::Adss] {
            assert!(at(&one, 75.0, kind).is_none());
            assert!((at(&one, 25.0, kind).unwrap() - 0.07283).abs() < 1e-12);
        }
        // Two values: the straight line through them, whatever the kind.
        let two = Electrical {
            ac_resistance: vec![r(25.0, 0.07283), r(75.0, 0.08688)],
            ..Electrical::default()
        };
        for kind in [CableKind::Acsr, CableKind::Other] {
            assert!((at(&two, 50.0, kind).unwrap() - 0.079855).abs() < 1e-12);
            assert!((at(&two, 100.0, kind).unwrap() - 0.093905).abs() < 1e-12);
        }
    }

    #[test]
    fn electrical_data() {
        let text = |extra: &str| {
            format!(
                r#"
                [[cable]]
                id = "aaac-551"
                name = "AAAC 551 (invented test values)"
                kind = "aaac"
                diameter = "30.5 mm"
                mass_per_length = "1.52 kg/m"
                rated_tensile_strength = "162 kN"
                outer = {{ area = "550.6 mm²", modulus = "55 GPa", thermal_expansion = 2.3e-5 }}
                [cable.electrical]
                ac_resistance = [
                    {{ temperature = "20 °C", resistance = "0.0618 Ω/km" }},
                    {{ temperature = "40 °C", resistance = "0.0661 Ω/km" }},
                ]
                dc_resistance = {{ temperature = "20 °C", resistance = "0.0605 ohm/km" }}
                geometric_mean_radius = "11.779 mm"
                emissivity = 0.6
                {extra}
                "#
            )
        };
        let mut lib = Library::default();
        lib.add_toml(Path::new("t.ohlw"), &text("solar_absorptivity = 0.5"))
            .unwrap();
        let e = lib.get("aaac-551").unwrap().electrical.clone().unwrap();
        let at = |c: f64| {
            e.ac_resistance_at(Temperature::from_celsius(c), CableKind::Aaac)
                .unwrap()
                .ohms_per_kilometer()
        };
        assert!((at(30.0) - 0.06395).abs() < 1e-12);
        // Beyond the data: the same straight line.
        assert!((at(80.0) - (0.0661 + 2.0 * 0.0043)).abs() < 1e-12);
        assert_eq!(
            e.dc_resistance.unwrap().resistance.ohms_per_kilometer(),
            0.0605
        );
        assert!((e.geometric_mean_radius.unwrap().millimeters() - 11.779).abs() < 1e-9);
        for bad in ["solar_absorptivity = 1.5", "resistivity = 3"] {
            assert!(refused(&text(bad)).is_some(), "{bad}");
        }
        // A geometric mean radius larger than the cable: a unit mistake.
        let big = text("").replace("11.779 mm", "11.779 m");
        assert!(refused(&big).is_some());
    }

    #[test]
    fn composite_properties() {
        let c = drake();
        assert_close(c.area().square_millimeters(), 468.6, 1e-12);
        // EA = 55e9·402.9e-6 + 190e9·65.7e-6 = 22.1595e6 + 12.483e6 N
        assert_close(c.axial_stiffness().newtons(), 34.6425e6, 1e-12);
        assert_close(c.modulus().gigapascals(), 34.6425e6 / 468.6e-6 / 1e9, 1e-12);
        // α = (22.1595·23.0 + 12.483·11.5) / 34.6425 · 1e-6
        assert_close(
            c.thermal_expansion(),
            (22.1595 * 23.0 + 12.483 * 11.5) / 34.6425 * 1e-6,
            1e-12,
        );
        assert_close(c.weight().newtons_per_meter(), 1.628 * 9.806_65, 1e-12);
    }

    /// The data sheet's weight at its reference temperature, taken at
    /// another (decision 2026-10-21). Hand: Drake's composite
    /// α = 1.8856e-5 /K (above); 20 °C by default, so at 10 °C a metre holds
    /// e^(10 α) = 1.000188579 of the 20 °C metre's mass; given at 40 °C,
    /// at 10 °C e^(30 α).
    #[test]
    fn weight_from_the_data_sheet_temperature() {
        let c = drake();
        let alpha = c.thermal_expansion();
        let w = 1.628 * 9.806_65;
        assert_eq!(c.reference_temperature, None);
        assert_close(c.mass_reference_temperature().celsius(), 20.0, 1e-15);
        let t10 = Temperature::from_celsius(10.0);
        assert_close(c.weight_at(t10).si(), w * (10.0 * alpha).exp(), 1e-14);
        assert_close(c.weight_factor_at(t10), 1.000_188_579, 1e-9);
        assert_close(c.weight_at(Temperature::from_celsius(20.0)).si(), w, 1e-15);
        // Given at 40 °C.
        let mut hot = drake();
        hot.reference_temperature = Some(Temperature::from_celsius(40.0));
        assert_close(hot.weight_at(t10).si(), w * (30.0 * alpha).exp(), 1e-14);
        // The cable at 10 °C: its mass there, applied again unchanged.
        let strung = c.with_mass_at(t10, c.weight_factor_at(t10));
        assert_eq!(strung.reference_temperature, Some(t10));
        assert_close(strung.weight().si(), c.weight_at(t10).si(), 1e-15);
        assert_eq!(strung.weight_factor_at(t10), 1.0);
        assert_eq!(
            strung.with_mass_at(t10, strung.weight_factor_at(t10)),
            strung
        );
        // The additive form of a linear cable: (1 + α (20 - 20)) /
        // (1 + α (10 - 20)) for the curves' reference 20 °C.
        let m = mechanics::Mechanics::from_cable(&c).unwrap();
        let additive = m
            .weight_factor(Temperature::from_celsius(20.0), t10)
            .unwrap();
        assert_close(additive, 1.0 / (1.0 - 10.0 * alpha), 1e-12);
        // The two forms differ by (α Δt)² / 2 or so, ~1e-8.
        assert!((additive - c.weight_factor_at(t10)).abs() < 1e-7);
    }

    #[test]
    fn reference_temperature_is_read_and_checked() {
        let text = |t: &str| {
            format!(
                "format = \"ohl-wire\"\nversion = 2\n[[cable]]\nid = \"c\"\nname = \"c\"\n\
                 kind = \"aaac\"\ndiameter = \"28 mm\"\nmass_per_length = \"1.6 kg/m\"\n\
                 reference_temperature = \"{t}\"\nrated_tensile_strength = \"120 kN\"\n\
                 outer = {{ area = \"400 mm²\", modulus = \"75 GPa\", thermal_expansion = 20e-6 }}\n"
            )
        };
        let mut lib = Library::default();
        lib.add_toml(Path::new("a.ohlw"), &text("15 °C")).unwrap();
        let c = lib.get("c").unwrap();
        assert_close(c.mass_reference_temperature().celsius(), 15.0, 1e-12);
        let e = refused(&text("500 °C")).unwrap();
        assert!(e.contains("reference_temperature"), "{e}");
    }

    /// A wire type's `max_length` (wire library version 4, 2026-12-02):
    /// read with its unit, checked above 0; a file without it (version 1,
    /// as the shipped ones) reads unchanged, every wire type without a
    /// limit.
    #[test]
    fn max_length_is_read_and_checked() {
        let text = |version: u32, l: &str| {
            format!(
                "format = \"ohl-wire\"\nversion = {version}\n[[cable]]\nid = \"c\"\nname = \"c\"\n\
                 kind = \"aaac\"\ndiameter = \"28 mm\"\nmass_per_length = \"1.6 kg/m\"\n\
                 {l}rated_tensile_strength = \"120 kN\"\n\
                 outer = {{ area = \"400 mm²\", modulus = \"75 GPa\", thermal_expansion = 20e-6 }}\n"
            )
        };
        let mut lib = Library::default();
        lib.add_toml(Path::new("a.ohlw"), &text(4, "max_length = \"2.5 km\"\n"))
            .unwrap();
        assert_close(lib.get("c").unwrap().max_length.unwrap().si(), 2500.0, 1e-9);
        let e = refused(&text(4, "max_length = \"0 m\"\n")).unwrap();
        assert!(e.contains("max_length"), "{e}");
        let mut old = Library::default();
        old.add_toml(Path::new("b.ohlw"), &text(1, "")).unwrap();
        assert_eq!(old.get("c").unwrap().max_length, None);
        let shipped = Library::load_dir(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap();
        assert!(shipped.iter().all(|c| c.max_length.is_none()));
    }

    #[test]
    fn homogeneous_cable_uses_outer_only() {
        let mut c = drake();
        c.core = None;
        assert_close(c.modulus().gigapascals(), 55.0, 1e-12);
        assert_close(c.thermal_expansion(), 23.0e-6, 1e-12);
    }

    #[test]
    fn validation_catches_unit_mistakes() {
        let mut c = drake();
        c.outer.modulus = Stress::from_megapascals(55.0); // MPa instead of GPa
        assert!(
            c.validate()
                .unwrap_err()
                .to_string()
                .contains("unit mistake")
        );

        let mut c = drake();
        c.outer.thermal_expansion = 23.0; // forgot the e-6
        assert!(c.validate().is_err());

        // A solid wire filling its circle, its data rounded: taken.
        let mut c = drake();
        c.core = None;
        c.diameter = Length::from_millimeters(8.0);
        c.outer.area = Area::from_square_meters(50.3e-6);
        assert!(c.validate().is_ok(), "{:?}", c.validate());

        let mut c = drake();
        c.outer.area = Area::from_square_meters(402.9e-3); // 1000x too large
        assert!(
            c.validate()
                .unwrap_err()
                .to_string()
                .contains("exceeds the area")
        );
    }

    #[test]
    fn rejects_duplicates_and_unknown_fields() {
        let one = r#"
            [[cable]]
            id = "x"
            name = "x"
            kind = "aac"
            diameter = "10 mm"
            mass_per_length = "0.2 kg/m"
            rated_tensile_strength = "10 kN"
            outer = { area = "50 mm²", modulus = "60 GPa", thermal_expansion = 23e-6 }
        "#;
        let mut library = Library::default();
        library.add_toml(Path::new("a.toml"), one).unwrap();
        // The second left out and said; the first kept.
        library.add_toml(Path::new("b.toml"), one).unwrap();
        assert!(
            library.skipped()[0].reason.contains("given twice"),
            "{:?}",
            library.skipped()
        );
        assert_eq!(
            library.skipped()[0].to_string(),
            "b.toml: wire type x left out: its id is given twice, the first kept"
        );
        assert!(library.get("x").is_some());
        let unknown = one.replace("kind = \"aac\"", "kind = \"aac\"\nunknown = 1");
        assert!(refused(&unknown).unwrap().contains("does not read"));
    }

    /// Each cable left out with its id, file and reason: an id that is the
    /// start of another is its own, one without an id says so; the file is
    /// said when the library was read from several.
    #[test]
    fn cables_left_out_keep_id_file_and_reason() {
        let one = "[[cable]]\nid = \"587-al3\"\nname = \"a\"\n\
                   [[cable]]\nid = \"587\"\nname = \"b\"\ndiameter = \"28 kg\"\n\
                   [[cable]]\nname = \"c\"\n[[cable]]\nid = 587\nname = \"d\"\n";
        let mut library = Library::default();
        library.add_toml(Path::new("one.ohlw"), one).unwrap();
        let ids: Vec<Option<&str>> = library.skipped().iter().map(|s| s.id.as_deref()).collect();
        assert_eq!(ids, [Some("587-al3"), Some("587"), None, None]);
        let of = |id: &str| {
            library
                .skipped()
                .iter()
                .find(|s| s.id.as_deref() == Some(id))
        };
        assert!(of("587").unwrap().reason.contains("unknown unit \"kg\""));
        assert!(of("587-al3").unwrap().reason.contains("missing field"));
        assert!(of("587-al").is_none());
        let said = of("587").unwrap().to_string();
        assert!(
            said.starts_with("wire type 587 left out: does not read: "),
            "{said}"
        );
        let said = library.skipped()[2].to_string();
        assert!(
            said.starts_with("a wire type without an id left out: does not read: "),
            "{said}"
        );
        // A second file, though nothing of it is left out: which file now
        // matters.
        library
            .add_toml(Path::new("two.ohlw"), "format = \"ohl-wire\"\n")
            .unwrap();
        let s = &library.skipped()[1];
        assert_eq!(s.file, Path::new("one.ohlw"));
        assert!(
            s.to_string()
                .starts_with("one.ohlw: wire type 587 left out: "),
            "{s}"
        );
        // A check, strict, names each once.
        let e = Library::check_toml(Path::new("one.ohlw"), one)
            .unwrap_err()
            .to_string();
        assert_eq!(e.matches("one.ohlw").count(), 1, "{e}");
        assert!(e.contains("; wire type 587 left out: "), "{e}");
    }

    #[test]
    fn template_and_documented_example_load() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let template =
            std::fs::read_to_string(root.join("libraries/cables/TEMPLATE.ohlw.example")).unwrap();
        let mut library = Library::default();
        library
            .add_toml(Path::new("TEMPLATE.ohlw.example"), &template)
            .unwrap();
        let cable = library.get("acsr-example-26-7").unwrap();
        assert!(cable.outer.stress_strain.is_some());
        // The minimal example of docs/user-guide/wire-library.md.
        let doc = std::fs::read_to_string(root.join("docs/user-guide/wire-library.md")).unwrap();
        let start = doc.find("## Minimal example").unwrap();
        let block = &doc[start..];
        let code = &block[block.find("```toml\n").unwrap() + 8..];
        let code = &code[..code.find("```").unwrap()];
        Library::default()
            .add_toml(Path::new("doc.ohlw"), code)
            .unwrap();
    }

    #[test]
    fn rejects_bad_ids_and_formats() {
        let ok = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables/acsr-examples.ohlw"),
        )
        .unwrap();
        let bad_id = ok.replace("id = \"acsr-drake-26-7\"", "id = \"acsr drake\"");
        assert!(refused(&bad_id).unwrap().contains("letters, digits"));
        let bad_format = ok.replace("format = \"ohl-wire\"", "format = \"something-else\"");
        assert!(
            Library::default()
                .add_toml(Path::new("b.ohlw"), &bad_format)
                .is_err()
        );
        let future = ok.replace("version = 1", "version = 99");
        assert!(
            Library::default()
                .add_toml(Path::new("c.ohlw"), &future)
                .unwrap_err()
                .to_string()
                .contains("newer")
        );
    }

    #[test]
    fn repository_libraries_are_valid() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
        let library = Library::load_dir(&dir).unwrap();
        assert!(!library.is_empty());
        for cable in library.iter() {
            assert!(cable.source.is_some(), "cable {} has no source", cable.id);
        }
    }
}
