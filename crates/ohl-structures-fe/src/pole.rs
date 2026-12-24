// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Poles (`*.ohlp`, one pole per file) and the pole check.
//!
//! A pole is a tapered shaft: its diameter (or circumference) at the
//! ground line and at the top, the length above ground being `length −
//! embedment`. Its strength is the user's data: for wood the fibre stress
//! (the section modulus πD³/32 at each height gives the moment capacity),
//! for steel and concrete the moment capacity at the ground line, or a
//! table of capacities by height.
//!
//! ```toml
//! format = "ohl-pole"
//! version = 1
//! id = "wood-14m"
//! name = "Wood pole 14 m (invented)"
//! material = "wood"              # wood | steel | concrete | other
//! length = "14 m"
//! embedment = "2 m"
//! top_diameter = "190 mm"        # or top_circumference
//! ground_diameter = "290 mm"     # or ground_circumference (ground line)
//! wall = "6 mm"                  # or "solid"; optional (none: solid)
//! fibre_stress = "55 MPa"        # wood: moment capacity from the taper
//! # yield = "345 MPa"            # steel, hollow, no capacity given: the
//! #                              #   shaft checked by its `code`
//! # bend_radius = "20 mm"        # a polygon's inside bend radius (none: sharp)
//! # code = "sia263-2013"         # the steel shaft's code: asce48-19 (default)
//! #                              #   or sia263-2013
//! # strength_class = "C24"       # wood, solid, no capacity: SIA 265
//! # moisture_class = 3           #   (its classes; no moisture class: the safe one)
//! moment_capacity = "180 kN m"   # or: at the ground line (less above, with the taper)
//! elasticity = "11 GPa"          # optional: P-Delta amplification
//! density = "650 kg/m3"          # optional: the pole's weight (P-Delta)
//! drag = 1.0                     # shape factor on the wind pressure (none:
//!                                #   the wind standard's, round 1.2,
//!                                #   polygon 2.1 / cos(π/n) by SIA 261,
//!                                #   [`PoleDrag::new`])
//!
//! [[capacity]]                   # or: moment capacity by height
//! height = "0 m"
//! moment = "180 kN m"
//! ```
//!
//! **In the structure file**: a structure may describe its pole itself
//! (`[pole]`, [`ohl_structures::pole`]): its outline by height, round or
//! polygonal, and the same level 3 fields. [`structure_pole`] reads
//! either into the same [`Pole`] ([`Pole::from_inline`]); a two-height
//! outline from the ground line gives exactly the `.ohlp` taper.
//!
//! **Check** ([`check_pole`]): at heights from the ground line to the top,
//! the bending moment of the factored loads above (r × F about the pole
//! axis, both directions, their resultant) plus the wind on the pole
//! (pressure × drag × diameter, integrated over the taper; no drag given:
//! [`Pole::drag_factor`]), and what the pole's bending under its vertical
//! loads adds at that height (P-Delta: the end moments of a tapered frame
//! model of the pole, [`solve`](mod@crate::solve); never less than without
//! it), against the strength factor times the capacity there. Usage: the
//! largest ratio.
//!
//! **By a design code** (2026-12-22, roadmap O4 stage 3): a hollow steel
//! shaft with its yield stress, or a solid wood pole with its strength
//! class, and no capacity given, is checked by the method of a design code
//! ([`Pole::code_method`]). This crate holds no rule of one: it works out
//! the axial force, the second-order moment and shear and the torsion at the
//! same heights ([`pole_demand`]) and hands them, every load case at once,
//! to a [`ShaftCode`] ([`check_pole_cases`]) — the bundled plugins, run by
//! `ohl-member-check`. No answer: not checked, never a pass.

use std::path::Path;

use ohl_core::budget::Budget;
use ohl_core::units::{Density, Length, Stress};
use ohl_sections::SectionLibrary;
use ohl_structures::{InlinePole, PoleRef, PoleWall, StructureType};
use serde::Deserialize;

use crate::model::{Analysis, Member, MemberKind, Model, NodalLoad, Node, Section};
use crate::solve::{FeError, Loads, Options, solve};
use crate::units::Moment;
use crate::wind_law::WindSource;

/// `format` of a pole file.
pub const POLE_FILE_FORMAT: &str = "ohl-pole";
/// Newest format version read.
pub const POLE_FILE_VERSION: u32 = 1;
/// File extension of poles.
pub const POLE_FILE_EXTENSION: &str = "ohlp";

/// Pole material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoleMaterial {
    /// Wood: capacity from the fibre stress and the taper.
    Wood,
    /// Steel.
    Steel,
    /// Concrete.
    Concrete,
    /// Anything else.
    Other,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapacityFile {
    height: Length,
    moment: Moment,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PoleFile {
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    version: Option<u32>,
    id: String,
    #[serde(default)]
    name: String,
    material: PoleMaterial,
    #[serde(default)]
    source: Option<String>,
    length: Length,
    #[serde(default)]
    embedment: Length,
    #[serde(default)]
    top_diameter: Option<Length>,
    #[serde(default)]
    top_circumference: Option<Length>,
    #[serde(default)]
    ground_diameter: Option<Length>,
    #[serde(default)]
    ground_circumference: Option<Length>,
    #[serde(default)]
    wall: Option<PoleWall>,
    #[serde(default)]
    fibre_stress: Option<Stress>,
    #[serde(default, rename = "yield")]
    yield_strength: Option<Stress>,
    #[serde(default)]
    bend_radius: Option<Length>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    strength_class: Option<String>,
    #[serde(default)]
    moisture_class: Option<u8>,
    #[serde(default)]
    moment_capacity: Option<Moment>,
    #[serde(default)]
    elasticity: Option<Stress>,
    #[serde(default)]
    density: Density,
    #[serde(default)]
    drag: Option<f64>,
    #[serde(rename = "capacity", default)]
    capacity: Vec<CapacityFile>,
}

/// A pole's shape factor on the wind pressure: the value given (none:
/// not given) and the value the check takes ([`PoleDrag::new`]), with
/// where it comes from.
#[derive(Clone, PartialEq)]
pub struct PoleDrag {
    /// As given in the pole's file (none: not given).
    pub given: Option<f64>,
    /// As taken by the check: the value given; none given, the wind
    /// standard's coefficient of the shaft ([`Pole::drag_factor`]); 1
    /// without the standard's values ([`PoleDrag::missing`]).
    pub taken: f64,
    /// The value taken in words for the results ([`Pole::drag_text`]).
    words: String,
    /// Why the standard's value is missing where none is given.
    missing: Option<String>,
}

impl PoleDrag {
    /// The drag of a shaft of `sides` (none: round) with `given`; none
    /// given, of the wind standard's `values`
    /// ([`WindValues::shaft_drag`](crate::wind_law::WindValues::shaft_drag)):
    /// a round shaft's coefficient on its diameter; a polygonal shaft's on
    /// its width across the corners (help review 2026-12-08, question 37),
    /// so the same force per metre as the member wind of the same shape.
    /// Without values: 1, said NOT ON THE SAFE SIDE with why.
    pub fn new(given: Option<f64>, sides: Option<u32>, values: WindSource) -> Self {
        let (taken, words, missing) = match (given, values) {
            (Some(d), _) => (d, format!("{d}"), None),
            (None, Ok(v)) => {
                let taken = v.shaft_drag(sides);
                let words = match sides {
                    None => format!(
                        "{} (none given: {} {})",
                        v.round_shaft.coefficient, v.standard, v.round_shaft.source
                    ),
                    Some(n) => {
                        let c = v.polygonal_shaft.coefficient;
                        format!(
                            "{taken:.3} (none given: a polygon of {n} sides takes the member \
                             wind's {c} — {} {} — on its width across the corners, {c} / \
                             cos(180°/{n}) on the diameter across flats)",
                            v.standard, v.polygonal_shaft.source
                        )
                    }
                };
                (taken, words, None)
            }
            (None, Err(why)) => (
                1.0,
                format!(
                    "1 (none given, and the wind standard's coefficient is missing: {why}; NOT ON \
                     THE SAFE SIDE)"
                ),
                Some(why.to_owned()),
            ),
        };
        Self {
            given,
            taken,
            words,
            missing,
        }
    }

    /// Why the wind standard's coefficient is missing where the pole gives
    /// none: the factor 1 is then taken, which is not on the safe side
    /// (none: a value given, or the standard's).
    pub fn missing(&self) -> Option<&str> {
        self.missing.as_deref()
    }
}

/// Why a pole read alone has no standard's drag yet
/// ([`Pole::with_wind_values`]).
const NOT_ASKED: &str = "the pole was read without the wind standard's values";

/// Written as the factor taken alone, as the pole's drag was before the
/// value given was kept apart: a reference state's fingerprint hashes the
/// pole written out, so a pole whose drag is given (or whose factor is
/// unchanged) keeps its fingerprint, and one whose factor changed gets
/// another.
impl std::fmt::Debug for PoleDrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.taken, f)
    }
}

