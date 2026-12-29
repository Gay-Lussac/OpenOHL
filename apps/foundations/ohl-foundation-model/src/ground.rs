// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground at a site (`*.ohlgr`, one profile per file): its layers from
//! the surface down, the groundwater, and who looked at it on site.
//!
//! ```toml
//! format = "ohl-ground"
//! version = 1                      # 2 with `surface`, 3 with `borders_within`
//! id = "BH-3"
//! name = "Borehole 3 (invented)"
//! origin = "report"                # of every value without its own
//! source = "Ground report 2026-04"
//! position = [2600000.0, 1200000.0, 455.2]   # optional
//! crs = "EPSG:2056"                # optional: the system of `position`
//! slope = "8 deg"                  # of the surface; not given is said
//! slope_direction = "90 deg"       # it falls to, clockwise from the line ahead
//! not_counted_to = "0.4 m"         # optional: frost, ploughing, a trench
//! dug_away_to = "0.8 m"            # optional: beside a footing, see below
//! level_beside = "3 m"             # optional: level downhill before it falls away
//! level_uphill = "5 m"             # optional: level uphill before it rises
//! strength_left = 0.6              # optional: of ground that has slipped
//! borders_within = "0.5 m"         # optional, version 3: how near they are known
//! surface = { downhill = "40 m", uphill = "25 m" }   # optional, version 2
//!
//! [site_check]                     # optional: not given is said
//! by = "A. Example"
//! date = "2026-05-12"
//!
//! [water]                          # not given: taken at the surface, said
//! depth = "2.1 m"                  # highest level; or none_down_to = "6 m"
//! slope = "3 deg"                  # optional, of its level, as a layer's
//! slope_direction = "90 deg"
//! floods = false                   # frequent floods
//!
//! [[layer]]
//! name = "Topsoil"
//! to = "0.4 m"                     # depth of its underside; the last: how
//!                                  # deep it was looked at, it goes on
//! slope = "3 deg"                  # optional, of its underside, see below
//! slope_direction = "120 deg"      # it falls to, as the surface's
//! weight = "17 kN/m3"
//!
//! [[layer]]
//! name = "Moraine"
//! weight = "20 kN/m3"
//! weight_saturated = "21 kN/m3"
//! friction_angle = { value = "34 deg", origin = "test", source = "sample 4" }
//! cohesion = "5 kPa"
//! bond_strength = { value = "150 kPa", origin = "test" }   # on a micropile's grout
//! ```
//!
//! Depths are below the surface, straight down, in the middle of the
//! structure. An underside, or the water, without a `slope` of its own goes
//! along with the surface: as deep under every foot. One with its own is a
//! plane, and lies otherwise under each foot; `0 deg` is level. Where two
//! undersides cross, the upper one goes on and the layer between ends
//! ([`GroundProfile::under`]).
//!
//! In place of these depths a ground can have several boreholes
//! ([`crate::boreholes`]).
//!
//! `dug_away_to`: as deep as the
//! ground beside a footing may be dug away or washed out one day; what lies
//! above does not help against sliding and tipping. Not given:
//! `not_counted_to`; neither: the ground beside is not counted at all.
//!
//! `strength_left`: the share of its strength ground has after it slipped
//! once, of the tangent of its friction angles, its cohesion, its undrained,
//! bond and rock strengths and the friction beside a foundation. Its weight
//! and stiffness stay.

//!
//! `borders_within`: the borders between its layers may lie so much higher or
//! lower than written, for the buckling of micropiles. A file with it is of
//! version 3.
//!
//! `surface`: the surface along its fall, for the slope as a whole
//! ([`SurfaceAlong`]). How far it goes on at its `slope` from the structure's
//! middle, or points of it (distance, downhill above 0, and height). Beyond
//! the ends it is level. A file with it is of version 2; all others stay
//! version 1.
//!
//! ```toml
//! surface = { points = [["-25 m", "9 m"], ["0 m", "0 m"], ["12 m", "-4 m"], ["18 m", "-11 m"]] }
//! ```

use ohl_core::units::{Angle, Length, Stress};
use serde::{Deserialize, Serialize};

use crate::boreholes::{Between, Borehole, Stood};
use crate::origin::{Given, Missing, Origin};
use crate::problem::{Problem, Problems};
use crate::relief::Relief;
use crate::units::{ForcePerVolume, WATER};

/// `format` of a ground file.
pub const GROUND_FILE_FORMAT: &str = "ohl-ground";
/// Newest format version read.
pub const GROUND_FILE_VERSION: u32 = 3;
/// The version [`GroundProfile::surface`] came with.
pub const SURFACE_SINCE_VERSION: u32 = 2;
/// The version [`GroundProfile::borders_within`] came with.
pub const BORDERS_SINCE_VERSION: u32 = 3;
/// File extension of ground profiles.
pub const GROUND_FILE_EXTENSION: &str = "ohlgr";

/// The ground at a site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundProfile {
    /// `"ohl-ground"` (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// Unique id.
    pub id: String,
    /// Name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Where its values come from, unless one says otherwise.
    pub origin: Origin,
    /// The document they are in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// Where it was taken: east, north, height of the surface, m, in the
    /// coordinate system `crs`; without one, the line's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 3]>,
    /// The coordinate system of `position`, as the line names its own
    /// (`"EPSG:2056"`). None: taken as the line's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crs: Option<String>,
    /// The steepest slope of the surface at the site (0: level); none: not
    /// given, said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope: Option<Given<Angle>>,
    /// The way it falls to, from the line's direction ahead, clockwise seen
    /// from above; none: not given, said where the ground slopes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope_direction: Option<Given<Angle>>,
    /// How far from the foundation's edge the ground is level before it falls
    /// away; none: the slope starts under it. It says nothing of the ground
    /// uphill, as on a terrace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_beside: Option<Given<Length>>,
    /// How far from the foundation's edge the ground is level before it rises
    /// uphill; none: it rises at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_uphill: Option<Given<Length>>,
    /// The surface along its fall; none: not given, and the slope as a whole
    /// is not calculated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceAlong>,
    /// The ground from the surface down to here is not counted on (frost,
    /// ploughing, a trench to come): the surface is taken there. None: all
    /// of it counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_counted_to: Option<Given<Length>>,
    /// As deep as the ground beside a footing may be dug away or washed out
    /// one day: what is above does not push against it (0: it all stays).
    /// None: [`Self::not_counted_to`]; neither: the ground beside is not
    /// counted against sliding and tipping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dug_away_to: Option<Given<Length>>,
    /// The share of its strength left after it has slipped, above 0 and up
    /// to 1. None: it has not slipped, or what is left is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength_left: Option<Given<f64>>,
    /// So much higher or lower than given the borders between its layers may
    /// lie, 0 where they are known. None: not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borders_within: Option<Given<Length>>,
    /// What the strengths in it were already taken times
    /// ([`Self::weakened`]); never in a file.
    #[serde(skip)]
    pub taken_times: Option<f64>,
    /// The ground checked on site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_check: Option<SiteCheck>,
    /// The groundwater; none: not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water: Option<Water>,
    /// The layers from the surface down.
    #[serde(rename = "layer")]
    pub layers: Vec<Layer>,
    /// Where they were found, with their depths; none: the layers have
    /// their own.
    #[serde(rename = "borehole", default, skip_serializing_if = "Vec::is_empty")]
    pub boreholes: Vec<Borehole>,
    /// Those as a structure sees them ([`Self::at_site`]); never in a file.
    #[serde(skip)]
    pub(crate) stood: Option<Stood>,
    /// The surface round a structure by its line's terrain, for the slope as
    /// a whole where [`Self::surface`] is not given; never in a file.
    #[serde(skip)]
    pub relief: Option<Relief>,
}

