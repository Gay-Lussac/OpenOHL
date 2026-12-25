// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Objects on the wires: what is put on a labelled point of a span or a
//! jumper ([`crate::SpanPoint`], [`crate::JumperPoint`]) — one object per
//! point — and what lies along a stretch between two points
//! ([`SpreadObject`]). Their types come from a library of point and
//! spread loads ([`ObjectLibrary`], `.ohlload`): templates for the most
//! used, each object keeping its own values (taken from its type when
//! chosen, as strings keep their insulator's).
//!
//! See `docs/development/line-points-and-objects.md`.

use std::path::Path;

use serde::{Deserialize, Serialize};

// Library values with their unit (`"0.6 m"`, `"70 N"`), plain numbers SI.
use ohl_core::units::{Area, Force, ForcePerLength, Length, si};

/// What an object on a point is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    /// A body hanging on the wire: a marker ball, a light, a weight.
    #[default]
    Body,
    /// A clamp holding a jumper (a tap) or a spacer: a hinge passing
    /// forces only.
    Clamp,
}

/// What a clamp holds (decided 2026-11-14: a kind of its own in the
/// library of point and spread loads). None on an object: either (files
/// from before, own values).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClampFor {
    /// A tap clamp: a jumper starts here (on a span point or a jumper
    /// point).
    Tap,
    /// A spacer clamp: an interphase spacer's end (on a span point only).
    Spacer,
}

impl ClampFor {
    /// In words: "tap clamp", "spacer clamp".
    pub fn as_str(self) -> &'static str {
        match self {
            ClampFor::Tap => "tap clamp",
            ClampFor::Spacer => "spacer clamp",
        }
    }
}

impl ObjectKind {
    /// In words.
    pub fn as_str(self) -> &'static str {
        match self {
            ObjectKind::Body => "body",
            ObjectKind::Clamp => "clamp",
        }
    }
}

/// How a cylinder's axis lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// Along the wire.
    #[default]
    Along,
    /// Horizontal, across the line.
    Across,
    /// Vertical.
    Vertical,
}

/// A body's shape, for the wind and the ice on it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    /// No size: no wind nor ice (a weight).
    #[default]
    Point,
    /// A sphere (a marker ball).
    Sphere {
        /// Diameter, m.
        #[serde(deserialize_with = "si::de::<_, Length>")]
        diameter: f64,
    },
    /// A cylinder (a light, a clamp).
    Cylinder {
        /// Diameter, m.
        #[serde(deserialize_with = "si::de::<_, Length>")]
        diameter: f64,
        /// Length, m.
        #[serde(deserialize_with = "si::de::<_, Length>")]
        length: f64,
        /// Its axis.
        #[serde(default)]
        axis: Axis,
    },
    /// A box.
    Box {
        /// Along the wire, m.
        #[serde(deserialize_with = "si::de::<_, Length>")]
        along: f64,
        /// Across the line, m.
        #[serde(deserialize_with = "si::de::<_, Length>")]
        across: f64,
        /// Height, m.
        #[serde(deserialize_with = "si::de::<_, Length>")]
        height: f64,
    },
    /// Given areas.
    Areas {
        /// Wind area (bare), m².
        #[serde(deserialize_with = "si::de::<_, Area>")]
        wind_area: f64,
        /// Surface taking the ice, m².
        #[serde(deserialize_with = "si::de::<_, Area>")]
        ice_area: f64,
    },
}

impl Shape {
    /// Its name in the files.
    pub fn as_str(&self) -> &'static str {
        match self {
            Shape::Point => "point",
            Shape::Sphere { .. } => "sphere",
            Shape::Cylinder { .. } => "cylinder",
            Shape::Box { .. } => "box",
            Shape::Areas { .. } => "areas",
        }
    }

    /// Its sizes hold (none negative).
    pub fn validate(&self) -> Result<(), String> {
        let ok = |x: f64| x.is_finite() && x >= 0.0;
        let fine = match *self {
            Shape::Point => true,
            Shape::Sphere { diameter } => ok(diameter),
            Shape::Cylinder {
                diameter, length, ..
            } => ok(diameter) && ok(length),
            Shape::Box {
                along,
                across,
                height,
            } => ok(along) && ok(across) && ok(height),
            Shape::Areas {
                wind_area,
                ice_area,
            } => ok(wind_area) && ok(ice_area),
        };
        if fine {
            Ok(())
        } else {
            Err(format!("{}: sizes must be ≥ 0", self.as_str()))
        }
    }

    /// Volume of ice, m³, and wind area, m², under radial ice `t` (m),
    /// the wind across the line. A sphere: a shell of
    /// \\( \pi/6\,((D+2t)^3 - D^3) \\), its iced area \\( \pi (D+2t)^2/4
    /// \\); a cylinder and a box: their sizes grown by 2t, less the body
    /// (2026-12-24; before, a layer t on their surface, without its edges:
    /// not on the safe side), and their projected sizes grown by 2t; given
    /// areas: a layer S·t, the wind
    /// area grown as a sphere's of that area.
    pub fn ice_and_wind(&self, t: f64) -> (f64, f64) {
        use std::f64::consts::PI;
        let t = t.max(0.0);
        match *self {
            Shape::Point => (0.0, 0.0),
            Shape::Sphere { diameter: d } => {
                if d <= 0.0 {
                    return (0.0, 0.0);
                }
                (
                    PI / 6.0 * ((d + 2.0 * t).powi(3) - d.powi(3)),
                    PI / 4.0 * (d + 2.0 * t).powi(2),
                )
            }
            Shape::Cylinder {
                diameter: d,
                length: l,
                axis,
            } => {
                if d <= 0.0 {
                    return (0.0, 0.0);
                }
                let (dd, ll) = (d + 2.0 * t, l + 2.0 * t);
                let wind = match axis {
                    // The wind across the line sees its side.
                    Axis::Along | Axis::Vertical => dd * ll,
                    // Along its axis: its end.
                    Axis::Across => PI / 4.0 * dd * dd,
                };
                (PI / 4.0 * (dd * dd * ll - d * d * l), wind)
            }
            Shape::Box {
                along,
                across,
                height,
            } => {
                let [x, y, z] = [along, across, height].map(|s| s + 2.0 * t);
                (x * y * z - along * across * height, x * z)
            }
            Shape::Areas {
                wind_area,
                ice_area,
            } => {
                let bare = (4.0 * wind_area.max(0.0) / PI).sqrt();
                let wind = if bare > 0.0 {
                    PI / 4.0 * (bare + 2.0 * t).powi(2)
                } else {
                    0.0
                };
                (ice_area.max(0.0) * t, wind)
            }
        }
    }
}