/// A pole, SI units.
#[derive(Debug, Clone, PartialEq)]
pub struct Pole {
    /// Unique id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Material.
    pub material: PoleMaterial,
    /// Where the data comes from.
    pub source: Option<String>,
    /// Total length, m.
    pub length: f64,
    /// Depth in the ground, m.
    pub embedment: f64,
    /// Diameter at the top, m.
    pub top_diameter: f64,
    /// Diameter at the ground line, m.
    pub ground_diameter: f64,
    /// Wall thickness of a hollow pole, m (none: solid).
    pub wall: Option<f64>,
    /// Wood: fibre stress, Pa.
    pub fibre_stress: Option<f64>,
    /// Steel: specified minimum yield stress, Pa — a hollow steel shaft
    /// without a given capacity is checked by its [`Pole::code`].
    pub yield_strength: Option<f64>,
    /// Inside bend radius of a polygonal shaft, m (none: sharp corners).
    pub bend_radius: Option<f64>,
    /// The code a hollow steel shaft is checked by ([`PoleCode`]).
    pub code: PoleCode,
    /// Wood: the strength class as its code names it (e.g. "C24") — a
    /// solid wood pole with it and no capacity given is checked by the
    /// timber code ([`WOOD_METHOD`]), which says when it does not know it.
    pub strength_class: Option<String>,
    /// Its moisture class as its code numbers them (none: the code takes
    /// the one on the safe side for a pole outdoors, and says so).
    pub moisture_class: Option<u8>,
    /// Moment capacity at the ground line, N·m.
    pub moment_capacity: Option<f64>,
    /// Moment capacity by height above ground: (m, N·m), rising heights.
    pub capacity: Vec<(f64, f64)>,
    /// Young's modulus, Pa (none: no P-Delta).
    pub elasticity: Option<f64>,
    /// Density, kg/m³.
    pub density: f64,
    /// Shape factor on the wind pressure: as given and as taken (see
    /// [`Pole::drag_factor`]).
    pub drag: PoleDrag,
    /// A regular polygon's number of sides (none: round); its diameters
    /// are across flats.
    pub sides: Option<u32>,
    /// The diameter by height above ground (m, m), rising heights, when
    /// it is not the linear taper from the ground line to the top (empty:
    /// that taper).
    pub profile: Vec<(f64, f64)>,
}

/// The code a hollow steel shaft without a given capacity is checked by
/// (`code` in a pole file or `[pole]`; decided 2026-11-03). Its check is a
/// bundled plugin's method since 2026-12-22 ([`ShaftCode`]); the name in
/// the files is the method's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PoleCode {
    /// ASCE/SEI 48-19 (`"asce48-19"`, the default).
    #[default]
    Asce48,
    /// SIA 263:2013 (`"sia263-2013"`).
    Sia263,
}

/// The method a solid wood pole with a strength class is checked by.
pub const WOOD_METHOD: &str = "sia265-2012";

impl PoleCode {
    /// Every code, the default first.
    pub const ALL: [Self; 2] = [Self::Asce48, Self::Sia263];

    /// Its name in files, and the name of its method.
    pub fn name(self) -> &'static str {
        match self {
            Self::Asce48 => "asce48-19",
            Self::Sia263 => "sia263-2013",
        }
    }

    /// The code of a name (none: the default).
    pub fn parse(name: Option<&str>) -> Result<Self, String> {
        let Some(name) = name.map(str::trim) else {
            return Ok(Self::default());
        };
        Self::ALL
            .into_iter()
            .find(|c| c.name() == name)
            .ok_or_else(|| {
                format!(
                    "code \"{name}\": {} (default) or {}",
                    Self::Asce48.name(),
                    Self::Sia263.name()
                )
            })
    }
}

impl Pole {
    /// The pole with the wind standard's drag where it gives none
    /// ([`PoleDrag::new`]).
    pub fn with_wind_values(mut self, values: WindSource) -> Self {
        self.drag = PoleDrag::new(self.drag.given, self.sides, values);
        self
    }