/// The surface along the way it falls, from the structure's middle: either
/// how far it goes on at its slope, or points of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceAlong {
    /// How far downhill it falls at [`GroundProfile::slope`]; level beyond.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downhill: Option<Length>,
    /// How far uphill it rises at that slope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uphill: Option<Length>,
    /// Its points, uphill first: how far along the fall (downhill above 0)
    /// and how high. Straight between them, level beyond.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[Length; 2]>,
    /// Where it comes from; none: the ground's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// The document it is in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

impl SurfaceAlong {
    /// Its points, uphill first: distance along the fall and height above the
    /// surface in the structure's middle, m. `slope`: of the surface there,
    /// rad.
    pub fn line(&self, slope: f64) -> Vec<[f64; 2]> {
        if self.points.is_empty() {
            let [up, down] = [self.uphill, self.downhill].map(|l| l.map_or(0.0, Length::si));
            return vec![[-up, up * slope.tan()], [down, -down * slope.tan()]];
        }
        let points: Vec<[f64; 2]> = self.points.iter().map(|p| p.map(Length::si)).collect();
        let zero = height_on(&points, 0.0);
        points.iter().map(|p| [p[0], p[1] - zero]).collect()
    }

    fn check(&self, out: &mut Problems) {
        let lengths = [("downhill", self.downhill), ("uphill", self.uphill)];
        for (what, l) in lengths {
            if l.is_some_and(|l| !(l.si().is_finite() && l.si() >= 0.0)) {
                out.say(&format!("surface.{what}"), format!("{what} is below 0"));
            }
        }
        let given = lengths.iter().filter(|l| l.1.is_some()).count();
        if self.points.is_empty() {
            if given < 2 {
                out.say(
                    "surface",
                    "surface takes both `downhill` and `uphill`, or `points`",
                );
            }
            return;
        }
        if given > 0 {
            out.say_with(
                "surface.points",
                &["surface.downhill", "surface.uphill"],
                "surface takes either `points` or `downhill` and `uphill`",
            );
        }
        let p = &self.points;
        if p.iter().flatten().any(|v| !v.si().is_finite()) {
            out.say("surface.points", "a point of the surface is not a number");
        } else if p.windows(2).any(|w| w[1][0].si() - w[0][0].si() < 0.01) {
            out.say(
                "surface.points",
                "the points of the surface go downhill one after the other, at least 1 cm apart",
            );
        } else if p[0][0].si() > 0.0 || p[p.len() - 1][0].si() < 0.0 || p.len() < 2 {
            out.say(
                "surface.points",
                "the points of the surface begin uphill of the structure's middle (below 0 m) \
                 and end downhill of it (above 0 m)",
            );
        }
    }
}

/// The height of the line through `points` at `s`: straight between them,
/// level beyond.
pub fn height_on(points: &[[f64; 2]], s: f64) -> f64 {
    let k = points.partition_point(|p| p[0] < s);
    match (k.checked_sub(1).map(|k| points[k]), points.get(k)) {
        (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (s - a[0]) / (b[0] - a[0]),
        (Some(a), None) => a[1],
        (None, Some(b)) => b[1],
        (None, None) => 0.0,
    }
}

/// Who checked the ground on site, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteCheck {
    /// Who.
    pub by: String,
    /// When.
    pub date: String,
}

/// The groundwater: its highest level, or none found down to a depth.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    /// Depth of its highest level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<Given<Length>>,
    /// None found down to this depth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub none_down_to: Option<Given<Length>>,
    /// The slope of its level (0: level); none: it goes along with the
    /// surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope: Option<Given<Angle>>,
    /// The way that falls to, as [`GroundProfile::slope_direction`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope_direction: Option<Given<Angle>>,
    /// The site is flooded frequently: the water then at the surface.
    #[serde(default)]
    pub floods: bool,
}

/// One layer. Values not given are missing, not zero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// Name.
    pub name: String,
    /// Depth of its underside; of the last layer, which goes on: how deep the
    /// ground was looked at (none: not said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Length>,
    /// The slope of its underside (0: level); none: it goes along with the
    /// surface, as deep everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope: Option<Given<Angle>>,
    /// The way that falls to, as [`GroundProfile::slope_direction`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope_direction: Option<Given<Angle>>,
    /// Weight per volume above the groundwater.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<Given<ForcePerVolume>>,
    /// Weight per volume full of water (without buoyancy).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_saturated: Option<Given<ForcePerVolume>>,
    /// Effective angle of friction φ'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friction_angle: Option<Given<Angle>>,
    /// Effective cohesion c'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cohesion: Option<Given<Stress>>,
    /// Undrained shear strength c_u.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undrained_strength: Option<Given<Stress>>,
    /// Stiffness in one-dimensional compression (oedometer modulus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stiffness: Option<Given<Stress>>,
    /// The highest stiffness to be expected there, `stiffness` being the
    /// lowest: beams between footings can bend more on stiffer ground. Asked
    /// for by a frame only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stiffness_upper: Option<Given<Stress>>,
    /// Poisson's ratio of the drained ground, from 0 to below 0.5: with
    /// `stiffness` how far a footing settles and tilts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poisson_ratio: Option<Given<f64>>,
    /// Modulus of subgrade reaction at 2 m depth, growing with the depth in
    /// proportion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subgrade_at_2m: Option<Given<ForcePerVolume>>,
    /// Modulus of subgrade reaction, the same at every depth of the layer
    /// (instead of `subgrade_at_2m`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subgrade_constant: Option<Given<ForcePerVolume>>,
    /// Rock: its compressive strength.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rock_strength: Option<Given<Stress>>,
    /// The most this layer holds on the grout of a micropile, per area of
    /// the drilled hole's side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond_strength: Option<Given<Stress>>,
    /// In a column between boreholes: the other layers that can be there,
    /// where this one is taken as the weaker. In no file.
    #[serde(skip)]
    pub instead: Vec<Instead>,
}

