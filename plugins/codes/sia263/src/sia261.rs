// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **SIA 261:2014** (*Actions sur les structures porteuses*): the values of
//! the wind and the snow on a structure (`structure-load-values`,
//! 2026-12-22, O4 stage 2), which OpenOHL's core had until then
//! (`ohl_structures_fe::wind_law`, `ohl_line::local::snow_on_ground`, the
//! snow defaults of `ohl_loads::options`): the same values and words.
//!
//! - **Tableau 71** (p. 109) and **Tableau 72** (p. 110): the force
//!   coefficient of a profile and of a pole's shaft, the largest over what
//!   the program does not look up (the wind's angle to the profile, the
//!   member's slenderness, the Reynolds number), on the table's reference
//!   width h.
//! - **Tableau 74** (p. 112): the inclination factors by β, the angle
//!   between the wind and the bar's normal. Nothing beyond 60°: OpenOHL
//!   tapers there (an assumption, `docs/theory/structure-wind.md`).
//! - **5.2.6, (10)**: the snow on the ground from the reference altitude;
//!   **5.3.4, 5.2.4, 5.2.5**: μ, C_e, C_T where none is given.
//!
//! Data only: OpenOHL applies it.

/// The standard, as results name it.
pub const TITLE: &str = "SIA 261:2014";

/// The width a force coefficient is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference {
    /// The larger of the profile's extents (the table's h).
    LargerExtent,
    /// The diameter.
    Diameter,
    /// A polygonal tube's width across its corners.
    AcrossCorners,
}

/// A profile's force coefficient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForceCoefficient {
    /// The shape, as section libraries name it.
    pub shape: &'static str,
    /// Two angles back to back: for back legs up to this share of the
    /// width (none: any).
    pub back_legs_up_to: Option<f64>,
    /// The largest |c_f1| or |c_f2| of the table.
    pub coefficient: f64,
    /// The width it is on.
    pub reference: Reference,
    /// Where it comes from.
    pub source: &'static str,
}

const fn coefficient(
    shape: &'static str,
    coefficient: f64,
    reference: Reference,
    source: &'static str,
) -> ForceCoefficient {
    ForceCoefficient {
        shape,
        back_legs_up_to: None,
        coefficient,
        reference,
        source,
    }
}

/// Tableau 71, the angles: the largest |c_f1| or |c_f2| over the tabulated
/// wind angles φ (0°, 45°, 90°, 135°, 180°) — unequal legs 0.5 h × h: 2.0;
/// equal legs: 2.1 (c_f1 at φ = 45°).
const ANGLE: f64 = 2.1;
const ANGLE_SOURCE: &str =
    "Tab. 71 (p. 109), angles: the largest c_f over the wind's angles, on the longer leg";
/// Tableau 71, the boxes (0.5 h × h: 2.1 at φ = 0°; h × h: 2.0) — the
/// larger, also for a polygonal tube (not in the table: an assumption).
const BOX: f64 = 2.1;
/// Tableau 71, two angles in a star (a cross, 0.1 h apart): 1.75 (c_f1 at
/// φ = 0°).
const CROSS: f64 = 1.75;
const CROSS_SOURCE: &str =
    "Tab. 71 (p. 109), angles in a star (cross): the largest c_f, on the larger extent";
/// Tableau 72: smooth or slightly rough bars and tubes for
/// d·√q_p0·(z/10)^α_r ≤ 0.07 — the largest of the table for them (0.5 and
/// 0.7 above 0.07).
const ROUND: f64 = 1.2;
const ROUND_SOURCE: &str = "Tab. 72 (p. 110), bars and tubes: the largest c_f (d·√q_p0·(z/10)^α_r ≤ 0.07), on the \
     diameter";