    /// Parses and checks a pole file's text. Its drag is the one given;
    /// none given, the wind standard's comes by [`Pole::with_wind_values`]
    /// ([`structure_pole`] does it) — without it 1, said NOT ON THE SAFE
    /// SIDE.
    pub fn parse(text: &str) -> Result<Self, String> {
        let f: PoleFile = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            f.format.as_deref(),
            f.version,
            POLE_FILE_FORMAT,
            POLE_FILE_VERSION,
            "pole",
        )?;
        let pi = std::f64::consts::PI;
        let diameter = |d: Option<Length>, c: Option<Length>, what: &str| match (d, c) {
            (Some(d), None) => Ok(d.si()),
            (None, Some(c)) => Ok(c.si() / pi),
            _ => Err(format!(
                "pole {}: give {what}_diameter or {what}_circumference",
                f.id
            )),
        };
        let pole = Pole {
            top_diameter: diameter(f.top_diameter, f.top_circumference, "top")?,
            ground_diameter: diameter(f.ground_diameter, f.ground_circumference, "ground")?,
            id: f.id,
            name: f.name,
            material: f.material,
            source: f.source,
            length: f.length.si(),
            embedment: f.embedment.si(),
            wall: f.wall.and_then(PoleWall::thickness).map(|w| w.si()),
            fibre_stress: f.fibre_stress.map(|s| s.si()),
            yield_strength: f.yield_strength.map(|s| s.si()),
            bend_radius: f.bend_radius.map(|l| l.si()),
            code: PoleCode::parse(f.code.as_deref()).map_err(|e| format!("pole: {e}"))?,
            strength_class: f.strength_class.clone(),
            moisture_class: f.moisture_class,
            moment_capacity: f.moment_capacity.map(|m| m.0),
            capacity: f
                .capacity
                .iter()
                .map(|c| (c.height.si(), c.moment.0))
                .collect(),
            elasticity: f.elasticity.map(|e| e.si()),
            density: f.density.si(),
            drag: PoleDrag::new(f.drag, None, Err(NOT_ASKED)),
            sides: None,
            profile: Vec::new(),
        };
        pole.check()?;
        Ok(pole)
    }

    /// The pole a structure file describes (`[pole]`), its id `id`: the
    /// outline's heights above the feet (`foot`, local z) give the
    /// diameters by height above the ground line; the level 3 fields read
    /// as in a `.ohlp` file. A `section` of `library` (a polygonal or
    /// circular hollow section) gives the wall (unless `wall` is typed: a
    /// thickness, or solid), and its material the elasticity and density
    /// not given. Checked as a `.ohlp` pole.
    pub fn from_inline(
        id: &str,
        name: &str,
        p: &InlinePole,
        foot: f64,
        library: &SectionLibrary,
    ) -> Result<Self, String> {
        let bad = |m: String| format!("pole of {id}: {m}");
        let missing = p.missing_for_design();
        if !missing.is_empty() {
            return Err(bad(format!("not complete: {}", missing.join("; "))));
        }
        let rings: Vec<(f64, f64)> = p.rings().iter().map(|(z, d)| (z - foot, *d)).collect();
        if rings[0].0 < -1e-3 {
            return Err(bad("the outline starts below the feet".into()));
        }
        let (first, last) = (rings[0], rings[rings.len() - 1]);
        let height = last.0;
        let ground = p.diameter_at(foot).expect("an outline");
        // The plain taper from the ground line: no profile (the .ohlp
        // formula); anything else by height.
        let profile = if rings.len() == 2 && first.0.abs() < 1e-9 {
            Vec::new()
        } else {
            rings.clone()
        };
        let material: PoleMaterial = toml::Value::String(p.material.clone().unwrap_or_default())
            .try_into()
            .map_err(|e: toml::de::Error| bad(e.message().to_owned()))?;
        let (mut wall, mut elasticity, mut density) = (
            p.wall.and_then(PoleWall::thickness).map(|w| w.si()),
            p.elasticity.map(|e| e.si()),
            p.density.map(|d| d.si()),
        );
        let mut yield_strength = None;
        if let Some(sid) = &p.section {
            let s = library.section(sid).ok_or_else(|| {
                bad(format!(
                    "cross-section {sid} is not in the cross-section library"
                ))
            })?;
            let t = match (&s.shape, p.polygon_sides()) {
                (ohl_sections::Shape::PolygonalHollow { sides, t, .. }, Some(n)) if *sides == n => {
                    *t
                }
                (ohl_sections::Shape::CircularHollow { t, .. }, None) => *t,
                _ => {
                    return Err(bad(format!(
                        "section {sid} is not a hollow section of the pole's shape"
                    )));
                }
            };
            // A typed wall (a thickness or solid) wins over the section.
            if p.wall.is_none() {
                wall = Some(t);
            }
            if let Some(m) = library.material_of(s) {
                elasticity = elasticity.or(Some(m.elasticity));
                density = density.or(Some(m.density));
                yield_strength = m.yield_strength;
            }
        }
        let moment_capacity = match &p.moment_capacity {
            Some(v) => Some(
                v.clone()
                    .try_into::<Moment>()
                    .map_err(|e| bad(format!("moment_capacity: {}", e.message())))?
                    .0,
            ),
            None => None,
        };
        let capacity = p
            .capacity
            .iter()
            .map(|t| {
                toml::Value::Table(t.clone())
                    .try_into::<CapacityFile>()
                    .map(|c| (c.height.si(), c.moment.0))
                    .map_err(|e| bad(format!("capacity: {}", e.message())))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let embedment = p.embedment.map_or(0.0, |e| e.si());
        let pole = Pole {
            id: id.to_owned(),
            name: name.to_owned(),
            material,
            source: None,
            length: height + embedment,
            embedment,
            top_diameter: last.1,
            ground_diameter: ground,
            wall,
            fibre_stress: p.fibre_stress.map(|s| s.si()),
            yield_strength: p.yield_strength.map(|s| s.si()).or(yield_strength),
            bend_radius: p.bend_radius.map(|l| l.si()),
            code: PoleCode::parse(p.code.as_deref()).map_err(bad)?,
            strength_class: p.strength_class.clone(),
            moisture_class: p.moisture_class,
            moment_capacity,
            capacity,
            elasticity,
            density: density.unwrap_or(0.0),
            drag: PoleDrag::new(p.drag, p.polygon_sides(), Err(NOT_ASKED)),
            sides: p.polygon_sides(),
            profile,
        };
        pole.check()?;
        Ok(pole)
    }

    /// Reads a pole file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Plausibility checks.
    pub fn check(&self) -> Result<(), String> {
        let id = &self.id;
        if !(self.length > 0.0 && self.embedment >= 0.0 && self.embedment < self.length) {
            return Err(format!(
                "pole {id}: length above 0, embedment from 0 to below the length"
            ));
        }
        if !(self.top_diameter > 0.0 && self.ground_diameter > 0.0) {
            return Err(format!("pole {id}: diameters must be above 0"));
        }
        if self
            .wall
            .is_some_and(|w| !(w > 0.0 && 2.0 * w < self.top_diameter.min(self.ground_diameter)))
        {
            return Err(format!(
                "pole {id}: wall above 0 and below half the diameter"
            ));
        }
        let positive = [self.fibre_stress, self.moment_capacity, self.elasticity]
            .into_iter()
            .flatten()
            .chain(self.capacity.iter().map(|c| c.1))
            .all(|x| x > 0.0);
        if !positive
            || self.drag.taken.is_nan()
            || self.drag.taken < 0.0
            || self.density.is_nan()
            || self.density < 0.0
        {
            return Err(format!(
                "pole {id}: stresses, capacities above 0; drag and density 0 or more"
            ));
        }
        if self
            .capacity
            .windows(2)
            .any(|w| w[1].0.is_nan() || w[1].0 <= w[0].0)
        {
            return Err(format!("pole {id}: capacity heights must rise"));
        }
        if self.fibre_stress.is_none()
            && self.moment_capacity.is_none()
            && self.capacity.is_empty()
            && !self.by_code()
            && !self.by_timber_code()
        {
            return Err(format!(
                "pole {id}: give fibre_stress, moment_capacity or [[capacity]], for a hollow \
                 steel shaft its yield, or for a wood pole its strength_class"
            ));
        }
        Ok(())
    }

    /// The method of a design code the shaft is checked by, by its name in
    /// the files (none: a capacity of its own is given): the steel code
    /// ([`Pole::by_code`]) or the timber code ([`Pole::by_timber_code`]).
    pub fn code_method(&self) -> Option<&'static str> {
        if self.by_code() {
            Some(self.code.name())
        } else if self.by_timber_code() {
            Some(WOOD_METHOD)
        } else {
            None
        }
    }

    /// Whether the shaft is checked by a steel code ([`Pole::code`]):
    /// steel, hollow, its yield stress given, no capacity given (a given
    /// capacity — a table, a ground-line moment, a fibre stress — is used
    /// as before).
    pub fn by_code(&self) -> bool {
        self.material == PoleMaterial::Steel
            && self.yield_strength.is_some()
            && self.wall.is_some()
            && self.capacity.is_empty()
            && self.moment_capacity.is_none()
            && self.fibre_stress.is_none()
    }

    /// Whether the pole is checked by the timber code ([`WOOD_METHOD`]):
    /// wood, solid, its strength class given, no capacity given.
    pub fn by_timber_code(&self) -> bool {
        self.material == PoleMaterial::Wood
            && self.wall.is_none()
            && self.strength_class.is_some()
            && self.capacity.is_empty()
            && self.moment_capacity.is_none()
            && self.fibre_stress.is_none()
    }

    /// Height above ground, m.
    pub fn height(&self) -> f64 {
        self.length - self.embedment
    }

    /// The shape factor on the wind pressure the check takes (help review
    /// 2026-12-06, question 31): the `drag` given; none given, the wind
    /// standard's (SIA 261:2014 by the bundled plugin `sia263`) — a round
    /// shaft the largest coefficient of smooth and slightly rough bars and
    /// tubes, as the member wind takes it (on the safe side: the check's
    /// pressure is factored and the surface's roughness not known, so the
    /// table's lower values are not taken), a polygonal shaft, which the
    /// standard does not cover, the member wind's polygonal tube on its
    /// width across the corners (assumed, conservative; before 2026-12-08,
    /// 1, said not on the safe side). [`PoleDrag::new`].
    pub fn drag_factor(&self) -> f64 {
        self.drag.taken
    }

    /// The drag factor taken, in words for the results: the value and,
    /// when none was given, where it comes from.
    pub fn drag_text(&self) -> &str {
        &self.drag.words
    }

    /// The shaft's perimeter at height `h` above ground, m: π D round; a
    /// regular polygon of `sides`, its diameter across flats, n · D ·
    /// tan(π / n) (larger than π D by its corners).
    pub fn perimeter_at(&self, h: f64) -> f64 {
        let d = self.diameter_at(h);
        match self.sides.filter(|n| *n >= 3) {
            Some(n) => {
                let n = f64::from(n);
                n * d * (std::f64::consts::PI / n).tan()
            }
            None => std::f64::consts::PI * d,
        }
    }

    /// Diameter at height `h` above ground, m (linear taper, or the
    /// profile: linear between its heights, held beyond them).
    pub fn diameter_at(&self, h: f64) -> f64 {
        if let (Some(first), Some(last)) = (self.profile.first(), self.profile.last()) {
            if h <= first.0 {
                return first.1;
            }
            if h >= last.0 {
                return last.1;
            }
            for w in self.profile.windows(2) {
                if h <= w[1].0 {
                    let t = (h - w[0].0) / (w[1].0 - w[0].0);
                    return w[0].1 + (w[1].1 - w[0].1) * t;
                }
            }
        }
        let t = (h / self.height()).clamp(0.0, 1.0);
        self.ground_diameter + (self.top_diameter - self.ground_diameter) * t
    }

    /// Moment capacity at height `h`, N·m: the table (linear, held beyond
    /// its ends), else the fibre stress × πD³/32, else the ground-line
    /// capacity in the ratio of the elastic section moduli, never above it
    /// (2026-12-21; before, the same at every height, not on the safe side
    /// for a tapered shaft). Without a wall the modulus is a solid's, which
    /// falls faster than a hollow shaft's: on the safe side.
    pub fn capacity_at(&self, h: f64) -> f64 {
        if let (Some(first), Some(last)) = (self.capacity.first(), self.capacity.last()) {
            if h <= first.0 {
                return first.1;
            }
            if h >= last.0 {
                return last.1;
            }
            for w in self.capacity.windows(2) {
                if h <= w[1].0 {
                    let t = (h - w[0].0) / (w[1].0 - w[0].0);
                    return w[0].1 + (w[1].1 - w[0].1) * t;
                }
            }
        }
        if let Some(f) = self.fibre_stress {
            let d = self.diameter_at(h);
            return f * self.modulus(d);
        }
        self.moment_capacity.map_or(f64::INFINITY, |m| {
            let ground = self.modulus(self.diameter_at(0.0));
            m * (self.modulus(self.diameter_at(h)) / ground).min(1.0)
        })
    }

    /// Elastic section modulus at diameter `d`, m³: a polygon's farthest
    /// fibre is a corner (the smaller of its moduli).
    fn modulus(&self, d: f64) -> f64 {
        let i = self.second_moment(d);
        match self.sides {
            Some(n) => i / (d / 2.0 / (std::f64::consts::PI / f64::from(n)).cos()),
            None => i / (d / 2.0),
        }
    }

    /// Second moment of area at diameter `d`, m⁴ (a regular polygon: the
    /// same about every axis through its centre, A·(12 r² + a²)/48 for
    /// inradius r and side a).
    pub(crate) fn second_moment(&self, d: f64) -> f64 {
        match self.wall {
            Some(t) => self.solid_second_moment(d) - self.solid_second_moment(d - 2.0 * t),
            None => self.solid_second_moment(d),
        }
    }

    fn solid_second_moment(&self, d: f64) -> f64 {
        match self.sides {
            Some(n) => {
                let (r, tan) = (d / 2.0, (std::f64::consts::PI / f64::from(n)).tan());
                let a = f64::from(n) * r * r * tan;
                a * r * r * (3.0 + tan * tan) / 12.0
            }
            None => std::f64::consts::PI / 64.0 * d.powi(4),
        }
    }

    /// The shaft's cross-section area at height `h`, m²: a hollow shaft's
    /// wall, a solid one's whole section.
    fn section_area(&self, h: f64) -> f64 {
        self.area(self.diameter_at(h))
    }

    /// Area at diameter `d`, m².
    pub(crate) fn area(&self, d: f64) -> f64 {
        match self.wall {
            Some(t) => self.solid_area(d) - self.solid_area(d - 2.0 * t),
            None => self.solid_area(d),
        }
    }

    fn solid_area(&self, d: f64) -> f64 {
        match self.sides {
            Some(n) => {
                let r = d / 2.0;
                f64::from(n) * r * r * (std::f64::consts::PI / f64::from(n)).tan()
            }
            None => std::f64::consts::PI / 4.0 * d * d,
        }
    }
}