/// A layer that can be there in place of the weaker one that is taken: how
/// stiff the ground can be all the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Instead {
    /// Its name.
    pub name: String,
    /// Down to where it can be, m deep; infinite: nobody saw its end.
    pub to: f64,
    /// Its [`Layer::stiffness_upper`].
    pub stiffness_upper: Option<Given<Stress>>,
    /// Its [`Layer::poisson_ratio`].
    pub poisson_ratio: Option<Given<f64>>,
}

impl Layer {
    /// Its base in `out` is the layer's.
    fn check(&self, out: &mut Problems) {
        let volume = |v: &Option<Given<ForcePerVolume>>| v.as_ref().map(|v| v.value.si());
        let stress = |v: &Option<Given<Stress>>| v.as_ref().map(|v| v.value.si());
        for (what, v) in [
            ("weight", volume(&self.weight)),
            ("weight_saturated", volume(&self.weight_saturated)),
            ("subgrade_at_2m", volume(&self.subgrade_at_2m)),
            ("subgrade_constant", volume(&self.subgrade_constant)),
            ("stiffness", stress(&self.stiffness)),
            ("rock_strength", stress(&self.rock_strength)),
            ("bond_strength", stress(&self.bond_strength)),
        ] {
            if let Some(v) = v {
                out.positive(what, what, v);
            }
        }
        for (what, v) in [
            ("cohesion", stress(&self.cohesion)),
            ("undrained_strength", stress(&self.undrained_strength)),
        ] {
            if v.is_some_and(|v| !(v.is_finite() && v >= 0.0)) {
                out.say(what, format!("{what} is below 0"));
            }
        }
        if let Some(up) = &self.stiffness_upper
            && !(up.value.si().is_finite()
                && (self.stiffness.as_ref()).is_some_and(|low| up.value >= low.value))
        {
            out.say_with(
                "stiffness_upper",
                &["stiffness"],
                "stiffness_upper goes with stiffness and is not below it",
            );
        }
        if (self.poisson_ratio.as_ref()).is_some_and(|v| !(0.0..0.5).contains(&v.value)) {
            out.say("poisson_ratio", "poisson_ratio from 0 to below 0.5");
        }
        if (self.friction_angle.as_ref())
            .is_some_and(|v| !(0.0..std::f64::consts::FRAC_PI_2).contains(&v.value.si()))
        {
            out.say("friction_angle", "friction_angle from 0 to below 90 deg");
        }
        if self.subgrade_at_2m.is_some() && self.subgrade_constant.is_some() {
            out.say_with(
                "subgrade_constant",
                &["subgrade_at_2m"],
                "either subgrade_at_2m, growing with the depth, or subgrade_constant",
            );
        }
        if let (Some(w), Some(s)) = (&self.weight, &self.weight_saturated)
            && s.value < w.value
        {
            out.say_with(
                "weight_saturated",
                &["weight"],
                format!(
                    "weight_saturated {} is less than weight {}",
                    s.value, w.value
                ),
            );
        }
    }
}

/// How much higher a plane falling by `slope` towards `direction`
/// (clockwise from the line ahead) lies at `at` (right of the line and
/// ahead, m) than in the middle, m. None: it falls, and not said where to.
fn rises(
    slope: Option<&Given<Angle>>,
    direction: Option<&Given<Angle>>,
    at: [f64; 2],
) -> Option<f64> {
    let steep = slope.map_or(0.0, |s| s.value.si().tan());
    if steep == 0.0 {
        return Some(0.0);
    }
    let (right, ahead) = direction?.value.si().sin_cos();
    Some(-steep * (at[0] * right + at[1] * ahead))
}

/// A plane of the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plane {
    /// The surface.
    Surface,
    /// The underside of a layer, by its index.
    Underside(usize),
    /// The groundwater, where its depth is given.
    Water,
}

/// Whether a plane's own slope can be: from level to below upright, and
/// said where to.
fn own_slope(out: &mut Problems, base: &str, of: [&Option<Given<Angle>>; 2]) {
    let [slope, direction] = of;
    let key = |k: &str| format!("{base}{k}");
    if (slope.as_ref()).is_some_and(|v| !(0.0..std::f64::consts::FRAC_PI_2).contains(&v.value.si()))
    {
        out.say(&key("slope"), "slope from 0 to below 90 deg");
    }
    if direction
        .as_ref()
        .is_some_and(|v| !v.value.si().is_finite())
    {
        out.say(&key("slope_direction"), "slope_direction is not a number");
    }
    let falls = slope.as_ref().is_some_and(|v| v.value.si() != 0.0);
    if falls && direction.is_none() {
        out.say(
            &key("slope_direction"),
            "slope_direction, the way it falls to, goes with a slope",
        );
    }
    if slope.is_none() && direction.is_some() {
        out.say(&key("slope"), "slope goes with slope_direction");
    }
}

/// The angle whose tangent is `times` as large.
pub fn less_steep(angle: Angle, times: f64) -> Angle {
    Angle::from_si((times * angle.si().tan()).atan())
}

/// The groundwater a calculation takes, with why.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterTaken {
    /// Its depth, m; none: none within the depth asked for.
    pub depth: Option<f64>,
    /// Said in the result when it is not a found level.
    pub note: Option<String>,
}

impl GroundProfile {
    /// How far from `at` (east, north, height, m, in the system `crs`) it was
    /// taken, m, measured level: a ground is known where it was looked at,
    /// and how high the surface is there says nothing of how far that is.
    /// The error says why the distance is not known.
    pub fn distance_to(&self, at: [f64; 3], crs: Option<&str>) -> Result<f64, String> {
        let near =
            |all: &mut dyn Iterator<Item = [f64; 2]>| all.map(|[x, y]| x.hypot(y)).reduce(f64::min);
        // (From the structure they were measured from.)
        if let Some(d) = near(&mut self.boreholes.iter().filter_map(|b| b.at)) {
            return Ok(d);
        }
        let from = |p: [f64; 2]| [p[0] - at[0], p[1] - at[1]];
        let mut places = (self.boreholes.iter().filter_map(|b| b.position)).map(from);
        let own = self.position.map(|p| from([p[0], p[1]]));
        let Some(d) = near(&mut places).or_else(|| near(&mut own.into_iter())) else {
            return Err("not known: the ground does not say where it was taken".into());
        };
        self.same_system(crs)
            .map_err(|e| format!("not known: {e}"))?;
        d.is_finite()
            .then_some(d)
            .ok_or_else(|| "not known: a place is not a number".into())
    }

