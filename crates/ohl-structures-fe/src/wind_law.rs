// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The member wind's force law on one member (decided 2026-11-15; theory:
//! `docs/theory/structure-wind.md`): the **inclination factor** k(β) on
//! the force normal to a member inclined to the wind, and the **default
//! force coefficient** of a profile whose drag factor nobody gave.
//!
//! **The values are a standard's, given as data** ([`WindValues`]; since
//! 2026-12-22, roadmap O4 stage 2): this crate holds none. OpenOHL takes
//! those of the bundled plugin `sia263` (SIA 261:2014 Tableaux 71, 72 and
//! 74, `ohl_member_check::load_values`), asked once per process and handed
//! to every wind as an argument ([`WindSource`]).
//!
//! - **Inclination** (β the angle between the wind and the member's
//!   normal, 90° − θ, θ between the wind and the member's axis): the
//!   shape's curve from the section library's `[wind] inclination`, else
//!   the standard's ([`Curve`]) — its sharp-edged profiles' for every shape
//!   that is not round, its round bars' for round bars and tubes —, never
//!   below sin θ (= cos β, the projected area). Beyond the standard's last
//!   angle (60° in SIA 261, θ < 30°) its factor there is tapered with the
//!   projected area, k(60°) · sin θ / sin 30° (decided 2026-11-15, an
//!   assumption: continuous at 30°, 0 along the wind, never below sin θ;
//!   holding it was rejected — it put unphysical sideways forces on members
//!   nearly along the wind).
//!   `[wind] member_law = "sin2"` keeps the cross-flow law (k = sin²θ) for
//!   comparison only.
//! - **Force coefficient** of a profile when no drag factor is given at
//!   all (no face drag, no drag for its shape, no `[analysis] drag`): the
//!   standard's for its shape ([`WindValues::code_drag`]) on the standard's
//!   reference width h — so the force q·c·h·L whatever the wind's angle to
//!   the profile.
//! - **No values** (the plugin missing or failing): the inclination factor
//!   1 (the full force: conservative) and the generic drag factor 1, said
//!   NOT ON THE SAFE SIDE with why ([`crate::wind`]).

use std::f64::consts::PI;

use ohl_core::units::Angle;
use ohl_sections::{MemberLaw, Section, Shape, StructureWind};

/// The standard's values for the wind on a structure, or why there are
/// none.
pub type WindSource<'a> = Result<&'a WindValues, &'a str>;

/// The width of a profile a force coefficient is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceWidth {
    /// The larger of the profile's extents along the section's y and z (an
    /// angle's longer leg, an I section's height or width).
    LargerExtent,
    /// The outside diameter of a round bar or tube.
    Diameter,
    /// A polygonal tube's width across its corners.
    AcrossCorners,
}

/// A standard's force coefficient of a profile shape.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceCoefficient {
    /// The shape (its name in files).
    pub shape: String,
    /// Two angles back to back: for back legs up to this share of the
    /// width (none: any).
    pub back_legs_up_to: Option<f64>,
    /// The force coefficient.
    pub coefficient: f64,
    /// The width it is on.
    pub reference: ReferenceWidth,
    /// Where it comes from, in words (table, page, which value).
    pub source: String,
}

/// A standard's inclination factor by β: linear between the angles.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    /// β, degrees, rising from 0, below 90.
    pub angles: Vec<f64>,
    /// Rows of a value per angle, each taken as its ratio to its value at
    /// β = 0; the largest of the rows counts.
    pub rows: Vec<Vec<f64>>,
    /// The table ("Tab. 74").
    pub table: String,
    /// Its page ("p. 112").
    pub page: String,
    /// The profiles it is for, in the table's words.
    pub profiles: String,
    /// The factor's name ("c_red").
    pub name: String,
    /// The first row in words ([`Curve::words`]), made once: every wind's
    /// notes hold them.
    words: String,
}

/// The force coefficient of a pole's shaft without a drag factor.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaftCoefficient {
    /// The force coefficient.
    pub coefficient: f64,
    /// Where it comes from, in words.
    pub source: String,
}