/// The force coefficients by shape. A `general` section has none: no shape.
pub const COEFFICIENTS: [ForceCoefficient; 13] = [
    coefficient("equal_angle", ANGLE, Reference::LargerExtent, ANGLE_SOURCE),
    coefficient(
        "unequal_angle",
        ANGLE,
        Reference::LargerExtent,
        ANGLE_SOURCE,
    ),
    // The channel (flanges 0.43 h): 2.05 (c_f1 at φ = 0°).
    coefficient(
        "channel",
        2.05,
        Reference::LargerExtent,
        "Tab. 71 (p. 109), channel: the largest c_f, on the larger of height and width",
    ),
    // The I sections (flanges 0.48 h: 2.05 at φ = 0°; flanges h: 1.9 at
    // φ = 90°) — the larger.
    coefficient(
        "i_section",
        2.05,
        Reference::LargerExtent,
        "Tab. 71 (p. 109), I sections: the largest c_f, on the larger of height and width",
    ),
    // Two channels with their flanges facing, closed by plates (1.6 h
    // wide): c_f2 2.2 at φ = 90°; taken with the I sections' for two
    // channels back to back (not in the table): the larger.
    coefficient(
        "double_channel",
        2.2,
        Reference::LargerExtent,
        "Tab. 71 (p. 109), not tabulated: the largest c_f of the I sections and the two channels, \
         on the larger extent",
    ),
    coefficient(
        "rectangular_hollow",
        BOX,
        Reference::LargerExtent,
        "Tab. 71 (p. 109), boxes: the largest c_f, on the longer side",
    ),
    coefficient(
        "polygonal_hollow",
        BOX,
        Reference::AcrossCorners,
        "Tab. 71 (p. 109), not tabulated: the boxes' largest c_f (an assumption), on the width \
         across the corners",
    ),
    // Two angles back to back as a T (outstanding legs 0.45 h of the flange
    // h, 0.1 h apart): 1.6 (c_f1 at φ = 0°). The table's T is 0.45 h: taken
    // up to 0.5.
    ForceCoefficient {
        shape: "double_angle",
        back_legs_up_to: Some(0.5),
        coefficient: 1.6,
        reference: Reference::LargerExtent,
        source: "Tab. 71 (p. 109), two angles back to back (T): the largest c_f, on the larger \
                 extent",
    },
    // The T of two angles with a plate 1.1 h between them: 2.4 (c_f2 at
    // φ = 135°) — for longer back legs (the larger).
    coefficient(
        "double_angle",
        2.4,
        Reference::LargerExtent,
        "Tab. 71 (p. 109), two angles back to back with long back legs: the largest c_f of the T \
         shapes, on the larger extent",
    ),
    coefficient("star_angle", CROSS, Reference::LargerExtent, CROSS_SOURCE),
    coefficient("cross_angle", CROSS, Reference::LargerExtent, CROSS_SOURCE),
    coefficient("circular_hollow", ROUND, Reference::Diameter, ROUND_SOURCE),
    coefficient("round_bar", ROUND, Reference::Diameter, ROUND_SOURCE),
];

/// Tableau 71, the flat plate (0.1 h × h): 2.0 (c_f1 at φ = 0°) — the least
/// drag of a gusset plate whose members take a coefficient of the table.
pub const PLATE: f64 = 2.0;

/// A round pole shaft: Tableau 72's largest (the check's pressure is
/// factored and the surface's roughness not known, so the lower values are
/// not taken).
pub const ROUND_SHAFT: (f64, &str) = (ROUND, "Tab. 72, round bars and tubes, the largest");

/// A polygonal pole shaft, which the standard does not cover: the member
/// wind's polygonal tube.
pub const POLYGONAL_SHAFT: (f64, &str) = (
    BOX,
    "Tab. 71, boxes, the larger; not in the table: assumed, conservative",
);

/// An inclination factor by β.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inclination {
    /// Its rows, a value per angle of [`BETA`].
    pub rows: &'static [[f64; 5]],
    /// The profiles, in the table's words.
    pub profiles: &'static str,
    /// Its name.
    pub name: &'static str,
}