/// The pole of structure `t` for the pole check (none: it has none): its
/// `[pole]` table ([`Pole::from_inline`]), or the `.ohlp` file it names —
/// by file name when the name ends in `.ohlp`, else by id among the
/// `.ohlp` files of `dir` (the structure file's folder). A pole without a
/// drag takes that of the wind standard's `values` ([`PoleDrag::new`]; the
/// bundled plugin's: `ohl_member_check::load_values::wind`).
pub fn structure_pole(
    t: &StructureType,
    dir: &Path,
    library: &SectionLibrary,
    values: WindSource,
) -> Option<Result<Pole, String>> {
    let pole = match t.pole.as_ref()? {
        PoleRef::Inline(p) => Pole::from_inline(&t.id, &t.name, p, t.foot_level(), library),
        PoleRef::File(name)
            if ohl_core::files::has_extension(Path::new(name), POLE_FILE_EXTENSION) =>
        {
            ohl_structures::file_beside(dir, name)
                .map_err(|e| format!("{}: pole {e}", t.id))
                .and_then(|p| Pole::load(&p))
        }
        PoleRef::File(id) => load_poles(dir).and_then(|list| {
            list.into_iter().find(|p| &p.id == id).ok_or_else(|| {
                format!("pole {id}: no .ohlp file with this id in {}", dir.display())
            })
        }),
    };
    Some(pole.map(|p| p.with_wind_values(values)))
}

/// Every pole (`*.ohlp`) of a directory, sorted by file name.
pub fn load_poles(dir: &Path) -> Result<Vec<Pole>, String> {
    let mut out: Vec<Pole> = Vec::new();
    for path in ohl_core::files::files_with_extension(dir, POLE_FILE_EXTENSION) {
        let p = Pole::load(&path)?;
        if out.iter().any(|q| q.id == p.id) {
            return Err(format!("{}: pole id {} given twice", path.display(), p.id));
        }
        out.push(p);
    }
    Ok(out)
}

/// A load on the pole: where (structure axes, z above ground) and the
/// force (x right, y ahead, z up), N, factored; and a moment of its own
/// at that point, N·m, factored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleLoad {
    /// Point of application, m.
    pub point: [f64; 3],
    /// Force, N.
    pub force: [f64; 3],
    /// A moment of its own at the point, structure axes (x right, y
    /// ahead, z up), N·m (2026-11-25): a fixed post insulator's moment
    /// about its base — its top's forces at their lever and its clamp's
    /// moment (`ohl_loads::AttachmentLoad::lever`, `couple`). It bends
    /// every section of the pole below the point (x, y) and twists it (z),
    /// and goes into the P-Delta model with the force. Zero for every
    /// other load.
    pub moment: [f64; 3],
}

/// Result of the pole check.
#[derive(Debug, Clone, PartialEq)]
pub struct PoleCheck {
    /// Share of the capacity used (1 = 100 %; infinite: the pole buckles).
    pub usage: f64,
    /// Height of the governing section above ground, m.
    pub height: f64,
    /// Bending moment there, second order (P-Delta) where computed, N·m.
    pub moment: f64,
    /// Capacity there (before the strength factor), N·m.
    pub capacity: f64,
    /// Ground-line moment, first order, N·m.
    pub ground_moment: f64,
    /// Of which the wind on the pole, N·m.
    pub wind_moment: f64,
    /// The bending moment as a vector (x, y) at the ground line with
    /// P-Delta, N·m: the one in balance, which can be below the first-order
    /// one (none: not computed, or the pole buckles).
    pub ground_second_order: Option<[f64; 2]>,
    /// What the moment **at the governing height** is times its first-order
    /// one, by P-Delta (1: nothing added, or not computed; infinite: the
    /// pole buckles, or no first-order moment there).
    pub amplification: f64,
    /// Whether P-Delta was computed.
    pub p_delta: bool,
    /// What governs, in words.
    pub governs: String,
}