/// A spread object as a load between the places of its points
/// ([`crate::Section::spread_loads`]): what the solve and the drawing take.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpreadStretch {
    /// Span index (0 = first span of the section).
    pub span: usize,
    /// Where it starts.
    pub start: crate::SpanPlace,
    /// Where it ends.
    pub end: crate::SpanPlace,
    /// Downward load, N per metre of conductor (the whole bundle's: a
    /// load given on each subconductor times the bundle).
    pub load: f64,
    /// Its label.
    pub label: String,
    /// Its index in the section's spread objects.
    pub index: usize,
}

/// A shape as files give it, flat beside the object's other keys:
/// `shape` and the sizes it takes.
struct ShapeKeys {
    shape: Option<String>,
    diameter: Option<f64>,
    length: Option<f64>,
    axis: Option<Axis>,
    along: Option<f64>,
    across: Option<f64>,
    height: Option<f64>,
    wind_area: Option<f64>,
    ice_area: Option<f64>,
}

impl ShapeKeys {
    /// The shape (none given: none), its sizes required, others refused.
    fn shape(&self) -> Result<Option<Shape>, String> {
        let need = |v: Option<f64>, key: &str| {
            v.ok_or_else(|| format!("a {} needs its {key}", self.shape.as_deref().unwrap_or("")))
        };
        let shape = match self.shape.as_deref() {
            None => None,
            Some("point") => Some(Shape::Point),
            Some("sphere") => Some(Shape::Sphere {
                diameter: need(self.diameter, "diameter")?,
            }),
            Some("cylinder") => Some(Shape::Cylinder {
                diameter: need(self.diameter, "diameter")?,
                length: need(self.length, "length")?,
                axis: self.axis.unwrap_or_default(),
            }),
            Some("box") => Some(Shape::Box {
                along: need(self.along, "along")?,
                across: need(self.across, "across")?,
                height: need(self.height, "height")?,
            }),
            Some("areas") => Some(Shape::Areas {
                wind_area: need(self.wind_area, "wind_area")?,
                ice_area: need(self.ice_area, "ice_area")?,
            }),
            Some(other) => {
                return Err(format!(
                    "shape \"{other}\" unknown (point, sphere, cylinder, box, areas)"
                ));
            }
        };
        // Sizes of another shape: a mistake said.
        let taken: &[&str] = match self.shape.as_deref() {
            Some("sphere") => &["diameter"],
            Some("cylinder") => &["diameter", "length", "axis"],
            Some("box") => &["along", "across", "height"],
            Some("areas") => &["wind_area", "ice_area"],
            _ => &[],
        };
        let given = [
            ("diameter", self.diameter.is_some()),
            ("length", self.length.is_some()),
            ("axis", self.axis.is_some()),
            ("along", self.along.is_some()),
            ("across", self.across.is_some()),
            ("height", self.height.is_some()),
            ("wind_area", self.wind_area.is_some()),
            ("ice_area", self.ice_area.is_some()),
        ];
        if let Some((key, _)) = given.iter().find(|(k, g)| *g && !taken.contains(k)) {
            return Err(format!(
                "{key} is not a size of a {} (shape = \"{}\")",
                self.shape.as_deref().unwrap_or("point"),
                self.shape.as_deref().unwrap_or("point")
            ));
        }
        Ok(shape)
    }
}