/// The values a standard gives for the wind on a structure's members and on
/// a pole's shaft.
#[derive(Debug, Clone, PartialEq)]
pub struct WindValues {
    /// The standard, as results name it.
    pub standard: String,
    /// The force coefficients by shape: the first entry of a shape that
    /// applies is taken (a shape without one: the generic drag).
    pub coefficients: Vec<ForceCoefficient>,
    /// The least drag of a gusset plate whose members take one of them.
    pub plate: f64,
    /// The inclination factor of sharp-edged profiles: every shape that is
    /// not round.
    pub sharp_edged: Curve,
    /// The inclination factor of round bars and tubes.
    pub round: Curve,
    /// A round pole's coefficient, on its diameter.
    pub round_shaft: ShaftCoefficient,
    /// A polygonal pole's, on its width across the corners.
    pub polygonal_shaft: ShaftCoefficient,
}

/// Whether a shape is round: a round bar or a circular tube.
pub fn is_round(shape: &str) -> bool {
    matches!(shape, "round_bar" | "circular_hollow")
}

/// Where an inclination factor comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InclinationFrom {
    /// The shape's curve in the section library's `[wind] inclination`.
    Data,
    /// The standard's sharp-edged profiles.
    Sharp,
    /// The standard's round bars: sin θ, raised to its ratio.
    Round,
    /// The comparison law sin²θ (`member_law = "sin2"`).
    Sin2,
    /// The standard's values are missing: the full force, factor 1.
    Full,
}

/// An inclination factor and how it was found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inclined {
    /// The factor on the force normal to the member (1: the member normal
    /// to the wind).
    pub k: f64,
    /// Where it comes from.
    pub from: InclinationFrom,
    /// β is beyond the curve's last angle: its factor there tapered with
    /// the projected area.
    pub beyond: bool,
}

/// β in degrees from sin θ (θ between the wind and the member's axis).
pub fn beta_degrees(sin_theta: f64) -> f64 {
    sin_theta.clamp(0.0, 1.0).acos().to_degrees()
}

impl Curve {
    /// The curve of a table: `angles` rising from 0 to below 90 (two at
    /// least), a value per angle in each of the `rows` (one at least), the
    /// first of each not 0 — as `ohl_plugins::load_values` checks it.
    pub fn new(
        angles: Vec<f64>,
        rows: Vec<Vec<f64>>,
        table: String,
        page: String,
        profiles: String,
        name: String,
    ) -> Self {
        let mut c = Self {
            angles,
            rows,
            table,
            page,
            profiles,
            name,
            words: String::new(),
        };
        c.words = c.in_words();
        c
    }

    /// The last angle, degrees.
    fn last(&self) -> f64 {
        self.angles.last().copied().unwrap_or(0.0)
    }

    /// The factor at β (degrees): the largest of the rows' ratios to their
    /// value at β = 0, at least cos β (the projected area; SIA 261's
    /// straight line from 1.0 at 0° to 0.98 at 15° lies up to 0.3 % below
    /// it between 0° and about 9°, and its round bars' ratios differ from it by
    /// up to 2 %); beyond the last angle β_n the factor there times cos β /
    /// cos β_n, never below cos β.
    pub fn at(&self, beta: f64) -> f64 {
        let last = self.last();
        let b = beta.clamp(0.0, last);
        // The angles are few: the last one not above b, but for the end.
        let k = self.angles[1..self.angles.len() - 1]
            .iter()
            .take_while(|a| **a <= b)
            .count();
        let t = (b - self.angles[k]) / (self.angles[k + 1] - self.angles[k]);
        let at = self
            .rows
            .iter()
            .map(|r| (r[k] + t * (r[k + 1] - r[k])) / r[0])
            .fold(b.to_radians().cos(), f64::max);
        if beta <= last {
            return at;
        }
        let c = beta.min(90.0).to_radians().cos().max(0.0);
        (at * c / last.to_radians().cos()).max(c)
    }

    /// Whether β is beyond the last angle (the factor tapered).
    pub fn beyond(&self, beta: f64) -> bool {
        beta > self.last() + 1e-9
    }

    /// The table with its page, in words.
    pub fn table_and_page(&self) -> String {
        format!("{} ({})", self.table, self.page)
    }

    /// The first row in words: its name, the values and their angles, and
    /// what is taken beyond the last one.
    pub fn words(&self) -> &str {
        &self.words
    }