/// Sections checked between the ground line and the top.
const HEIGHTS: usize = 40;

/// Bending moment (x, y components) at height `h` from the loads above
/// and the wind, N·m.
fn moment_at(pole: &Pole, loads: &[PoleLoad], wind: [f64; 2], h: f64) -> ([f64; 2], [f64; 2]) {
    let mut m = [0.0; 2];
    for l in loads.iter().filter(|l| l.point[2] > h) {
        let r = [l.point[0], l.point[1], l.point[2] - h];
        let f = l.force;
        // r × F, the horizontal components.
        m[0] += r[1] * f[2] - r[2] * f[1];
        m[1] += r[2] * f[0] - r[0] * f[2];
        // Its own moment (a post insulator's), the same at every section
        // below it.
        m[0] += l.moment[0];
        m[1] += l.moment[1];
    }
    // Wind: q(z) = p·drag·D(z) along the wind, moment ∫ q (z − h) dz.
    let top = pole.height();
    let mut mw = [0.0; 2];
    if (wind[0] != 0.0 || wind[1] != 0.0) && top > h {
        let n = 64;
        let dz = (top - h) / n as f64;
        let mut s = 0.0;
        for k in 0..n {
            let z = h + (k as f64 + 0.5) * dz;
            s += pole.drag_factor() * pole.diameter_at(z) * (z - h) * dz;
        }
        // Force along +x gives a moment about −y... r × F with r = z ẑ.
        mw = [-s * wind[1], s * wind[0]];
    }
    ([m[0] + mw[0], m[1] + mw[1]], mw)
}

/// The bending moment (x, y components) at height `h` from a lean of the
/// pole (`lean`: its axis's horizontal move per metre of height, x and y —
/// a tilted base, decided 2026-11-16): the loads above `loads` and the
/// shaft's own weight above (times `self_weight`), each displaced
/// sideways by lean × (z − h) from the section at `h`, N·m.
fn lean_moment(
    pole: &Pole,
    loads: &[PoleLoad],
    lean: [f64; 2],
    h: f64,
    self_weight: f64,
) -> [f64; 2] {
    let mut m = [0.0; 2];
    let mut add = |z: f64, fz: f64| {
        let r = [lean[0] * (z - h), lean[1] * (z - h)];
        // r × F with F vertical: (r_y F_z, −r_x F_z).
        m[0] += r[1] * fz;
        m[1] -= r[0] * fz;
    };
    for l in loads.iter().filter(|l| l.point[2] > h) {
        add(l.point[2], l.force[2]);
    }
    let top = pole.height();
    if top > h {
        let n = 64;
        let dz = (top - h) / n as f64;
        for k in 0..n {
            let z = h + (k as f64 + 0.5) * dz;
            let w = pole.section_area(z) * dz * pole.density * crate::model::G * self_weight;
            add(z, -w);
        }
    }
    m
}

/// The axial force (compression positive), the horizontal shear (x, y) and
/// the torsion at height `h`, N and N·m: the loads above (their vertical and
/// horizontal parts, the torsion of their horizontal parts about the
/// axis), the wind on the shaft above, the shaft's own weight above times
/// `self_weight` (a hollow shaft: its wall's area at each height; a solid
/// one, a wood pole, its whole section since 2026-12-21: before, no
/// weight, not on the safe side).
fn forces_at(
    pole: &Pole,
    loads: &[PoleLoad],
    wind: [f64; 2],
    h: f64,
    self_weight: f64,
) -> (f64, [f64; 2], f64) {
    let (mut p, mut v, mut t) = (0.0, [0.0; 2], 0.0);
    for l in loads.iter().filter(|l| l.point[2] > h) {
        p -= l.force[2];
        v[0] += l.force[0];
        v[1] += l.force[1];
        t += l.point[0] * l.force[1] - l.point[1] * l.force[0] + l.moment[2];
    }
    let top = pole.height();
    if top > h {
        let n = 64;
        let dz = (top - h) / n as f64;
        let (mut q, mut w) = (0.0, 0.0);
        for k in 0..n {
            let z = h + (k as f64 + 0.5) * dz;
            q += pole.drag_factor() * pole.diameter_at(z) * dz;
            w += pole.section_area(z) * dz;
        }
        v[0] += q * wind[0];
        v[1] += q * wind[1];
        p += w * pole.density * crate::model::G * self_weight;
    }
    (p, v, t)
}

/// One load case on a pole, as its check takes it.
#[derive(Debug, Clone, Copy)]
pub struct PoleLoading<'a> {
    /// Its name, for messages.
    pub name: &'a str,
    /// The factored loads on the pole.
    pub loads: &'a [PoleLoad],
    /// The factored wind pressure on the pole as a vector (x, y), Pa.
    pub wind: [f64; 2],
    /// The load case's strength factor.
    pub strength: f64,
    /// The factor on the pole's own weight (the case's vertical factor).
    pub self_weight: f64,
    /// The lean of a tilted base: the axis's horizontal move per metre of
    /// height (x right of the line, y ahead; zero: upright).
    pub lean: [f64; 2],
}

/// The forces on a shaft at one height, factored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShaftForces {
    /// Axial force, compression positive, N.
    pub axial: f64,
    /// Bending moment, second order (P-Delta) where computed, N·m.
    pub moment: f64,
    /// Shear square to the bent shaft, N: with P-Delta the axial force
    /// times the shaft's slope there is in it.
    pub shear: f64,
    /// Torsion, N·m.
    pub torsion: f64,
}

/// The forces of one load case along a shaft.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaftCase {
    /// The load case's name, for messages.
    pub name: String,
    /// Its strength factor.
    pub strength: f64,
    /// The forces at each height of [`ShaftInput::heights`].
    pub forces: Vec<ShaftForces>,
}

/// What a design code is asked: a pole's shaft with its forces.
#[derive(Debug, Clone)]
pub struct ShaftInput<'a> {
    /// The pole: its section, strengths and classes.
    pub pole: &'a Pole,
    /// The heights checked above the ground line, m, rising from 0
    /// (the diameter there: [`Pole::diameter_at`]).
    pub heights: Vec<f64>,
    /// The load cases.
    pub cases: Vec<ShaftCase>,
}

/// What a design code answers for one load case: its governing section.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaftResult {
    /// The height's index in [`ShaftInput::heights`]: of the largest
    /// usage, the lowest of equal ones.
    pub section: usize,
    /// Share of the capacity used (infinite: not allowed).
    pub usage: f64,
    /// The bending moment capacity there, before the strength factor, N·m.
    pub capacity: f64,
    /// What governs, in words with the clause.
    pub check: String,
    /// What else was taken for the pole, said after the height ("":
    /// nothing).
    pub basis: String,
    /// What the code asks that is not checked (none: nothing).
    pub not_safe: Option<String>,
}

/// A design code's answer for a pole.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaftAnswer {
    /// The code as results name it.
    pub title: String,
    /// The governing section of each load case, in their order.
    pub results: Vec<ShaftResult>,
}

/// The design codes a pole's shaft is checked by (2026-12-22, roadmap O4
/// stage 3): this crate gives the forces along the shaft, the code — a
/// plugin, run by `ohl-member-check` — what it allows there.
pub trait ShaftCode {
    /// Checks the shaft of `input` by its method ([`Pole::code_method`]).
    /// Err: the pole is not checked, said why; never another code's answer.
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String>;
}