/// A [`LineObject`] as files give it (every key known).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineObjectFile {
    #[serde(default)]
    kind: ObjectKind,
    #[serde(default, rename = "type")]
    type_id: Option<String>,
    #[serde(default, deserialize_with = "si::de::<_, Force>")]
    weight: f64,
    #[serde(default)]
    shape: Option<String>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    diameter: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    length: Option<f64>,
    #[serde(default)]
    axis: Option<Axis>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    along: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    across: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    height: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Area>")]
    wind_area: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Area>")]
    ice_area: Option<f64>,
    #[serde(default)]
    drag: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    clamp_length: Option<f64>,
    #[serde(default)]
    hold: Option<Hold>,
    #[serde(default, deserialize_with = "si::de::<_, Force>")]
    force_across: f64,
    #[serde(default, deserialize_with = "si::de::<_, Force>")]
    force_along: f64,
    #[serde(default)]
    per_subconductor: bool,
    #[serde(default)]
    clamp_for: Option<ClampFor>,
}

impl TryFrom<LineObjectFile> for LineObject {
    type Error = String;
    fn try_from(f: LineObjectFile) -> Result<Self, String> {
        let keys = ShapeKeys {
            shape: f.shape,
            diameter: f.diameter,
            length: f.length,
            axis: f.axis,
            along: f.along,
            across: f.across,
            height: f.height,
            wind_area: f.wind_area,
            ice_area: f.ice_area,
        };
        Ok(LineObject {
            kind: f.kind,
            type_id: f.type_id,
            weight: f.weight,
            shape: keys.shape()?.unwrap_or_default(),
            drag: f.drag,
            clamp_length: f.clamp_length,
            hold: f.hold,
            force_across: f.force_across,
            force_along: f.force_along,
            per_subconductor: f.per_subconductor,
            clamp_for: f.clamp_for,
        })
    }
}

/// An [`ObjectType`] as files give it (every key known).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectTypeFile {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    kind: TypeKind,
    #[serde(default, deserialize_with = "si::de::<_, Force>")]
    weight: f64,
    #[serde(default)]
    shape: Option<String>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    diameter: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    length: Option<f64>,
    #[serde(default)]
    axis: Option<Axis>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    along: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    across: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    height: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Area>")]
    wind_area: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Area>")]
    ice_area: Option<f64>,
    #[serde(default)]
    drag: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, Length>")]
    clamp_length: Option<f64>,
    #[serde(default, deserialize_with = "si::de_opt::<_, ForcePerLength>")]
    load: Option<f64>,
    #[serde(default)]
    per_subconductor: bool,
}

impl TryFrom<ObjectTypeFile> for ObjectType {
    type Error = String;
    fn try_from(f: ObjectTypeFile) -> Result<Self, String> {
        let keys = ShapeKeys {
            shape: f.shape,
            diameter: f.diameter,
            length: f.length,
            axis: f.axis,
            along: f.along,
            across: f.across,
            height: f.height,
            wind_area: f.wind_area,
            ice_area: f.ice_area,
        };
        let shape = keys.shape().map_err(|e| format!("type {}: {e}", f.id))?;
        Ok(ObjectType {
            id: f.id,
            name: f.name,
            description: f.description,
            kind: f.kind,
            weight: f.weight,
            shape,
            drag: f.drag,
            clamp_length: f.clamp_length,
            load: f.load,
            per_subconductor: f.per_subconductor,
        })
    }
}

/// What holds a clamp on a jumper up, making it a support: the strings of
/// a structure to a wire point without a set (an I or a V), or one string
/// from a fixed point. Written `{"strings": {"structure", "wire"}}` or
/// `{"string": {"point", "length", "weight"}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Hold {
    /// The strings of a structure to wire point `wire` (no set).
    Strings {
        /// The structure; default: that of the jumper's `from` end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        structure: Option<String>,
        /// The wire point its strings hold.
        wire: String,
    },
    /// One tension-only string from a fixed point.
    String {
        /// Its top, m.
        point: crate::Point,
        /// Its length, m.
        length: f64,
        /// Its weight, N.
        #[serde(default)]
        weight: f64,
    },
}

/// The object on a point (one per point). Read through
/// `LineObjectFile`: a key it does not know is refused (a flattened
/// shape would let it through).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "LineObjectFile")]
pub struct LineObject {
    /// Body or clamp.
    #[serde(default)]
    pub kind: ObjectKind,
    /// The library type it was taken from (its values are its own).
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    /// Weight, N (the whole bundle's).
    #[serde(default, deserialize_with = "si::de::<_, Force>")]
    pub weight: f64,
    /// Its shape, for the wind and the ice.
    #[serde(default, flatten)]
    pub shape: Shape,
    /// Drag coefficient (none: 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drag: Option<f64>,
    /// A clamp's length along the wire, m.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "si::de_opt::<_, Length>"
    )]
    pub clamp_length: Option<f64>,
    /// A clamp on a jumper held up (a support), and by what.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<Hold>,
    /// A constant horizontal force on the wire here, across the line, N
    /// (the whole bundle's; roadmap O22 item 7, line file version 15):
    /// positive to the **right looking ahead** in the section's order,
    /// square to the span's chord in plan. The same in every weather
    /// case (a tap's pull, a hold-down, a stay). Finite elements only.
    /// (The keys `across` and `along` are a box's sizes: hence the names.)
    #[serde(
        default,
        skip_serializing_if = "is_zero",
        deserialize_with = "si::de::<_, Force>"
    )]
    pub force_across: f64,
    /// A constant horizontal force on the wire here, along the line, N
    /// (the whole bundle's): positive **ahead** in the section's order,
    /// along the span's chord in plan.
    #[serde(
        default,
        skip_serializing_if = "is_zero",
        deserialize_with = "si::de::<_, Force>"
    )]
    pub force_along: f64,
    /// One on each subconductor of a bundle (decided 2026-11-14: the tick
    /// "per subconductor"): its weight, ice and wind count once per
    /// subconductor ([`LineObject::bundle_forces`]), and it is drawn on
    /// each. Else one on the whole bundle (its values the whole
    /// bundle's). A single wire: the same. Line file version 16.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_subconductor: bool,
    /// A clamp's use: a tap clamp or a spacer clamp (none: either). Line
    /// file version 16.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clamp_for: Option<ClampFor>,
}