    /// Whether its places are in the line's system `crs`; the error says why
    /// not, or why that is not known.
    pub(crate) fn same_system(&self, crs: Option<&str>) -> Result<(), String> {
        let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
        match (self.crs.as_deref(), crs) {
            (Some(own), Some(line)) if !same(own, line) => Err(format!(
                "the ground's place is in {own}, the line in {line}"
            )),
            (Some(own), None) => Err(format!(
                "the ground's place is in {own}, the line does not say its system"
            )),
            _ => Ok(()),
        }
    }

    /// It with the surface falling by `slope` towards `falls_to` by `source`,
    /// a map's value; none: it says a slope itself, and that counts.
    pub fn on_surface(&self, slope: Angle, falls_to: Angle, source: &str) -> Option<Self> {
        if self.slope.is_some() {
            return None;
        }
        let given = |value: Angle| {
            Some(Given {
                value,
                origin: Some(Origin::Map),
                source: source.to_owned(),
            })
        };
        Some(Self {
            slope: given(slope),
            slope_direction: given(falls_to),
            ..self.clone()
        })
    }

    /// Whether an underside or the water has a slope of its own, or there are
    /// boreholes, so that it lies otherwise under each foot.
    pub fn lies_uneven(&self) -> bool {
        !self.boreholes.is_empty()
            || self
                .layers
                .iter()
                .any(|l| l.to.is_some() && l.slope.is_some())
            || (self.water.as_ref()).is_some_and(|w| w.depth.is_some() && w.slope.is_some())
    }

    /// How much higher the surface lies at `at` (right of the line and
    /// ahead of the structure's middle, m) than in the middle, m; none: it
    /// slopes, or may, and the way it falls to is not given.
    pub fn surface_at(&self, at: [f64; 2]) -> Option<f64> {
        // (Not given: straight between the boreholes, by their heights.)
        if self.slope.is_none() && !self.boreholes.is_empty() {
            return self.between_rises(at);
        }
        rises(
            Some(self.slope.as_ref()?),
            self.slope_direction.as_ref(),
            at,
        )
    }

    /// How high `plane` lies at `at` above the surface in the structure's
    /// middle, m, as if it went on through the others; none: there is no
    /// such plane, or as [`Self::surface_at`]. A slope not given is taken
    /// as level where nothing slopes by itself.
    pub fn height_of(&self, plane: Plane, at: [f64; 2]) -> Option<f64> {
        if !self.boreholes.is_empty() {
            let surface = self.surface_at(at).unwrap_or(0.0);
            let down = match plane {
                Plane::Surface => 0.0,
                Plane::Underside(k) => self.under(at).ok()?.layers.get(k)?.to?.si(),
                Plane::Water => self.under(at).ok()?.water?.depth?.value.si(),
            };
            return Some(surface - down);
        }
        let surface = || match self.slope {
            None if !self.lies_uneven() => Some(0.0),
            _ => self.surface_at(at),
        };
        let own = |depth: f64, slope: Option<&Given<Angle>>, way: Option<&Given<Angle>>| {
            let up = slope.map_or_else(surface, |s| rises(Some(s), way, at))?;
            Some(up - depth)
        };
        match plane {
            Plane::Surface => surface(),
            Plane::Underside(k) => {
                let l = self.layers.get(k)?;
                own(l.to?.si(), l.slope.as_ref(), l.slope_direction.as_ref())
            }
            Plane::Water => {
                let w = self.water.as_ref()?;
                let depth = w.depth.as_ref()?.value.si();
                own(depth, w.slope.as_ref(), w.slope_direction.as_ref())
            }
        }
    }

    /// The ground straight down at `at` (right of the line and ahead of the
    /// structure's middle, m), as one whose undersides and water all go
    /// along with the surface:
    ///
    /// \\( d_k(x, y) = d_k + z_s(x, y) - z_k(x, y) \\), with the heights
    /// \\( z = -\tan\beta\,(x \sin\alpha + y \cos\alpha) \\) of a plane that
    /// falls by β towards α.
    ///
    /// Its layers keep their numbers: one that is not there is 0 m thick.
    /// The error says what is missing for it. With boreholes: as they say it
    /// ([`Self::under_of`]).
    pub fn under(&self, at: [f64; 2]) -> Result<Self, String> {
        self.under_of(at).map(|(g, _)| g)
    }

    /// [`Self::under`] between boreholes, where the surface there lies `rise` m
    /// higher than in the structure's middle.
    pub fn under_at(&self, at: [f64; 2], rise: f64) -> Result<Self, String> {
        self.between(at, Some(rise)).map(|(g, _)| g)
    }

    /// [`Self::under`], and how the place lies between the boreholes (none:
    /// it has none).
    pub fn under_of(&self, at: [f64; 2]) -> Result<(Self, Option<Between>), String> {
        if !self.boreholes.is_empty() {
            return self.between(at, None).map(|(g, b)| (g, Some(b)));
        }
        self.under_planes(at).map(|g| (g, None))
    }

    fn under_planes(&self, at: [f64; 2]) -> Result<Self, String> {
        if !self.lies_uneven() {
            return Ok(self.clone());
        }
        let surface = self.surface_at(at).ok_or_else(|| {
            format!(
                "ground {}: a layer or the water slopes by itself, and how deep it lies under \
                 each foot asks for the surface's `slope` and `slope_direction` too (0 deg: level)",
                self.id
            )
        })?;
        // (None: said by the check, a slope without its direction.)
        let depth = |plane: Plane| {
            (self.height_of(plane, at).map(|z| (surface - z).max(0.0)))
                .ok_or_else(|| format!("ground {}: a slope without its direction", self.id))
        };
        let mut out = self.clone();
        let mut above = 0.0;
        for (k, l) in out.layers.iter_mut().enumerate() {
            (l.slope, l.slope_direction) = (None, None);
            if l.to.is_some() {
                above = depth(Plane::Underside(k))?.max(above);
                l.to = Some(Length::from_si(above));
            }
        }
        if let Some(w) = &mut out.water {
            (w.slope, w.slope_direction) = (None, None);
            if let Some(d) = &mut w.depth {
                d.value = Length::from_si(depth(Plane::Water)?);
            }
        }
        Ok(out)
    }

    /// The ground with the strengths that are left after it slipped; none:
    /// nothing is said of that, or they are taken already.
    pub fn weakened(&self) -> Option<Self> {
        let left = self.strength_left.as_ref()?.value;
        if self.taken_times.is_some() {
            return None;
        }
        let mut out = self.clone();
        out.taken_times = Some(left);
        for l in &mut out.layers {
            if let Some(v) = &mut l.friction_angle {
                v.value = less_steep(v.value, left);
            }
            for v in [
                &mut l.cohesion,
                &mut l.undrained_strength,
                &mut l.rock_strength,
                &mut l.bond_strength,
            ]
            .into_iter()
            .flatten()
            {
                v.value = Stress::from_si(left * v.value.si());
            }
        }
        Some(out)
    }