/// Tableau 74, "Coefficients pour treillis spatiaux": β (degrees between
/// the wind and the bar's normal) of both tables.
pub const BETA: [f64; 5] = [0.0, 15.0, 30.0, 45.0, 60.0];
/// The table and its page.
pub const TAB74: (&str, &str) = ("Tab. 74", "p. 112");

/// Tableau 74, sharp-edged profiles ("profilés à arêtes vives"): the
/// reduction factor c_red.
pub const SHARP_EDGED: Inclination = Inclination {
    rows: &[[1.0, 0.98, 0.93, 0.88, 0.8]],
    profiles: "sharp-edged profiles",
    name: "c_red",
};

/// Tableau 74, round bars: c_β for d·√q_p0·(z/10)^α_r ≤ 0.07 and > 0.07.
pub const ROUND_BARS: Inclination = Inclination {
    rows: &[[1.2, 1.16, 1.04, 0.85, 0.6], [0.6, 0.58, 0.53, 0.42, 0.28]],
    profiles: "round bars",
    name: "c_β/c_β(0)",
};

/// 5.2.6, formula (10): s_k = [1 + (h_0/350)²] · 0.4 kN/m² ≥ 0.9 kN/m², h_0
/// the reference altitude, m (Annex D: the altitude with the regional
/// correction). Not for structures above 2000 m (5.1.4: site studies).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundSnow {
    /// N/m².
    pub base: f64,
    /// m.
    pub altitude: f64,
    /// N/m².
    pub least: f64,
    /// The formula.
    pub source: &'static str,
    /// Up to which altitude, m, by which clause, and what above it.
    pub up_to: (f64, &'static str, &'static str),
}

/// See [`GroundSnow`].
pub const GROUND_SNOW: GroundSnow = GroundSnow {
    base: 400.0,
    altitude: 350.0,
    least: 900.0,
    source: "(10)",
    up_to: (2000.0, "5.1.4", "studies of the site"),
};

/// A coefficient of the snow load (9): its value, clause and condition.
pub type SnowCoefficient = (f64, &'static str, &'static str);
/// 5.3.4: μ where the snow cannot slide off.
pub const SHAPE: SnowCoefficient = (0.8, "5.3.4", "where the snow cannot slide off");
/// 5.2.4: C_e for normal exposure.
pub const EXPOSURE: SnowCoefficient = (1.0, "5.2.4", "for normal exposure");
/// 5.2.5: C_T.
pub const THERMAL: SnowCoefficient = (1.0, "5.2.5", "");

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shape of the section libraries but `general` has its
    /// coefficient, the last entry of each for any profile of it.
    #[test]
    fn every_shape_has_its_coefficient() {
        for shape in ohl_sections::wind::SHAPE_NAMES {
            let last = COEFFICIENTS.iter().rfind(|c| c.shape == shape);
            assert_eq!(last.is_none(), shape == "general", "{shape}");
            assert!(last.is_none_or(|c| c.back_legs_up_to.is_none()), "{shape}");
        }
    }

    /// The tables as read from the standard.
    #[test]
    fn the_tables_as_read() {
        assert_eq!(SHARP_EDGED.rows, [[1.0, 0.98, 0.93, 0.88, 0.8]]);
        assert_eq!(ROUND_BARS.rows[0], [1.2, 1.16, 1.04, 0.85, 0.6]);
        assert_eq!(ROUND_BARS.rows[1], [0.6, 0.58, 0.53, 0.42, 0.28]);
        // (10) by hand: 1000 m gives [1 + (1000/350)²] 0.4 = 3.665 kN/m².
        let g = GROUND_SNOW;
        let s = (1.0 + (1000.0 / g.altitude) * (1000.0 / g.altitude)) * g.base;
        assert!((s - 3665.3).abs() < 0.1 && s > g.least, "{s}");
    }
}