/// Whether a force is zero (not written).
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(force: &f64) -> bool {
    *force == 0.0
}

impl LineObject {
    /// Whether it carries a constant horizontal force
    /// ([`LineObject::force_across`], [`LineObject::force_along`]).
    pub fn has_force(&self) -> bool {
        self.force_across != 0.0 || self.force_along != 0.0
    }

    /// Its constant force in words: "across 400 N", "across 400 N, along
    /// -120 N" (nothing without one).
    pub fn force_text(&self) -> String {
        let mut parts = Vec::new();
        if self.force_across != 0.0 {
            parts.push(format!("across {} N", self.force_across));
        }
        if self.force_along != 0.0 {
            parts.push(format!("along {} N", self.force_along));
        }
        parts.join(", ")
    }

    /// A body of `weight` N and `shape`.
    pub fn body(weight: f64, shape: Shape) -> Self {
        Self {
            kind: ObjectKind::Body,
            weight,
            shape,
            ..Self::default()
        }
    }

    /// A clamp of `weight` N.
    pub fn clamp(weight: f64) -> Self {
        Self {
            kind: ObjectKind::Clamp,
            weight,
            ..Self::default()
        }
    }

    /// Its values hold.
    pub fn validate(&self) -> Result<(), String> {
        if !(self.weight.is_finite() && self.weight >= 0.0) {
            return Err("weight must be ≥ 0".into());
        }
        if self.drag.is_some_and(|d| !(d.is_finite() && d > 0.0)) {
            return Err("drag must be > 0".into());
        }
        if self
            .clamp_length
            .is_some_and(|l| !(l.is_finite() && l >= 0.0))
        {
            return Err("clamp length must be ≥ 0".into());
        }
        if self.hold.is_some() && self.kind != ObjectKind::Clamp {
            return Err("only a clamp is held (a support)".into());
        }
        if self.clamp_for.is_some() && self.kind != ObjectKind::Clamp {
            return Err("only a clamp is a tap or a spacer clamp".into());
        }
        if !(self.force_across.is_finite() && self.force_along.is_finite()) {
            return Err("force_across and force_along must be numbers".into());
        }
        self.shape.validate()
    }

    /// Downward and horizontal forces, N, on the whole bundle in a case,
    /// on a wire of bare diameter `wire_diameter` (m): its weight and its
    /// ice (the wire's radial ice on its surface, [`Shape::ice_and_wind`]);
    /// the wind on its iced area with its drag. A case with an ice load
    /// but no density ices it as glaze ice of that load
    /// ([`ohl_weather::WeatherCase::radial_ice`]).
    pub fn forces(&self, case: &ohl_weather::WeatherCase, wire_diameter: f64) -> [f64; 2] {
        let (t, rho) = case
            .radial_ice(ohl_core::units::Length::from_si(wire_diameter))
            .map_or((0.0, 0.0), |(t, rho)| (t.si(), rho.si()));
        let (ice, wind) = self.shape.ice_and_wind(t);
        [
            self.weight + ice * rho * ohl_core::units::STANDARD_GRAVITY,
            case.wind_pressure.si() * self.drag.unwrap_or(1.0) * wind,
        ]
    }

    /// How many there are on a bundle of `bundle` subconductors: one on
    /// each when [`LineObject::per_subconductor`], else one.
    pub fn count(&self, bundle: u32) -> u32 {
        if self.per_subconductor {
            bundle.max(1)
        } else {
            1
        }
    }

    /// [`LineObject::forces`] on a bundle of `bundle` subconductors: those
    /// of one × [`LineObject::count`] (each subconductor's ice on its own
    /// clamp, the wind on each without shielding — on the safe side).
    pub fn bundle_forces(
        &self,
        case: &ohl_weather::WeatherCase,
        wire_diameter: f64,
        bundle: u32,
    ) -> [f64; 2] {
        let n = f64::from(self.count(bundle));
        self.forces(case, wire_diameter).map(|f| f * n)
    }

    /// Its weight on a bundle of `bundle` subconductors, N.
    pub fn bundle_weight(&self, bundle: u32) -> f64 {
        self.weight * f64::from(self.count(bundle))
    }

    /// Whether a jumper may start here: a clamp that is not a spacer's.
    pub fn takes_tap(&self) -> bool {
        self.kind == ObjectKind::Clamp && self.clamp_for != Some(ClampFor::Spacer)
    }