    /// Parses and checks a file.
    pub fn parse(text: &str) -> Result<Self, String> {
        // (First: of a file of a newer program its version is said, not the
        // first word that is not known here.)
        if let Ok(v) = toml::from_str::<toml::Table>(text) {
            let version = v.get("version").and_then(toml::Value::as_integer);
            ohl_core::files::check_header(
                v.get("format").and_then(toml::Value::as_str),
                version.and_then(|v| u32::try_from(v).ok()),
                GROUND_FILE_FORMAT,
                GROUND_FILE_VERSION,
                "ground",
            )?;
        }
        let g: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        for (there, what, since) in [
            (g.surface.is_some(), "surface", SURFACE_SINCE_VERSION),
            (
                g.borders_within.is_some(),
                "borders_within",
                BORDERS_SINCE_VERSION,
            ),
        ] {
            if there && g.version.is_some_and(|v| v < since) {
                return Err(format!("ground {}: `{what}` needs version = {since}", g.id));
            }
        }
        g.check()?;
        Ok(g)
    }

    /// Whether its values can be: depths going down, weights above 0, an
    /// angle of friction below a right angle. The error is the first of
    /// [`Self::problems`].
    pub fn check(&self) -> Result<(), String> {
        self.found().first()
    }

    /// All its values that cannot be, each with the value it is said of.
    pub fn problems(&self) -> Vec<Problem> {
        self.found().all
    }

    fn found(&self) -> Problems {
        let mut out = Problems::default();
        if self.id.trim().is_empty() {
            out.say("id", "ground without an id");
        }
        let ground = format!("ground {}", self.id);
        out.of.clone_from(&ground);
        if self.layers.is_empty() {
            out.say("layer", "no layer");
        }
        let mut top = 0.0;
        let drilled = !self.boreholes.is_empty();
        for (k, l) in self.layers.iter().enumerate() {
            out.of = self.layer_name(k);
            out.base = format!("layer.{k}");
            if drilled {
                l.check(&mut out);
                continue;
            }
            match l.to.map(Length::si) {
                Some(to) if to.is_finite() && to > top => top = to,
                Some(to) => {
                    out.say("to", format!("to {to} m is not below its top, {top} m"));
                    if k > 0 {
                        out.also_with([format!("layer.{}.to", k - 1)]);
                    }
                }
                None if k + 1 == self.layers.len() => {}
                None => out.say("to", "`to`, the depth of its underside, is missing"),
            }
            if l.to.is_none() && (l.slope.is_some() || l.slope_direction.is_some()) {
                out.say_with(
                    "slope",
                    &["slope_direction"],
                    "the last layer has no underside that could slope",
                );
            }
            own_slope(&mut out, "", [&l.slope, &l.slope_direction]);
            l.check(&mut out);
        }
        out.base.clear();
        out.of = ground;
        self.check_boreholes(&mut out);
        let angle = |v: &Given<Angle>| (0.0..std::f64::consts::FRAC_PI_2).contains(&v.value.si());
        if self.slope.as_ref().is_some_and(|v| !angle(v)) {
            out.say("slope", "slope from 0 to below 90 deg");
        }
        if (self.slope_direction.as_ref()).is_some_and(|v| !v.value.si().is_finite()) {
            out.say("slope_direction", "slope_direction is not a number");
        }
        if (self.strength_left.as_ref()).is_some_and(|v| !(v.value > 0.0 && v.value <= 1.0)) {
            out.say(
                "strength_left",
                "strength_left is a share: above 0, up to 1",
            );
        }
        if let Some(s) = &self.surface {
            s.check(&mut out);
        }
        let depth = |d: &Given<Length>| d.value.si().is_finite() && d.value.si() >= 0.0;
        for (what, d) in [
            ("not_counted_to", &self.not_counted_to),
            ("dug_away_to", &self.dug_away_to),
            ("level_beside", &self.level_beside),
            ("level_uphill", &self.level_uphill),
            ("borders_within", &self.borders_within),
        ] {
            if d.as_ref().is_some_and(|d| !depth(d)) {
                out.say(what, format!("{what} is below 0"));
            }
        }
        if let Some(w) = &self.water {
            if !drilled && w.depth.is_some() == w.none_down_to.is_some() {
                out.say("water", "water takes either depth or none_down_to");
            }
            for (at, d) in [
                ("water.depth", &w.depth),
                ("water.none_down_to", &w.none_down_to),
            ] {
                if d.as_ref().is_some_and(|d| !depth(d)) {
                    out.say(at, "the water's depth is below 0");
                }
            }
            if w.depth.is_none() && (w.slope.is_some() || w.slope_direction.is_some()) {
                out.say_with(
                    "water.slope",
                    &["water.slope_direction"],
                    "a slope of the water goes with its depth",
                );
            }
            own_slope(&mut out, "water.", [&w.slope, &w.slope_direction]);
        }
        out
    }

    /// "layer 2 (Moraine) of ground BH-3".
    pub fn layer_name(&self, k: usize) -> String {
        let name = self.layers.get(k).map_or("", |l| l.name.as_str());
        format!("layer {} ({name}) of ground {}", k + 1, self.id)
    }

    /// The layer at `depth` (on a boundary: the upper one).
    pub fn layer_at(&self, depth: f64) -> usize {
        self.layers
            .iter()
            .position(|l| l.to.is_none_or(|t| depth <= t.si()))
            .unwrap_or(self.layers.len().saturating_sub(1))
    }

    /// The groundwater to calculate with, down to `depth` m. Not known, or
    /// not looked for deep enough: at the surface and at the depth looked
    /// at, the safe side for weights and buoyancy.
    pub fn water_taken(&self, depth: f64) -> WaterTaken {
        let Some(w) = &self.water else {
            return WaterTaken {
                depth: Some(0.0),
                note: Some(format!(
                    "ground {}: groundwater not known, taken at the surface (safe side)",
                    self.id
                )),
            };
        };
        if w.floods {
            return WaterTaken {
                depth: Some(0.0),
                note: Some(format!(
                    "ground {}: frequent floods, the water taken at the surface",
                    self.id
                )),
            };
        }
        if let Some(d) = &w.depth {
            return WaterTaken {
                depth: Some(d.value.si()),
                note: None,
            };
        }
        let none = w.none_down_to.as_ref().map_or(0.0, |d| d.value.si());
        if none >= depth {
            return WaterTaken {
                depth: None,
                note: None,
            };
        }
        WaterTaken {
            depth: Some(none),
            note: Some(format!(
                "ground {}: looked for groundwater down to {none:.1} m only, taken there (safe \
                 side)",
                self.id
            )),
        }
    }