/// No design code at hand: a pole with a capacity of its own is checked, a
/// pole checked by a code is refused ([`check_pole`]).
pub struct NoShaftCode;

impl ShaftCode for NoShaftCode {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        Err(format!(
            "pole {}: NOT CHECKED, NOT ON THE SAFE SIDE: its shaft is checked by {}, which is not \
             at hand here, so an overload would not be found; check it where the design codes' \
             plugins are",
            input.pole.id,
            input.pole.code_method().unwrap_or("a design code")
        ))
    }
}

/// Checks a pole **with a capacity of its own** under `loads`, `wind` the
/// factored wind pressure on it as a vector (x, y), Pa, `strength` the load
/// case's strength factor; a pole checked by a design code
/// ([`Pole::code_method`]) needs [`check_pole_cases`] and is refused here.
/// With `p_delta` and the pole's elasticity, the moments are second order:
/// at each height what a frame model of the pole (12 tapered elements,
/// fixed at the ground line) adds there; its iterations use `budget`. The
/// pole's own
/// weight in that model is unfactored: [`check_pole_factored`] takes a
/// load case's vertical factor on it. Err: a load, the wind or the
/// strength factor not a finite number (named), or the P-Delta solve
/// failing.
pub fn check_pole(
    pole: &Pole,
    loads: &[PoleLoad],
    wind: [f64; 2],
    strength: f64,
    p_delta: bool,
    budget: &Budget,
) -> Result<PoleCheck, String> {
    check_pole_factored(pole, loads, wind, strength, 1.0, p_delta, budget)
}

/// [`check_pole`], the pole's own weight in the P-Delta model times
/// `self_weight` (the load case's vertical factor, as the members' own
/// weight in the finite-element check; physics review 2026-10-26: with
/// the attachment loads factored and the pole's weight not, the P-Delta
/// ratio came out a little low).
///
/// Without P-Delta — the pole has no elasticity, or `p_delta` is off —
/// the moments are first order: unsafe by the amplification, said in what
/// governs (`[not on the safe side: …]`, 2026-11-08).
pub fn check_pole_factored(
    pole: &Pole,
    loads: &[PoleLoad],
    wind: [f64; 2],
    strength: f64,
    self_weight: f64,
    p_delta: bool,
    budget: &Budget,
) -> Result<PoleCheck, String> {
    check_pole_leaning(
        pole,
        loads,
        wind,
        strength,
        self_weight,
        [0.0; 2],
        p_delta,
        budget,
    )
}

/// [`check_pole_factored`] of a pole whose base is tilted (a measured
/// tilt, decided 2026-11-16): `lean` its axis's horizontal move per metre
/// of height (x right of the line, y ahead; the tilt's angles, small).
/// The loads above each section and the shaft's own weight lean with the
/// pole: their vertical forces bend it by lean × their height above the
/// section (first order), and with P-Delta the moments are those of the
/// frame model with its base tilted (a prescribed rotation,
/// [`crate::Prescribed`]). Zero lean: [`check_pole_factored`], bit for bit.
#[allow(clippy::too_many_arguments)]
pub fn check_pole_leaning(
    pole: &Pole,
    loads: &[PoleLoad],
    wind: [f64; 2],
    strength: f64,
    self_weight: f64,
    lean: [f64; 2],
    p_delta: bool,
    budget: &Budget,
) -> Result<PoleCheck, String> {
    let loading = PoleLoading {
        name: "",
        loads,
        wind,
        strength,
        self_weight,
        lean,
    };
    let demand = pole_demand(pole, &loading, p_delta, budget);
    pole_checks(pole, vec![demand], &NoShaftCode)
        .pop()
        .expect("one load case")
}

/// Checks `pole` in every load case of `cases`, its shaft by `code` when a
/// design code checks it — asked once, with every load case
/// ([`pole_demand`] of each, then [`pole_checks`]).
///
/// Expected cost: a P-Delta solve of a 12-element frame per load case
/// (well below a millisecond first order, a few with many iterations) and
/// one call of the code.
pub fn check_pole_cases(
    pole: &Pole,
    cases: &[PoleLoading],
    p_delta: bool,
    code: &dyn ShaftCode,
    budget: &Budget,
) -> Vec<Result<PoleCheck, String>> {
    let demands = cases
        .iter()
        .map(|c| pole_demand(pole, c, p_delta, budget))
        .collect();
    pole_checks(pole, demands, code)
}

/// What one load case asks of a pole ([`pole_demand`]): the moments, second
/// order where computed, and the forces along a shaft a design code checks.
/// [`pole_checks`] makes the check of it.
#[derive(Debug, Clone)]
pub struct PoleDemand {
    ground_moment: f64,
    wind_moment: f64,
    /// [`PoleCheck::ground_second_order`].
    ground_second_order: Option<[f64; 2]>,
    /// The first-order moment at each of the heights, N·m.
    first_order: Vec<f64>,
    p_delta: bool,
    kind: Demand,
    /// What is not on the safe side of it (P-Delta not computed).
    not_safe: Option<String>,
}

#[derive(Debug, Clone)]
enum Demand {
    /// The pole buckles under its vertical loads.
    Buckles,
    /// A capacity of its own: the check's (usage, moment, capacity) at the
    /// governing height, that height's place among those checked and the
    /// strength factor.
    Own([f64; 3], usize, f64),
    /// A design code's: the forces along the shaft.
    Shaft(ShaftCase),
}

impl PoleDemand {
    /// The bending moment (x, y) at the ground line in balance with P-Delta,
    /// N·m ([`PoleCheck::ground_second_order`]).
    pub fn ground_second_order(&self) -> Option<[f64; 2]> {
        self.ground_second_order
    }

    /// Whether the pole buckles under its vertical loads.
    pub fn buckles(&self) -> bool {
        matches!(self.kind, Demand::Buckles)
    }
}

/// The heights checked above the ground line, m.
fn heights(pole: &Pole) -> impl Iterator<Item = f64> {
    let height = pole.height();
    (0..=HEIGHTS).map(move |k| height * k as f64 / HEIGHTS as f64)
}