    fn in_words(&self) -> String {
        let list = |xs: &[f64], decimals: bool| {
            xs.iter()
                .map(|x| {
                    if decimals {
                        format!("{x:?}")
                    } else {
                        format!("{x}")
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let (row, last) = (&self.rows[0], self.last());
        let taper = row[row.len() - 1] / row[0] / last.to_radians().cos();
        format!(
            "{}, {}: {} {} at β = {}°, beyond {last}° (no value given) {} sin θ (an assumption: \
             tapered with the projected area)",
            self.table_and_page(),
            self.profiles,
            self.name,
            list(row, true),
            list(&self.angles, false),
            (taper * 1e6).round() / 1e6
        )
    }
}

/// The inclination factor of a member of shape `shape` (its name in
/// files) at sin θ, with the section library's `[wind]` (`data`), else by
/// the standard's `values`.
pub fn inclination(
    shape: &str,
    sin_theta: f64,
    data: Option<&StructureWind>,
    values: WindSource,
) -> Inclined {
    let law = data.map_or(MemberLaw::default(), |d| d.member_law);
    if law == MemberLaw::Sin2 {
        return Inclined {
            k: sin_theta * sin_theta,
            from: InclinationFrom::Sin2,
            beyond: false,
        };
    }
    let beta = beta_degrees(sin_theta);
    if let Some(curve) = data.and_then(|d| d.inclination_of(shape)) {
        return Inclined {
            k: curve.at(beta),
            from: InclinationFrom::Data,
            beyond: curve.beyond(beta),
        };
    }
    let Ok(values) = values else {
        return Inclined {
            k: 1.0,
            from: InclinationFrom::Full,
            beyond: false,
        };
    };
    let (curve, from) = if is_round(shape) {
        (&values.round, InclinationFrom::Round)
    } else {
        (&values.sharp_edged, InclinationFrom::Sharp)
    };
    Inclined {
        k: curve.at(beta),
        from,
        beyond: curve.beyond(beta),
    }
}

/// A standard's force coefficient of one profile: the force on a member
/// normal to the wind is q × `coefficient` × `reference` × L.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodeDrag<'a> {
    /// The force coefficient.
    pub coefficient: f64,
    /// The reference width it is on (the table's h), m.
    pub reference: f64,
    /// Where it comes from, in words (table, page, which value).
    pub source: &'a str,
}

impl CodeDrag<'_> {
    /// The drag factor on a projected width `width` (m) giving the same
    /// force: coefficient × reference / width.
    pub fn on_width(&self, width: f64) -> f64 {
        if width > 0.0 {
            self.coefficient * self.reference / width
        } else {
            self.coefficient
        }
    }
}

/// A regular polygon's width across flats over its width across corners,
/// cos(π / n).
pub(crate) fn flats_over_corners(sides: u32) -> f64 {
    (PI / f64::from(sides.max(3))).cos()
}

impl WindValues {
    /// The force coefficient of a profile with its reference width. None
    /// for a shape the standard has none for (a `general` section has no
    /// shape: the generic drag).
    pub fn code_drag(&self, section: &Section) -> Option<CodeDrag<'_>> {
        let along_z = section.wind_width(Angle::from_degrees(0.0));
        let along_y = section.wind_width(Angle::from_degrees(90.0));
        let shape = section.shape.as_str();
        // Two angles back to back: the back-to-back legs (along z) over the
        // width (along y).
        let c = self.coefficients.iter().find(|c| {
            c.shape == shape && c.back_legs_up_to.is_none_or(|x| along_z <= x * along_y)
        })?;
        let extent = along_z.max(along_y);
        let reference = match (c.reference, &section.shape) {
            (ReferenceWidth::Diameter, Shape::CircularHollow { d, .. } | Shape::RoundBar { d }) => {
                *d
            }
            (ReferenceWidth::AcrossCorners, Shape::PolygonalHollow { sides, d, .. }) => {
                d / flats_over_corners(*sides)
            }
            // A diameter or corners of a shape that has none: its larger
            // extent.
            _ => extent,
        };
        Some(CodeDrag {
            coefficient: c.coefficient,
            reference,
            source: &c.source,
        })
    }

    /// The drag factor of a pole's shaft on its diameter (across flats of
    /// `sides`; none: round): the round shaft's coefficient; the polygonal
    /// shaft's on its width across the corners, D / cos(π / n), so c /
    /// cos(π / n) — the member wind's force per metre of the same shape.
    pub fn shaft_drag(&self, sides: Option<u32>) -> f64 {
        match sides {
            None => self.round_shaft.coefficient,
            Some(n) => self.polygonal_shaft.coefficient / flats_over_corners(n),
        }
    }
}