    /// The same ground with the water taken for `depth` m lowered to there;
    /// none: it stands no higher anyway.
    pub fn water_lowered(&self, depth: Length) -> Option<Self> {
        self.water_taken(depth.si())
            .depth
            .filter(|w| *w < depth.si())?;
        Some(Self {
            water: Some(Water {
                depth: Some(Given::plain(depth)),
                none_down_to: None,
                slope: None,
                slope_direction: None,
                floods: false,
            }),
            ..self.clone()
        })
    }

    /// The weight per volume of layer `k`, N/m³: above the water as given;
    /// below it the saturated weight less the water's (no saturated weight
    /// given: the one above the water, which is less, the safe side where
    /// the ground's weight resists).
    pub fn weight(&self, k: usize, below_water: bool) -> Result<f64, Missing> {
        let l = &self.layers[k];
        let dry = l.weight.as_ref().map(|v| v.value.si());
        let full = l.weight_saturated.as_ref().map(|v| v.value.si());
        let v = if below_water {
            full.or(dry).map(|w| (w - WATER.si()).max(0.0))
        } else {
            dry
        };
        v.ok_or_else(|| Missing {
            what: "weight".into(),
            of: self.layer_name(k),
        })
    }

    /// The effective vertical stress at `depth` m, Pa, with the water at
    /// `water` m (none: none above `depth`):
    ///
    /// \\( \sigma'_v = \sum_i \gamma_i \, \Delta z_i \\), with
    /// \\( \gamma' = \gamma_{sat} - \gamma_w \\) below the water.
    pub fn effective_stress(&self, depth: f64, water: Option<f64>) -> Result<f64, Missing> {
        let (mut top, mut sum) = (0.0, 0.0);
        for (k, l) in self.layers.iter().enumerate() {
            let bottom = l.to.map_or(depth, |t| t.si().min(depth));
            if bottom > top {
                let split = water.unwrap_or(f64::INFINITY).clamp(top, bottom);
                if split > top {
                    sum += self.weight(k, false)? * (split - top);
                }
                if bottom > split {
                    sum += self.weight(k, true)? * (bottom - split);
                }
                top = bottom;
            }
            if top >= depth {
                break;
            }
        }
        // (Below the last underside given: the last layer goes on.)
        if depth > top {
            let k = self.layers.len() - 1;
            let split = water.unwrap_or(f64::INFINITY).clamp(top, depth);
            if split > top {
                sum += self.weight(k, false)? * (split - top);
            }
            if depth > split {
                sum += self.weight(k, true)? * (depth - split);
            }
        }
        Ok(sum)
    }