/// What the load case `case` asks of `pole`: its moments (with `p_delta`
/// and the pole's elasticity second order, `budget` bounding the solve) and
/// the forces along its shaft. Err: a load, the wind, the lean or a factor
/// not a finite number (named), or the P-Delta solve failing.
pub fn pole_demand(
    pole: &Pole,
    case: &PoleLoading,
    p_delta: bool,
    budget: &Budget,
) -> Result<PoleDemand, String> {
    let PoleLoading {
        loads,
        wind,
        strength,
        self_weight,
        lean,
        ..
    } = *case;
    if !lean.iter().all(|v| v.is_finite()) {
        return Err(format!(
            "pole {}: the lean {lean:?} is not a finite number",
            pole.id
        ));
    }
    let leaning = lean != [0.0; 2];
    // The moments at a height, first order: of the upright pole, with the
    // lean's, and of the wind alone.
    let moment = |h: f64| {
        let (upright, w) = moment_at(pole, loads, wind, h);
        let mut m = upright;
        if leaning {
            let l = lean_moment(pole, loads, lean, h, self_weight);
            m[0] += l[0];
            m[1] += l[1];
        }
        (upright, m, w)
    };
    // A load that is not a finite number would place no node in the
    // P-Delta model and give no usage: refused, named (code review
    // 2026-10-26).
    for (k, l) in loads.iter().enumerate() {
        if !l
            .point
            .iter()
            .chain(&l.force)
            .chain(&l.moment)
            .all(|v| v.is_finite())
        {
            return Err(format!(
                "pole {}: load {} is not a finite number (at {:?} m, force {:?} N, moment {:?} \
                 N·m)",
                pole.id,
                k + 1,
                l.point,
                l.force,
                l.moment
            ));
        }
    }
    if !wind.iter().all(|v| v.is_finite()) {
        return Err(format!(
            "pole {}: the wind pressure {wind:?} Pa is not a finite number",
            pole.id
        ));
    }
    if !(strength.is_finite() && strength > 0.0) || !self_weight.is_finite() {
        return Err(format!(
            "pole {}: strength factor {strength} or self-weight factor {self_weight} not a \
             finite positive number",
            pole.id
        ));
    }
    let (ground_upright, ground, wind_ground) = moment(0.0);
    let ground_moment = ground[0].hypot(ground[1]);
    let wind_moment = wind_ground[0].hypot(wind_ground[1]);
    let not_safe = match (p_delta, pole.elasticity) {
        (true, Some(_)) => None,
        (true, None) => Some(
            "P-Delta not computed (no elasticity given for the pole or its material): the \
             moments are first order, low by the amplification"
                .to_owned(),
        ),
        (false, _) => Some(
            "P-Delta not computed (P-Delta turned off): the moments are first order, low by \
             the amplification"
                .to_owned(),
        ),
    };
    let second = match (p_delta, pole.elasticity) {
        (true, Some(e)) => match second_order(pole, e, case, budget) {
            Ok(s) => Some(s),
            Err(FeError::Unstable { .. }) => {
                return Ok(PoleDemand {
                    ground_moment,
                    wind_moment,
                    ground_second_order: None,
                    first_order: Vec::new(),
                    p_delta: true,
                    kind: Demand::Buckles,
                    not_safe,
                });
            }
            Err(e) => return Err(format!("pole {}: P-Delta: {e}", pole.id)),
        },
        _ => None,
    };
    let size = |m: [f64; 2]| m[0].hypot(m[1]);
    // The moment at a height, first and second order. Loads that pull the
    // pole straight, or bend it back over the ground line, would lower the
    // second one: never below the first (on the safe side).
    let bending = |h: f64| {
        let (upright, m, _) = moment(h);
        let first = size(m);
        let second = second.as_ref().map_or(first, |s| {
            let [x, y, ..] = s.at(h);
            size([upright[0] + x, upright[1] + y]).max(first)
        });
        (first, second)
    };
    let ground_second_order = second.as_ref().map(|s| {
        let [x, y, ..] = s.at(0.0);
        [ground_upright[0] + x, ground_upright[1] + y]
    });
    let mut first_order = Vec::with_capacity(HEIGHTS + 1);
    let kind = if pole.code_method().is_some() {
        // The axial force, shear and torsion of the loads above, with the
        // moment.
        Demand::Shaft(ShaftCase {
            name: case.name.to_owned(),
            strength,
            forces: heights(pole)
                .map(|h| {
                    let (first, moment) = bending(h);
                    first_order.push(first);
                    let (axial, across, torsion) = forces_at(pole, loads, wind, h, self_weight);
                    // Square to the bent shaft: the axial force pushes
                    // across it by the slope (never below first order).
                    let shear = second.as_ref().map_or(size(across), |s| {
                        let [.., x, y] = s.at(h);
                        size([across[0] + axial * x, across[1] + axial * y]).max(size(across))
                    });
                    ShaftForces {
                        axial,
                        moment,
                        shear,
                        torsion,
                    }
                })
                .collect(),
        })
    } else {
        let mut worst: Option<([f64; 3], usize)> = None;
        for (k, h) in heights(pole).enumerate() {
            let (first, moment) = bending(h);
            first_order.push(first);
            let cap = pole.capacity_at(h);
            let usage = moment / (strength * cap);
            // A usage that is not a number (a capacity of 0) is the worst.
            if worst.is_none_or(|(w, _)| crate::check::usage_order(usage, w[0]).is_gt()) {
                worst = Some(([usage, moment, cap], k));
            }
        }
        let (worst, at) = worst.expect("heights checked");
        Demand::Own(worst, at, strength)
    };
    Ok(PoleDemand {
        ground_moment,
        wind_moment,
        ground_second_order,
        first_order,
        p_delta: second.is_some(),
        kind,
        not_safe,
    })
}

/// The check of `pole` for each of `demands` (its load cases'), in their
/// order: by its own capacity, or its shaft by `code`, asked once with
/// every load case (not at all when none needs it). A demand that failed
/// stays its error; a code that fails gives each of its load cases the
/// error: not checked, never a pass.
pub fn pole_checks(
    pole: &Pole,
    demands: Vec<Result<PoleDemand, String>>,
    code: &dyn ShaftCode,
) -> Vec<Result<PoleCheck, String>> {
    let mut demands = demands;
    let cases: Vec<ShaftCase> = demands
        .iter_mut()
        .filter_map(|d| match d {
            Ok(PoleDemand {
                kind: Demand::Shaft(c),
                ..
            }) => Some(ShaftCase {
                name: std::mem::take(&mut c.name),
                strength: c.strength,
                forces: std::mem::take(&mut c.forces),
            }),
            _ => None,
        })
        .collect();
    let input = ShaftInput {
        pole,
        heights: heights(pole).collect(),
        cases,
    };
    let answer = if input.cases.is_empty() {
        None
    } else {
        Some(code.check_shaft(&input).and_then(|a| {
            if a.results.len() == input.cases.len()
                && a.results.iter().all(|r| r.section < input.heights.len())
            {
                Ok(a)
            } else {
                Err(format!(
                    "pole {}: NOT CHECKED, NOT ON THE SAFE SIDE: {} gave no result for every load \
                     case and height sent, so an overload would not be found",
                    pole.id, a.title
                ))
            }
        }))
    };
    let mut shafts = 0;
    demands
        .into_iter()
        .map(|d| {
            let d = d?;
            let mut not_safe: Vec<String> = d.not_safe.iter().cloned().collect();
            // What the moment at height `k` is times its first-order one,
            // and the words of it.
            let times = |k: usize, moment: f64| {
                let first = d.first_order[k];
                // (A millionth of a N·m is rounding.)
                let times = if moment > first + 1e-6 {
                    moment / first
                } else {
                    1.0
                };
                let words = if !d.p_delta {
                    String::new()
                } else if times.is_finite() {
                    format!(" (P-Delta × {times:.3} there)")
                } else {
                    " (all of it by P-Delta)".to_owned()
                };
                (times, words)
            };
            let (usage, height, moment, capacity, amplification, mut governs) = match &d.kind {
                Demand::Buckles => (
                    f64::INFINITY,
                    0.0,
                    f64::INFINITY,
                    pole.capacity_at(0.0),
                    f64::INFINITY,
                    "the pole buckles under the vertical loads (P-Delta)".to_owned(),
                ),
                Demand::Own([usage, moment, capacity], at, strength) => {
                    let height = input.heights[*at];
                    let (times, amplified) = times(*at, *moment);
                    not_safe.push(
                        "generic check: shear and torsion not checked (no design code)".to_owned(),
                    );
                    (
                        *usage,
                        height,
                        *moment,
                        *capacity,
                        times,
                        format!(
                            "moment {:.1} kN m of {:.1} kN m × {strength} at {height:.1} m\
                             {amplified}",
                            moment / 1000.0,
                            capacity / 1000.0,
                        ),
                    )
                }
                Demand::Shaft(_) => {
                    let n = shafts;
                    shafts += 1;
                    let a = match answer.as_ref().expect("a load case was sent") {
                        Ok(a) => a,
                        Err(e) => return Err(e.clone()),
                    };
                    let (r, case) = (&a.results[n], &input.cases[n]);
                    let height = input.heights[r.section];
                    let moment = case.forces[r.section].moment;
                    let (times, amplified) = times(r.section, moment);
                    // What the code asks and does not check (2026-11-08).
                    not_safe.extend(r.not_safe.clone());
                    (
                        r.usage,
                        height,
                        moment,
                        r.capacity,
                        times,
                        format!(
                            "{} at {height:.1} m{}{}: {} × {}; moment {:.1} kN m{amplified}",
                            a.title,
                            if r.basis.is_empty() { "" } else { ", " },
                            r.basis,
                            r.check,
                            case.strength,
                            moment / 1000.0,
                        ),
                    )
                }
            };
            if !not_safe.is_empty() {
                governs.push_str(&format!(
                    " {} {}]",
                    crate::check::NOT_SAFE,
                    not_safe.join(", ")
                ));
            }
            Ok(PoleCheck {
                usage,
                height,
                moment,
                capacity,
                ground_moment: d.ground_moment,
                wind_moment: d.wind_moment,
                ground_second_order: d.ground_second_order,
                amplification,
                p_delta: d.p_delta,
                governs,
            })
        })
        .collect()
}