    /// Whether a spacer may end here: a clamp that is not a tap's.
    pub fn takes_spacer(&self) -> bool {
        self.kind == ObjectKind::Clamp && self.clamp_for != Some(ClampFor::Tap)
    }

    /// What it is in words: "body", "clamp", "tap clamp", "spacer clamp".
    pub fn kind_text(&self) -> &'static str {
        match (self.kind, self.clamp_for) {
            (ObjectKind::Clamp, Some(c)) => c.as_str(),
            (k, _) => k.as_str(),
        }
    }
}

/// A load spread along a stretch of a span between two of its points
/// (e.g. a heated stretch, a cable lashed on): downward, N/m of the
/// conductor, on the whole bundle (shared by its subconductors) or on
/// each subconductor (`per_subconductor`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadObject {
    /// Label, unique among the section's spread objects.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// The point it starts at (a label of the section's points).
    pub from: String,
    /// The point it ends at, on the same span.
    pub to: String,
    /// The library type it was taken from.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    /// Downward load, N per metre of conductor: the whole bundle's, or
    /// each subconductor's (`per_subconductor`).
    #[serde(deserialize_with = "si::de::<_, ForcePerLength>")]
    pub load: f64,
    /// The load is on each subconductor of a bundle (the whole bundle
    /// carrying `load` × bundle), not once on the whole bundle. A single
    /// wire: the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_subconductor: bool,
}

impl SpreadObject {
    /// Its load on the whole bundle of `bundle` subconductors, N/m.
    pub fn bundle_load(&self, bundle: u32) -> f64 {
        if self.per_subconductor {
            self.load * f64::from(bundle.max(1))
        } else {
            self.load
        }
    }
}

/// A type of the library: a template for objects on points (a body, a
/// clamp) or for spread objects. Read through `ObjectTypeFile`: a key
/// it does not know is refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ObjectTypeFile")]
pub struct ObjectType {
    /// Unique id.
    pub id: String,
    /// Name shown.
    pub name: String,
    /// What it is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// What it makes.
    pub kind: TypeKind,
    /// Weight, N (bodies and clamps).
    #[serde(default, deserialize_with = "si::de::<_, Force>")]
    pub weight: f64,
    /// Shape (bodies, clamps; none: a point).
    #[serde(default, flatten, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    /// Drag coefficient (none: 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drag: Option<f64>,
    /// A clamp's length along the wire, m.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "si::de_opt::<_, Length>"
    )]
    pub clamp_length: Option<f64>,
    /// A spread type's load, N/m.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "si::de_opt::<_, ForcePerLength>"
    )]
    pub load: Option<f64>,
    /// One on each subconductor of a bundle: a spread type's load, or a
    /// body's or clamp's weight, ice and wind (library version 2), taken
    /// by the objects made from it ([`LineObject::per_subconductor`]).
    /// Else once on the whole bundle.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_subconductor: bool,
}

/// What a library type makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeKind {
    /// A body on a point.
    Body,
    /// A clamp on a point, for a tap or a spacer.
    Clamp,
    /// A tap clamp: a jumper starts at it (library version 2).
    TapClamp,
    /// A spacer clamp: an interphase spacer's end (library version 2).
    SpacerClamp,
    /// A spread object between two points.
    Spread,
}

impl TypeKind {
    /// Every kind, in the order offered.
    pub const ALL: [TypeKind; 5] = [
        TypeKind::Body,
        TypeKind::TapClamp,
        TypeKind::SpacerClamp,
        TypeKind::Clamp,
        TypeKind::Spread,
    ];

    /// In words.
    pub fn as_str(self) -> &'static str {
        match self {
            TypeKind::Body => "body",
            TypeKind::Clamp => "clamp",
            TypeKind::TapClamp => "tap clamp",
            TypeKind::SpacerClamp => "spacer clamp",
            TypeKind::Spread => "spread",
        }
    }

    /// The kind of type an object on a point is of.
    pub fn of(o: &LineObject) -> TypeKind {
        match (o.kind, o.clamp_for) {
            (ObjectKind::Body, _) => TypeKind::Body,
            (ObjectKind::Clamp, None) => TypeKind::Clamp,
            (ObjectKind::Clamp, Some(ClampFor::Tap)) => TypeKind::TapClamp,
            (ObjectKind::Clamp, Some(ClampFor::Spacer)) => TypeKind::SpacerClamp,
        }
    }

    /// The object kind and clamp use it makes (none: a spread).
    pub fn object(self) -> Option<(ObjectKind, Option<ClampFor>)> {
        match self {
            TypeKind::Body => Some((ObjectKind::Body, None)),
            TypeKind::Clamp => Some((ObjectKind::Clamp, None)),
            TypeKind::TapClamp => Some((ObjectKind::Clamp, Some(ClampFor::Tap))),
            TypeKind::SpacerClamp => Some((ObjectKind::Clamp, Some(ClampFor::Spacer))),
            TypeKind::Spread => None,
        }
    }
}