    /// What has still to be confirmed at the site, in words, one per value.
    pub fn to_confirm(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.site_check.is_none() {
            out.push(format!("ground {}: not checked on site", self.id));
        }
        let mut say = |what: &str, at: &str, origin: Option<Origin>| {
            let o = origin.unwrap_or(self.origin);
            if o.to_confirm() {
                out.push(format!("{at}: {what} ({})", o.words()));
            }
        };
        for (k, l) in self.layers.iter().enumerate() {
            let at = self.layer_name(k);
            let o = |v: &Option<Given<ForcePerVolume>>| v.as_ref().map(|v| v.origin);
            let s = |v: &Option<Given<Stress>>| v.as_ref().map(|v| v.origin);
            for (what, v) in [
                ("weight", o(&l.weight)),
                ("saturated weight", o(&l.weight_saturated)),
                (
                    "angle of friction",
                    l.friction_angle.as_ref().map(|v| v.origin),
                ),
                ("cohesion", s(&l.cohesion)),
                ("undrained shear strength", s(&l.undrained_strength)),
                ("stiffness", s(&l.stiffness)),
                ("stiffness_upper", s(&l.stiffness_upper)),
                (
                    "Poisson's ratio",
                    l.poisson_ratio.as_ref().map(|v| v.origin),
                ),
                ("subgrade modulus", o(&l.subgrade_at_2m)),
                ("subgrade modulus", o(&l.subgrade_constant)),
                ("rock strength", s(&l.rock_strength)),
                ("bond strength on a micropile", s(&l.bond_strength)),
                ("slope of its underside", l.slope.as_ref().map(|v| v.origin)),
                (
                    "the way its underside falls to",
                    l.slope_direction.as_ref().map(|v| v.origin),
                ),
            ] {
                if let Some(origin) = v {
                    say(what, &at, origin);
                }
            }
        }
        if let Some(w) = &self.water
            && let Some(d) = w.depth.as_ref().or(w.none_down_to.as_ref())
        {
            say("groundwater", &format!("ground {}", self.id), d.origin);
            for (what, a) in [
                ("slope of the groundwater", &w.slope),
                ("the way the groundwater falls to", &w.slope_direction),
            ] {
                if let Some(a) = a {
                    say(what, &format!("ground {}", self.id), a.origin);
                }
            }
        }
        if let Some(s) = &self.surface {
            say(
                "the surface along its fall",
                &format!("ground {}", self.id),
                s.origin,
            );
        }
        for b in &self.boreholes {
            say(
                "its depths",
                &format!("borehole {} of ground {}", b.name, self.id),
                b.origin,
            );
        }
        for (what, d) in [
            ("depth not counted on", &self.not_counted_to),
            ("depth the ground may be dug away to", &self.dug_away_to),
            (
                "level ground downhill of the foundation",
                &self.level_beside,
            ),
            ("level ground uphill of the foundation", &self.level_uphill),
            (
                "how near the borders of the layers are known",
                &self.borders_within,
            ),
        ] {
            if let Some(d) = d {
                say(what, &format!("ground {}", self.id), d.origin);
            }
        }
        if let Some(v) = &self.strength_left {
            let what = "share of its strength left after a slip";
            say(what, &format!("ground {}", self.id), v.origin);
        }
        match &self.slope {
            Some(a) => say(
                "slope of the surface",
                &format!("ground {}", self.id),
                a.origin,
            ),
            None => out.push(format!(
                "ground {}: slope of the surface not given{}",
                self.id,
                if self.boreholes.iter().any(|b| b.surface.is_some()) {
                    ", taken straight between the boreholes"
                } else {
                    ""
                }
            )),
        }
        let falls = self.slope.as_ref().is_some_and(|a| a.value.si() > 0.0);
        if falls && self.slope_direction.is_none() {
            out.push(format!(
                "ground {}: the way the surface falls to not given",
                self.id
            ));
        }
        for b in &self.boreholes {
            if b.water.is_none() && b.no_water_to.is_none() {
                out.push(format!(
                    "borehole {} of ground {}: groundwater not given",
                    b.name, self.id
                ));
            }
        }
        if self.water.is_none() && self.boreholes.is_empty() {
            out.push(format!("ground {}: groundwater not given", self.id));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"
        format = "ohl-ground"
        version = 1
        id = "BH-3"
        origin = "report"
        source = "Ground report (invented)"
        slope = "0 deg"
        [water]
        depth = "2 m"
        [[layer]]
        name = "Topsoil"
        to = "0.5 m"
        weight = "16 kN/m3"
        [[layer]]
        name = "Moraine"
        weight = "20 kN/m3"
        weight_saturated = "21 kN/m3"
        friction_angle = { value = "34 deg", origin = "typical" }
    "#;

    #[test]
    fn poissons_ratio_is_a_plain_number_below_a_half() {
        let with = |v: &str| {
            GroundProfile::parse(&TEXT.replace(
                "friction_angle =",
                &format!("poisson_ratio = {v}\nfriction_angle ="),
            ))
        };
        let g = with("0.3").unwrap();
        assert_eq!(g.layers[1].poisson_ratio, Some(Given::plain(0.3)));
        let g = with(r#"{ value = 0.25, origin = "typical" }"#).unwrap();
        assert!(g.to_confirm().iter().any(|c| c.contains("Poisson's ratio")));
        assert!(with("0.5").unwrap_err().contains("below 0.5"));
        assert!(with("-0.1").is_err());
    }

    #[test]
    fn a_profile_is_read_with_the_origin_of_each_value() {
        let g = GroundProfile::parse(TEXT).unwrap();
        assert_eq!(g.layers.len(), 2);
        assert_eq!(g.layers[1].weight.as_ref().unwrap().origin, None);
        let c = g.to_confirm();
        assert_eq!(c.len(), 2, "{c:?}");
        assert!(c[0].contains("not checked on site"));
        assert!(c[1].contains("angle of friction") && c[1].contains("typical"));
        let mut bare = g.clone();
        (bare.slope, bare.water) = (None, None);
        let c = bare.to_confirm();
        assert!(
            c.iter()
                .any(|c| c.contains("slope") && c.contains("not given"))
        );
        assert!(c.iter().any(|c| c.contains("groundwater not given")));
        let mut falls = g.clone();
        falls.slope = Some(Given::plain(Angle::from_si(0.1)));
        assert!(falls.to_confirm().iter().any(|c| c.contains("falls to")));
        falls.slope_direction = Some(Given::plain(Angle::from_si(0.0)));
        assert_eq!(falls.to_confirm().len(), 2);
        // The top of the ground not counted on: its origin counts too, and
        // it cannot lie above the surface.
        let with = |v: &str| TEXT.replace("[water]", &format!("not_counted_to = {v}\n[water]"));
        let top =
            GroundProfile::parse(&with("{ value = \"0.4 m\", origin = \"assumed\" }")).unwrap();
        assert!(
            top.to_confirm()
                .iter()
                .any(|c| c.contains("not counted on"))
        );
        assert!(GroundProfile::parse(&with("\"-0.1 m\"")).is_err());
        // Written and read again: the same.
        let again = GroundProfile::parse(&toml::to_string(&g).unwrap()).unwrap();
        assert_eq!(again, g);
    }

    #[test]
    fn the_effective_stress_by_hand() {
        let g = GroundProfile::parse(TEXT).unwrap();
        // 0.5 m × 16 + 1.5 m × 20 = 38 kPa at the water.
        let s = |d| g.effective_stress(d, Some(2.0)).unwrap();
        assert!((s(2.0) - 38e3).abs() < 1e-6);
        // One metre below: + 21 − 9.80665.
        assert!((s(3.0) - (38e3 + 21e3 - 9806.65)).abs() < 1e-6);
        // Without water: 0.5 × 16 + 2.5 × 20 = 58 kPa.
        assert!((g.effective_stress(3.0, None).unwrap() - 58e3).abs() < 1e-6);
        // The water at the surface weighs less than either.
        let flooded = g.effective_stress(3.0, Some(0.0)).unwrap();
        assert!(flooded < s(3.0));
        // The last layer with an underside goes on below it the same.
        let mut ends = g.clone();
        ends.layers[1].to = Some(Length::from_si(2.5));
        assert!((ends.effective_stress(3.0, Some(2.0)).unwrap() - s(3.0)).abs() < 1e-6);
    }

    /// The surface falls 1 in 10 to the right, the topsoil's underside
    /// lies level 3 m below the middle, clay under it 5 m deep falls 2 in
    /// 10 ahead, the water goes along with the surface.
    #[test]
    fn what_lies_under_a_foot_by_hand() {
        let deg = |v: f64| v.atan().to_degrees();
        let text = format!(
            r#"
            id = "S"
            origin = "report"
            slope = "{} deg"
            slope_direction = "90 deg"
            [water]
            depth = "2 m"
            [[layer]]
            name = "Topsoil"
            to = "3 m"
            slope = "0 deg"
            [[layer]]
            name = "Clay"
            to = "5 m"
            slope = "{} deg"
            slope_direction = "0 deg"
            [[layer]]
            name = "Gravel"
            "#,
            deg(0.1),
            deg(0.2)
        );
        let g = GroundProfile::parse(&text).unwrap();
        assert!(g.lies_uneven());
        let at = |x: f64, y: f64| {
            let c = g.under([x, y]).unwrap();
            assert!(!c.lies_uneven() && c.under([9.0, 9.0]).unwrap() == c);
            let to = |k: usize| c.layers[k].to.unwrap().si();
            [to(0), to(1), c.water_taken(9.0).depth.unwrap()]
        };
        let near = |a: [f64; 3], b: [f64; 3]| {
            let same = a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
            assert!(same, "{a:?} {b:?}");
        };
        near(at(0.0, 0.0), [3.0, 5.0, 2.0]);
        // 4 m right the surface lies 0.4 m lower, on the left higher.
        near(at(4.0, 0.0), [2.6, 4.6, 2.0]);
        near(at(-4.0, 0.0), [3.4, 5.4, 2.0]);
        // 4 m ahead the clay's underside lies 0.8 m lower; 20 m behind it
        // lies above the topsoil's, and there is no clay.
        near(at(0.0, 4.0), [3.0, 5.8, 2.0]);
        near(at(0.0, -20.0), [3.0, 3.0, 2.0]);
        let none = g.under([0.0, -20.0]).unwrap();
        assert_eq!((none.layer_at(2.9), none.layer_at(3.1)), (0, 2));
        // Where the surface has fallen below the underside: no topsoil.
        near(at(40.0, 0.0), [0.0, 1.0, 2.0]);
        // The surface's own slope is asked for, and a direction.
        let e = GroundProfile::parse(&text.replace("slope_direction = \"90 deg\"", ""));
        let e = e.unwrap().under([1.0, 0.0]).unwrap_err();
        assert!(e.contains("slope_direction"), "{e}");
        for (from, to, at) in [
            ("slope_direction = \"0 deg\"", "", "layer.1.slope_direction"),
            ("slope = \"0 deg\"", "slope = \"-1 deg\"", "layer.0.slope"),
            (
                "depth = \"2 m\"",
                "depth = \"2 m\"\nslope = \"3 deg\"",
                "water.slope_direction",
            ),
            (
                "depth = \"2 m\"",
                "none_down_to = \"2 m\"\nslope = \"0 deg\"",
                "water.slope",
            ),
        ] {
            assert!(text.contains(from));
            let g: GroundProfile = toml::from_str(&text.replace(from, to)).unwrap();
            assert_eq!(g.problems()[0].at, at);
        }
    }

    #[test]
    fn a_value_nobody_gave_is_missing_with_its_place() {
        let mut g = GroundProfile::parse(TEXT).unwrap();
        g.layers[1].weight = None;
        g.layers[1].weight_saturated = None;
        let e = g.effective_stress(1.0, None).unwrap_err().to_string();
        assert_eq!(e, "layer 2 (Moraine) of ground BH-3: no weight given");
        // Not needed above it.
        assert!(g.effective_stress(0.4, None).is_ok());
    }

    #[test]
    fn unknown_groundwater_is_taken_on_the_safe_side_and_said() {
        let mut g = GroundProfile::parse(TEXT).unwrap();
        assert_eq!(g.water_taken(3.0).depth, Some(2.0));
        assert_eq!(g.water_taken(3.0).note, None);
        g.water = None;
        let w = g.water_taken(3.0);
        assert_eq!(w.depth, Some(0.0));
        assert!(w.note.unwrap().contains("not known"));
        let looked = |m: f64| {
            Some(Water {
                depth: None,
                none_down_to: Some(Given::plain(Length::from_si(m))),
                slope: None,
                slope_direction: None,
                floods: false,
            })
        };
        g.water = looked(6.0);
        assert_eq!(g.water_taken(3.0).depth, None);
        g.water = looked(2.5);
        let w = g.water_taken(3.0);
        assert_eq!(w.depth, Some(2.5));
        assert!(w.note.unwrap().contains("2.5 m only"));
        g.water.as_mut().unwrap().floods = true;
        assert_eq!(g.water_taken(3.0).depth, Some(0.0));
        // Lowered to the underside, where it stands higher.
        let low = g.water_lowered(Length::from_si(3.0)).unwrap();
        assert_eq!(low.water_taken(5.0).depth, Some(3.0));
        assert_eq!(low.water_lowered(Length::from_si(3.0)), None);
    }

    #[test]
    fn the_surface_along_its_fall_goes_with_version_2() {
        let with = |surface: &str| {
            let text = TEXT.replacen("version = 1", "version = 2", 1);
            GroundProfile::parse(&text.replacen(
                "slope = \"0 deg\"",
                &format!("slope = \"10 deg\"\nsurface = {surface}"),
                1,
            ))
        };
        let slope = 10f64.to_radians();
        let g = with("{ downhill = \"40 m\", uphill = \"25 m\" }").unwrap();
        let line = g.surface.unwrap().line(slope);
        let near = |a: [f64; 2], b: [f64; 2]| (0..2).all(|i| (a[i] - b[i]).abs() < 1e-9);
        assert!(
            near(line[0], [-25.0, 25.0 * slope.tan()])
                && near(line[1], [40.0, -40.0 * slope.tan()])
        );
        // Points as they are; their heights from the surface in the middle.
        let g = with(
            "{ points = [[\"-10 m\", \"103 m\"], [\"10 m\", \"99 m\"], [\"15 m\", \"94 m\"]] }",
        );
        let line = g.unwrap().surface.unwrap().line(slope);
        assert!(near(line[0], [-10.0, 2.0]) && near(line[2], [15.0, -7.0]));
        assert!((height_on(&line, 12.5) + 4.5).abs() < 1e-9);
        assert_eq!(
            [height_on(&line, -99.0), height_on(&line, 99.0)],
            [line[0][1], line[2][1]]
        );
        for (surface, says) in [
            ("{ downhill = \"40 m\" }", "both"),
            ("{}", "both"),
            (
                "{ downhill = \"40 m\", uphill = \"-1 m\" }",
                "uphill is below 0",
            ),
            (
                "{ downhill = \"40 m\", uphill = \"1 m\", points = [[\"-1 m\", \"0 m\"], [\"1 m\", \"0 m\"]] }",
                "either `points`",
            ),
            (
                "{ points = [[\"1 m\", \"0 m\"], [\"2 m\", \"0 m\"]] }",
                "begin uphill",
            ),
            ("{ points = [[\"-1 m\", \"0 m\"]] }", "begin uphill"),
            (
                "{ points = [[\"-1 m\", \"0 m\"], [\"3 m\", \"0 m\"], [\"2 m\", \"-1 m\"]] }",
                "one after the other",
            ),
        ] {
            let e = with(surface).unwrap_err();
            assert!(e.contains(says), "{surface}: {e}");
        }
    }

    #[test]
    fn values_that_cannot_be_and_typos_are_refused() {
        for (from, to, says) in [
            ("to = \"0.5 m\"", "to = \"0 m\"", "not below its top"),
            ("to = \"0.5 m\"", "", "`to`"),
            ("16 kN/m3", "0 kN/m3", "above 0"),
            ("34 deg", "90 deg", "below 90"),
            ("21 kN/m3", "19 kN/m3", "less than weight"),
            ("16 kN/m3", "16 kPa", "kN/m3"),
            (
                "weight = \"16 kN/m3\"",
                "subgrade_at_2m = \"30 MN/m3\"\nsubgrade_constant = \"30 MN/m3\"",
                "either subgrade_at_2m",
            ),
            ("depth = \"2 m\"", "", "either depth"),
            ("friction_angle", "friction", "unknown field"),
            ("origin = \"report\"", "", "origin"),
            ("version = 1", "version = 4", "newer"),
            (
                "slope = \"0 deg\"",
                "borders_within = \"0.3 m\"",
                "needs version = 3",
            ),
            (
                "version = 1",
                "version = 3\nborders_within = \"-0.3 m\"",
                "borders_within is below 0",
            ),
            (
                "slope = \"0 deg\"",
                "surface = { downhill = \"9 m\", uphill = \"9 m\" }",
                "needs version = 2",
            ),
            ("slope = \"0 deg\"", "slope = \"-3 deg\"", "slope from 0"),
        ] {
            assert!(TEXT.contains(from));
            let e = GroundProfile::parse(&TEXT.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains(says), "{from} → {to}: {e}");
        }
    }
}