/// Elements of the pole's frame model.
const ELEMENTS: usize = 12;

/// What the pole's bending under its vertical loads (P-Delta) adds along it.
struct SecondOrder {
    /// The heights of the frame model's nodes, m, rising from 0.
    z: Vec<f64>,
    /// At each node: the bending moment (x, y) in balance on the bent and
    /// leaning axis less the upright pole's first-order one, N·m, and the
    /// axis's slope (x, y).
    at: Vec<[f64; 4]>,
}

impl SecondOrder {
    /// Its values at height `h`: linear between the nodes.
    fn at(&self, h: f64) -> [f64; 4] {
        let k = self.z[1..self.z.len() - 1].partition_point(|z| *z <= h);
        let t = ((h - self.z[k]) / (self.z[k + 1] - self.z[k])).clamp(0.0, 1.0);
        std::array::from_fn(|i| self.at[k][i] + (self.at[k + 1][i] - self.at[k][i]) * t)
    }
}

/// The pole as a frame model above the ground line (fixed there, turned by
/// the case's lean: θ_y = lean_x, θ_x = −lean_y), with the loads on its axis
/// (offsets as moments) and the wind as nodal forces, solved with P-Delta:
/// the elements' end moments less those of the same nodal loads on the
/// straight upright axis (2026-12-24; before, the ratio of the two at the
/// ground line was put on the moments at every height).
fn second_order(
    pole: &Pole,
    e: f64,
    case: &PoleLoading,
    budget: &Budget,
) -> Result<SecondOrder, FeError> {
    let PoleLoading {
        loads, wind, lean, ..
    } = *case;
    let top = pole.height();
    let (model, z) = frame_model(pole, e, loads.iter().map(|l| l.point[2]));
    let mut nodal = axis_loads(&z, top, loads);
    if wind != [0.0, 0.0] {
        for k in 0..z.len() - 1 {
            let (a, b) = (z[k], z[k + 1]);
            let w = pole.drag_factor() * pole.diameter_at(0.5 * (a + b)) * (b - a) / 2.0;
            for n in [k, k + 1] {
                nodal.push(NodalLoad {
                    node: n,
                    force: [wind[0] * w, wind[1] * w, 0.0],
                    moment: [0.0; 3],
                });
            }
        }
    }
    let mut prescribed = Vec::new();
    if lean != [0.0; 2] {
        prescribed.push(crate::Prescribed {
            node: 0,
            displacement: [0.0, 0.0, 0.0, -lean[1], lean[0], 0.0],
        });
    }
    let loads = Loads {
        nodal,
        self_weight: case.self_weight,
        prescribed,
        ..Default::default()
    };
    let bent = solve(&model, &loads, &Options::default(), budget)?;
    let at = (0..z.len())
        .map(|k| {
            // The moment of what is above, on the part above: against the
            // element's own end moment (nothing above the top).
            let mut m = [0.0; 2];
            if let Some(f) = bent.members.get(k) {
                let to = crate::element::axes(&model, &model.members[k]);
                for (i, m) in m.iter_mut().enumerate() {
                    *m = -(0..3)
                        .map(|j| f.end_forces[3 + j] * to[(j, i)])
                        .sum::<f64>();
                }
                for l in loads.nodal.iter().filter(|l| l.node > k) {
                    let arm = z[l.node] - z[k];
                    m[0] -= l.moment[0] - arm * l.force[1];
                    m[1] -= l.moment[1] + arm * l.force[0];
                }
            }
            let d = bent.displacements[k];
            [m[0], m[1], d[4], -d[3]]
        })
        .collect();
    Ok(SecondOrder { z, at })
}

/// The pole's frame model above the ground line ([`ELEMENTS`] tapered
/// frame elements and more, fixed at the ground line, nodes `n0`, `n1`,
/// … up the axis): a node at even steps and at each of `heights` (m
/// above ground, clamped to the pole), the elasticity `e`, each
/// element's section at its middle (`Section::elastic`: J = 2I,
/// G = E/2.6), P-Delta and the shaft's own weight on; with the nodes'
/// heights, rising. The pole check's P-Delta model and the pole's
/// stiffness at its attachment points
/// ([`crate::condense::condense_pole`]) are this one model.
pub(crate) fn frame_model(
    pole: &Pole,
    e: f64,
    heights: impl IntoIterator<Item = f64>,
) -> (Model, Vec<f64>) {
    let top = pole.height();
    // Node heights: even steps plus every load height.
    let mut z: Vec<f64> = (0..=ELEMENTS)
        .map(|k| top * k as f64 / ELEMENTS as f64)
        .collect();
    for h in heights {
        z.push(h.clamp(0.0, top));
    }
    z.sort_by(f64::total_cmp);
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let mut model = Model {
        name: pole.id.clone(),
        analysis: Analysis {
            nonlinear: true,
            self_weight: true,
            // A pole's own weight is its shaft's; what it carries besides
            // is in the pole check's notes.
            dead_load_given: true,
            ..Analysis::default()
        },
        ..Model::default()
    };
    for (k, h) in z.iter().enumerate() {
        let id = format!("n{k}");
        model.nodes.push(if k == 0 {
            Node::fixed(&id, [0.0, 0.0, *h])
        } else {
            Node::free(&id, [0.0, 0.0, *h])
        });
    }
    for k in 0..z.len() - 1 {
        let d = pole.diameter_at(0.5 * (z[k] + z[k + 1]));
        let i = pole.second_moment(d);
        let mut s = Section::elastic(&format!("s{k}"), e, pole.area(d), i);
        s.density = pole.density;
        model.sections.push(s);
        model.members.push(Member::new(
            &format!("m{k}"),
            MemberKind::Frame,
            k,
            k + 1,
            k,
        ));
    }
    (model, z)
}

/// The node of [`frame_model`] (node heights `z`, the pole `top` high)
/// at height `h`: every load height is a node (the loads are finite,
/// checked by the callers); the nearest node all the same, never a
/// panic.
pub(crate) fn node_at(z: &[f64], top: f64, h: f64) -> usize {
    let h = h.clamp(0.0, top);
    z.iter()
        .position(|x| (x - h).abs() < 1e-6)
        .unwrap_or_else(|| {
            z.iter()
                .enumerate()
                .min_by(|a, b| (a.1 - h).abs().total_cmp(&(b.1 - h).abs()))
                .map_or(0, |(k, _)| k)
        })
}

/// `loads` on the axis of [`frame_model`] (node heights `z`, the pole
/// `top` high): each at its height's node, its offset from the axis as
/// the moment (r, 0) × F, plus its own moment ([`PoleLoad::moment`]).
pub(crate) fn axis_loads(z: &[f64], top: f64, loads: &[PoleLoad]) -> Vec<NodalLoad> {
    loads
        .iter()
        .map(|l| {
            let r = [l.point[0], l.point[1]];
            let f = l.force;
            let m = l.moment;
            NodalLoad {
                node: node_at(z, top, l.point[2]),
                force: f,
                // The offset from the axis: (r, 0) × F; and its own.
                moment: [
                    r[1] * f[2] + m[0],
                    -r[0] * f[2] + m[1],
                    r[0] * f[1] - r[1] * f[0] + m[2],
                ],
            }
        })
        .collect()
}