impl ObjectType {
    /// The object on a point it makes (none: a spread type).
    pub fn object(&self) -> Option<LineObject> {
        let (kind, clamp_for) = self.kind.object()?;
        Some(LineObject {
            kind,
            clamp_for,
            per_subconductor: self.per_subconductor,
            type_id: Some(self.id.clone()),
            weight: self.weight,
            shape: self.shape.unwrap_or_default(),
            drag: self.drag,
            clamp_length: self.clamp_length,
            hold: None,
            // A constant force is the point's, never a type's.
            force_across: 0.0,
            force_along: 0.0,
        })
    }
}

/// File format id of a library of point and spread loads.
pub const OBJECT_FILE_FORMAT: &str = "ohl-point-spread-loads";
/// Newest version read: 2 adds the tap and spacer clamps' kinds
/// (`kind = "tap_clamp"`, `"spacer_clamp"`) and `per_subconductor` on a
/// body or a clamp (decided 2026-11-14), written only by a library that
/// uses them (else 1).
pub const OBJECT_FILE_VERSION: u32 = 2;
/// File extension.
pub const OBJECT_FILE_EXTENSION: &str = "ohlload";

/// A library of point and spread load types (`.ohlload`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectLibrary {
    /// Format id.
    #[serde(default)]
    pub format: Option<String>,
    /// Version.
    #[serde(default)]
    pub version: Option<u32>,
    /// Name.
    #[serde(default)]
    pub name: String,
    /// The types.
    #[serde(default, rename = "type")]
    pub types: Vec<ObjectType>,
}

impl ObjectLibrary {
    /// Parses and checks a library file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let lib: ObjectLibrary = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            lib.format.as_deref(),
            lib.version,
            OBJECT_FILE_FORMAT,
            OBJECT_FILE_VERSION,
            "point and spread loads",
        )?;
        lib.validate()?;
        Ok(lib)
    }

    /// Reads a library file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// As a library file.
    pub fn to_text(&self) -> String {
        let mut out = self.clone();
        out.format = Some(OBJECT_FILE_FORMAT.into());
        // The oldest version that holds it.
        let new = self.types.iter().any(|t| {
            matches!(t.kind, TypeKind::TapClamp | TypeKind::SpacerClamp)
                || (t.kind != TypeKind::Spread && t.per_subconductor)
        });
        out.version = Some(if new { OBJECT_FILE_VERSION } else { 1 });
        toml::to_string(&out).expect("a library serialises")
    }

    /// The type of id `id`.
    pub fn get(&self, id: &str) -> Option<&ObjectType> {
        self.types.iter().find(|t| t.id == id)
    }

    /// Its types hold: ids unique, values not negative, a spread type
    /// with a load.
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = std::collections::BTreeSet::new();
        for t in &self.types {
            if t.id.is_empty() || !ids.insert(t.id.as_str()) {
                return Err(format!("type \"{}\": ids must be given and unique", t.id));
            }
            let bad = |m: String| format!("type {}: {m}", t.id);
            match t.object() {
                Some(o) => o.validate().map_err(bad)?,
                None => {
                    if !t.load.is_some_and(|l| l.is_finite() && l >= 0.0) {
                        return Err(bad("a spread type needs a load ≥ 0 N/m".into()));
                    }
                }
            }
        }
        Ok(())
    }

    /// The shipped templates (`libraries/objects/templates.ohlload`).
    pub fn templates() -> Self {
        Self::parse(include_str!("../../../libraries/objects/templates.ohlload"))
            .expect("the shipped templates read")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_core::units::{Length, Stress, Temperature};

    fn iced(t: f64, wind: f64) -> ohl_weather::WeatherCase {
        let mut c = ohl_weather::WeatherCase::still("c", Temperature::from_celsius(0.0));
        c.ice_thickness = Length::from_si(t);
        c.wind_pressure = Stress::from_si(wind);
        c
    }

    /// The shapes: a sphere as point loads were (shell of ice, iced
    /// projected circle); a cylinder along the wire its side, across its
    /// end; a box its side along × height; a point nothing.
    #[test]
    fn shapes_take_ice_and_wind() {
        use std::f64::consts::PI;
        let (d, t) = (0.6, 0.01);
        let s = LineObject::body(100.0, Shape::Sphere { diameter: d });
        let case = iced(t, 500.0);
        let rho = case
            .radial_ice(ohl_core::units::Length::from_si(0.03))
            .unwrap()
            .1
            .si();
        let [down, across] = s.forces(&case, 0.03);
        let ice = PI / 6.0
            * ((d + 2.0 * t).powi(3) - d.powi(3))
            * rho
            * ohl_core::units::STANDARD_GRAVITY;
        assert!((down - 100.0 - ice).abs() < 1e-6 * ice.max(1.0), "{down}");
        assert!((across - 500.0 * PI / 4.0 * (d + 2.0 * t).powi(2)).abs() < 1e-9);
        let side = Shape::Cylinder {
            diameter: 0.2,
            length: 0.5,
            axis: Axis::Along,
        };
        assert!((side.ice_and_wind(0.0).1 - 0.1).abs() < 1e-12);
        let end = Shape::Cylinder {
            diameter: 0.2,
            length: 0.5,
            axis: Axis::Across,
        };
        assert!((end.ice_and_wind(0.0).1 - PI * 0.01).abs() < 1e-12);
        let b = Shape::Box {
            along: 0.3,
            across: 0.2,
            height: 0.4,
        };
        assert!((b.ice_and_wind(0.0).1 - 0.12).abs() < 1e-12);
        assert_eq!(Shape::Point.ice_and_wind(0.02), (0.0, 0.0));
        // The whole shell with its edges (2026-12-24): 0.1 m x 0.3 m under
        // 30 mm of glaze ice 43.7 N (a layer on the surface: 29.5 N); a box
        // by its sizes.
        let small = Shape::Cylinder {
            diameter: 0.1,
            length: 0.3,
            axis: Axis::Along,
        };
        let newtons = small.ice_and_wind(0.03).0 * 913.0 * ohl_core::units::STANDARD_GRAVITY;
        assert!((newtons - 43.71).abs() < 0.01, "{newtons}");
        let shell = 0.36 * 0.26 * 0.46 - 0.3 * 0.2 * 0.4;
        assert!((b.ice_and_wind(0.03).0 - shell).abs() < 1e-12);
        assert!(
            Shape::Sphere { diameter: -1.0 }.validate().is_err()
                && LineObject {
                    drag: Some(0.0),
                    ..LineObject::default()
                }
                .validate()
                .is_err()
        );
    }

    /// The shipped templates read; written and read back the same; a
    /// type makes its object (its id kept); wrong libraries refused.
    #[test]
    fn the_library_of_templates() {
        let lib = ObjectLibrary::templates();
        assert!(lib.types.len() >= 6);
        assert_eq!(
            ObjectLibrary::parse(&lib.to_text()).unwrap().types,
            lib.types
        );
        let ball = lib
            .types
            .iter()
            .find(|t| matches!(t.shape, Some(Shape::Sphere { .. })))
            .unwrap();
        let o = ball.object().unwrap();
        assert_eq!(o.type_id.as_deref(), Some(ball.id.as_str()));
        // The tap and the spacer clamp: kinds of their own, one on each
        // subconductor (decided 2026-11-14); the library written as
        // version 2 then.
        for kind in [TypeKind::TapClamp, TypeKind::SpacerClamp] {
            let t = lib.types.iter().find(|t| t.kind == kind).unwrap();
            let o = t.object().unwrap();
            assert!(o.per_subconductor && o.kind == ObjectKind::Clamp);
        }
        assert!(lib.to_text().contains("version = 2"));
        assert!(
            lib.types
                .iter()
                .any(|t| t.kind == TypeKind::Spread && t.object().is_none())
        );
        let mut twice = lib.clone();
        twice.types.push(twice.types[0].clone());
        assert!(twice.validate().is_err());
        assert!(ObjectLibrary::parse("format = \"x\"").is_err());
    }
}

#[cfg(test)]
mod legacy_tests {
    use crate::{Line, ObjectKind, Shape};

    /// A line file of before points and objects: its point loads become
    /// points (`L1`…) holding a body (a sphere of the load's diameter, its
    /// label the point's description), its spread loads two bare points
    /// and a spread between them; written back without the old fields; the
    /// forces the same.
    #[test]
    fn older_point_and_spread_loads_are_read_into_points_and_objects() {
        let example = Line::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        let mut old = serde_json::to_value(&example.sections[0]).unwrap();
        let o = old.as_object_mut().unwrap();
        o.remove("span_points");
        o.remove("spreads");
        o.insert(
            "loads".into(),
            serde_json::json!([
                {"span": 0, "fraction": 0.5, "vertical": 70.0, "label": "ball", "diameter": 0.6},
                {"span": 0, "distance": 30.0, "vertical": 50.0, "wind_area": 0.2}
            ]),
        );
        o.insert(
            "spread_loads".into(),
            serde_json::json!([
                {"span": 0, "start": {"fraction": 0.1}, "end": {"distance": 50.0}, "load": 12.5, "label": "tray"}
            ]),
        );
        let text = old.to_string();
        let s: crate::Section = serde_json::from_str(&text).unwrap();
        assert_eq!(s.span_points.len(), 4);
        let l1 = &s.span_points[0];
        assert_eq!((l1.label.as_str(), l1.description.as_str()), ("L1", "ball"));
        let o = l1.object.as_ref().unwrap();
        assert_eq!(o.kind, ObjectKind::Body);
        assert_eq!((o.weight, o.shape), (70.0, Shape::Sphere { diameter: 0.6 }));
        let o2 = s.span_points[1].object.as_ref().unwrap();
        assert!(matches!(o2.shape, Shape::Areas { wind_area, .. } if wind_area == 0.2));
        assert_eq!(s.span_points[1].at.distance(), Some(30.0));
        assert_eq!(s.spreads.len(), 1);
        let r = &s.spread_loads()[0];
        assert_eq!(
            (r.start.fraction(), r.end.distance(), r.load),
            (Some(0.1), Some(50.0), 12.5)
        );
        let written = serde_json::to_string(&s).unwrap();
        assert!(!written.contains("\"loads\"") && !written.contains("spread_loads"));
        assert_eq!(serde_json::from_str::<crate::Section>(&written).unwrap(), s);
        // (Its forces: as the old point load's, `a_marker_ball_takes_wind_and_ice`.)
        // The example line (older form) reads.
        assert!(example.sections[0].objects().next().is_some());
    }

    /// `per_subconductor` is written only when set, and read back.
    #[test]
    fn per_subconductor_is_an_optional_key() {
        let mut s = super::SpreadObject {
            from: "A".into(),
            to: "B".into(),
            load: 5.0,
            ..Default::default()
        };
        let text = serde_json::to_string(&s).unwrap();
        assert!(!text.contains("per_subconductor"), "{text}");
        s.per_subconductor = true;
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains("\"per_subconductor\":true"), "{text}");
        assert_eq!(
            serde_json::from_str::<super::SpreadObject>(&text).unwrap(),
            s
        );
    }

    /// A spread type may say its load is on each subconductor; a body or
    /// a clamp too (decided 2026-11-14: library version 2), its objects
    /// then counted once per subconductor; a library without them is
    /// written as version 1, for older programs.
    #[test]
    fn a_spread_type_may_be_per_subconductor() {
        let head = "format = \"ohl-point-spread-loads\"\nversion = 1\n[[type]]\nid = \"x\"\nname = \"x\"\n";
        let lib = super::ObjectLibrary::parse(&format!(
            "{head}kind = \"spread\"\nload = 3.0\nper_subconductor = true"
        ))
        .unwrap();
        assert!(lib.types[0].per_subconductor);
        assert_eq!(super::ObjectLibrary::parse(&lib.to_text()).unwrap(), lib);
        assert!(lib.to_text().contains("version = 1"));
        let body = super::ObjectLibrary::parse(&format!(
            "{head}kind = \"tap_clamp\"\nweight = 30.0\nper_subconductor = true"
        ))
        .unwrap();
        let o = body.types[0].object().unwrap();
        assert_eq!(o.clamp_for, Some(super::ClampFor::Tap));
        assert_eq!(
            (o.count(4), o.bundle_weight(4), o.bundle_weight(1)),
            (4, 120.0, 30.0)
        );
        assert!(body.to_text().contains("version = 2"));
        assert_eq!(
            super::ObjectLibrary::parse(&body.to_text()).unwrap().types,
            body.types
        );
    }

    /// Library values may carry their unit; plain numbers are SI.
    #[test]
    fn library_values_take_units() {
        let lib = super::ObjectLibrary::parse(
            r#"
format = "ohl-point-spread-loads"
version = 1
[[type]]
id = "ball"
name = "Ball"
kind = "body"
weight = "0.07 kN"
shape = "sphere"
diameter = "600 mm"
[[type]]
id = "light"
name = "Light"
kind = "body"
weight = 150.0
shape = "cylinder"
diameter = "250 mm"
length = 0.6
[[type]]
id = "clamp"
name = "Clamp"
kind = "clamp"
weight = "20 N"
clamp_length = "150 mm"
[[type]]
id = "tray"
name = "Tray"
kind = "spread"
load = "0.0125 kN/m"
"#,
        );
        let e = lib.as_ref().err().cloned().unwrap_or_default();
        let lib = lib.expect(&e);
        let o = lib.types[0].object().unwrap();
        assert!((o.weight - 70.0).abs() < 1e-9);
        assert_eq!(o.shape, Shape::Sphere { diameter: 0.6 });
        assert!(
            matches!(lib.types[1].shape, Some(Shape::Cylinder { diameter, length, .. }) if (diameter - 0.25).abs() < 1e-12 && length == 0.6)
        );
        assert!(lib.types[3].load.is_some_and(|l| (l - 12.5).abs() < 1e-9));
        // A unit of the wrong kind is refused.
        assert!(
            super::ObjectLibrary::parse(
                "[[type]]\nid = \"x\"\nname = \"x\"\nkind = \"body\"\nweight = \"3 m\""
            )
            .is_err()
        );
    }

    /// An object's keys are checked: a typo, a size of another shape, a
    /// missing size are said.
    #[test]
    fn object_keys_are_checked() {
        let read = |t: &str| serde_json::from_str::<super::LineObject>(t);
        let o = read(r#"{"kind":"body","weight":5,"shape":"sphere","diameter":0.3}"#).unwrap();
        assert_eq!(o.shape, Shape::Sphere { diameter: 0.3 });
        assert_eq!(read(r#"{"kind":"clamp"}"#).unwrap().shape, Shape::Point);
        let e = read(r#"{"kind":"body","wieght":5}"#)
            .unwrap_err()
            .to_string();
        assert!(e.contains("wieght"), "{e}");
        let e = read(r#"{"shape":"sphere","diameter":0.3,"length":1}"#)
            .unwrap_err()
            .to_string();
        assert!(e.contains("length is not a size of a sphere"), "{e}");
        let e = read(r#"{"shape":"box","along":1}"#)
            .unwrap_err()
            .to_string();
        assert!(e.contains("needs its across"), "{e}");
        // Written and read back.
        let text = serde_json::to_string(&o).unwrap();
        assert_eq!(read(&text).unwrap(), o);
    }
}
