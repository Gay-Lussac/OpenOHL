// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Insulator assembly library (`*.ohli`, one assembly per file).
//!
//! Basic kinds (DESIGN_GOALS §11):
//!
//! - `suspension`: one string hanging from its attachment point; with
//!   `legs = 2` (version 3), two strings from points at ±`half_width`
//!   (transverse) to one clamp below, each carrying tension only;
//! - `strain`: a dead-end assembly along the line from the attachment point
//!   to the clamp;
//! - `post` (version 6, decided 2026-11-14): a **post insulator** standing on
//!   its attachment point (its base, earthed) and holding the clamp at its
//!   top as a cantilever: `length` is its height, `cantilever_load` the
//!   load across it at its top it is rated for, `compression_load` along
//!   it, `max_load` the tension along it — each optional, as the limits.
//!
//! Strings combine; their combinations are not types (decision
//! 2026-10-21). Files before version 3 gave two strings to one clamp as
//! `kind = "v_string"`: still read, the same as `kind = "suspension"`
//! with `legs = 2`, and written in the new form.
//!
//! General linked assemblies (yokes, jumper support strings…) will extend
//! this as a graph of nodes and elements (DESIGN_GOALS §6).
//!
//! ```toml
//! format = "ohl-insulator"
//! version = 1
//! id = "I-380-double"
//! name = "380 kV double suspension string"
//! kind = "suspension"
//! length = "5.2 m"
//! weight = "1.4 kN"
//! ```
//!
//! **Limits** (version 2, optional, [`InsulatorLimits`]): the tension the
//! assembly is rated for (`max_load = "120 kN"`; two strings: each one's)
//! and the swing angles it may take (`max_swing = "60 deg"` from straight
//! down in any direction, `max_swing_across` / `max_swing_along`
//! projected across / along the line). OpenOHL checks none of them: absent,
//! not given; given, a string naming the assembly takes them where it
//! gives none of its own, for a plugin or a report to compare with the
//! solved forces and swings.
//!
//! **Volumes on the strings** (version 4, optional,
//! [`crate::string_volumes`]): the basic shapes the assembly carries
//! (`[[shape]]`: sphere, cylinder, box, cone or torus — version 5 —,
//! grounded, electrified or insulated), whether they swing and twist with the string
//! (`swing_across`, `swing_along`, `twist`: free or blocked) and several
//! strings in one assembly (`strings`, `arrangement`, `spacing`) — for the
//! internal clearances (roadmap O6). Written only when given.
//!
//! **What the ratings are** (version 7, decided 2026-12-08, optional,
//! [`RatingKind`]): `ratings = "failing_load"` — the specified mechanical
//! failing load, not divided by a material factor (the string check
//! divides it by its rule's strength factor) — or `ratings =
//! "design_value"` — already divided by the material factor, compared as
//! given. One kind for all the assembly's ratings (`max_load`,
//! `cantilever_load`, `compression_load`). Not given: read as failing
//! loads, as before, and the string check says so.
//!
//! **A post's ice diameter** (version 8, 2026-12-26, optional,
//! `ice_diameter = "220 mm"`): the diameter over its sheds, for the ice on
//! it and the wind on that ice (`ohl_line::insulator_ice`). A post
//! insulator's only, for now. Not given: no ice on the post, said NOT ON THE
//! SAFE SIDE in the cases with ice.
//!
//! **A fixed post's deflection** (version 9, 2026-12-28, optional,
//! `deflection = { by = "25 mm", under = "5 kN" }`): how far its top moves
//! across it under a load there, from its data sheet (`ohl_line::post`: the
//! post as a spring at its top). Not given: the post is taken rigid.

use crate::string_volumes::{Arrangement, Freedom, StringShape, StringVolumes};
use ohl_core::units::{Angle, Area, Force, Length};
use serde::Deserialize;

/// File extension of insulator assemblies.
pub const INSULATOR_FILE_EXTENSION: &str = "ohli";
/// Format identifier.
pub const INSULATOR_FILE_FORMAT: &str = "ohl-insulator";
/// Newest format version read: 9 adds a post's deflection (`deflection`:
/// [`Deflection`]; 2026-12-28), written only by a post that gives it (else 8
/// or older); 8 adds a post's ice diameter (`ice_diameter`;
/// 2026-12-26), written only by a post that gives it (else 7 or older); 7
/// adds what the ratings are (`ratings`:
/// [`RatingKind`]; decided 2026-12-08), written only by an assembly that
/// states it (else 6 or older); 6 adds the post insulator (`kind =
/// "post"`, `cantilever_load`, `compression_load`; decided 2026-11-14),
/// written only by a post (else 5 or older); 5 adds the torus among the shapes on the
/// strings (`kind = "torus"`, `tube`: a grading ring; decided 2026-10-31),
/// written only by an assembly with one (else 4 or older, as before); 4 adds the optional volumes on the strings
/// (`[[shape]]`, the freedoms, several strings: [`StringVolumes`]); 3 writes two strings to one clamp as
/// `kind = "suspension"` with `legs = 2` (`kind = "v_string"` of the
/// versions before still read); 2 adds the optional limits (`max_load`,
/// `max_swing`, `max_swing_across`, `max_swing_along`,
/// [`InsulatorLimits`]); version 1 files read as before.
pub const INSULATOR_FILE_VERSION: u32 = 9;

/// The version that brought `legs` (written only by an assembly of two
/// strings).
const LEGS_VERSION: u32 = 3;
/// The version that brought the limits.
const LIMITS_VERSION: u32 = 2;
/// The version that brought the volumes on the strings.
const VOLUMES_VERSION: u32 = 4;
/// The version that brought the torus.
const TORUS_VERSION: u32 = 5;
/// The version that brought the post insulator.
pub const POST_VERSION: u32 = 6;
/// The version that brought what the ratings are (`ratings`).
pub const RATINGS_VERSION: u32 = 7;
/// The version that brought a post's ice diameter (`ice_diameter`).
pub const ICE_DIAMETER_VERSION: u32 = 8;
/// The version that brought a post's deflection (`deflection`).
pub const DEFLECTION_VERSION: u32 = 9;

/// How far a fixed post insulator's top moves across it under a load there,
/// from its data sheet (2026-12-28): its values with their units, as files
/// give them.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deflection {
    /// How far its top moves.
    pub by: Length,
    /// Under this load across it at its top.
    pub under: Force,
}

impl Deflection {
    /// In SI units.
    pub fn si(&self) -> PostDeflection {
        PostDeflection {
            by: self.by.si(),
            under: self.under.si(),
        }
    }

    /// As a file gives it (an inline table), in SI units.
    pub fn to_toml(&self) -> String {
        self.si().to_toml()
    }
}

impl From<PostDeflection> for Deflection {
    fn from(d: PostDeflection) -> Self {
        Self {
            by: Length::from_meters(d.by),
            under: Force::from_si(d.under),
        }
    }
}

/// [`Deflection`] in SI units, as a line holds it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct PostDeflection {
    /// How far its top moves, m.
    pub by: f64,
    /// Under this load across it at its top, N.
    pub under: f64,
}

impl PostDeflection {
    /// The spring at its top: the load across it per metre it moves, N/m.
    pub fn stiffness(&self) -> f64 {
        self.under / self.by
    }

    /// As a structure or insulator file gives it (an inline table).
    pub fn to_toml(&self) -> String {
        format!("{{ by = \"{} m\", under = \"{} N\" }}", self.by, self.under)
    }
}

/// A post's deflection above this is refused, m: a value in millimetres
/// written as metres is.
pub const LARGEST_DEFLECTION: f64 = 1.0;

/// Why a hinged post takes no deflection.
pub const HINGED_DEFLECTION: &str = "a deflection is for a fixed post insulator: a hinged one \
     turns about its base and only pushes or pulls";

/// Refuses a deflection that cannot be one (none: not given): both values
/// above 0, at most [`LARGEST_DEFLECTION`].
pub fn check_deflection(d: Option<PostDeflection>) -> Result<(), String> {
    let Some(d) = d else {
        return Ok(());
    };
    if !(d.by.is_finite() && d.by > 0.0 && d.by <= LARGEST_DEFLECTION) {
        return Err(format!(
            "the deflection {} m must be > 0 and at most {LARGEST_DEFLECTION} m",
            d.by
        ));
    }
    if !(d.under.is_finite() && d.under > 0.0) {
        return Err(format!(
            "the load {} N the deflection is given for must be > 0",
            d.under
        ));
    }
    Ok(())
}

/// A post's ice diameter above this is refused, m: no insulator is as wide,
/// a value in millimetres written as metres is.
pub const LARGEST_ICE_DIAMETER: f64 = 2.0;

/// Why a hinged post takes no ice diameter of its own.
pub const HINGED_ICE_DIAMETER: &str = "an ice diameter is for a fixed post insulator: the ice on \
     a hinged one is not counted yet (its own weight and wind area can hold it, in every case)";

/// Refuses a post's ice diameter `d` (m) that cannot be one (none: not
/// given): it must be above 0 and at most [`LARGEST_ICE_DIAMETER`].
pub fn check_ice_diameter(d: Option<f64>) -> Result<(), String> {
    match d {
        Some(d) if !(d.is_finite() && d > 0.0 && d <= LARGEST_ICE_DIAMETER) => Err(format!(
            "the ice diameter {d} m must be > 0 and at most {LARGEST_ICE_DIAMETER} m"
        )),
        _ => Ok(()),
    }
}

/// What a string's or a post's **ratings** are (decided 2026-12-08: "the
/// strength given has to say if it needs to include the already divided
/// strength or not") — its maximum load, a post's cantilever and
/// compression ratings, a string's compression limit. In files
/// `ratings = "failing_load"` or `"design_value"`; not given (`None` where
/// it is an `Option`): read as failing loads, as files written before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingKind {
    /// The specified mechanical failing load (EN 50341-1:2001, 10.7: the
    /// load the partial factor γM applies to), **not** divided by a
    /// material factor: the string check divides it by its rule's strength
    /// factor.
    #[default]
    FailingLoad,
    /// A design value: already divided by the material factor, compared
    /// as given (the rule's strength factor not applied to it).
    DesignValue,
}

impl RatingKind {
    /// Both, in the order offered.
    pub const ALL: [RatingKind; 2] = [RatingKind::FailingLoad, RatingKind::DesignValue];

    /// Its name in files: `"failing_load"`, `"design_value"`.
    pub fn as_str(self) -> &'static str {
        match self {
            RatingKind::FailingLoad => "failing_load",
            RatingKind::DesignValue => "design_value",
        }
    }

    /// From its name in files.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == text)
    }

    /// In words, for windows and tables.
    pub fn describe(self) -> &'static str {
        match self {
            RatingKind::FailingLoad => "failing loads (divided by the rule's strength factor)",
            RatingKind::DesignValue => "design values (already divided; compared as given)",
        }
    }

    /// The kind of ratings taken partly from a string (`own`: its own kind,
    /// `own_given`: whether it gives a rating of its own) and partly from
    /// its insulator (`library`, `library_used`: whether a rating of the
    /// insulator's is taken): a design value only when every rating taken
    /// is stated as one; a failing load when one taken is stated as either
    /// but not all as design values; else not stated (on the safe side: a
    /// design value is never assumed for a rating that does not say so).
    pub fn combined(
        own: Option<Self>,
        own_given: bool,
        library: Option<Self>,
        library_used: bool,
    ) -> Option<Self> {
        let taken: Vec<Option<Self>> = [(own, own_given), (library, library_used)]
            .into_iter()
            .filter(|(_, used)| *used)
            .map(|(k, _)| k)
            .collect();
        if taken.is_empty() {
            return own;
        }
        if taken.iter().all(|k| *k == Some(Self::DesignValue)) {
            Some(Self::DesignValue)
        } else if taken.iter().any(Option::is_some) {
            Some(Self::FailingLoad)
        } else {
            None
        }
    }
}

/// An insulator's axial stiffness EA when it gives none, N (the line's
/// default too: `ohl_line::solve::DEFAULT_INSULATOR_STIFFNESS`).
pub const DEFAULT_AXIAL_STIFFNESS: f64 = 5e7;

fn default_stiffness() -> Force {
    Force::from_newtons(DEFAULT_AXIAL_STIFFNESS)
}

/// Kind of assembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssemblyKind {
    /// One suspension string.
    Suspension,
    /// Two suspension strings to one clamp (`kind = "suspension"`,
    /// `legs = 2`; files before version 3: `kind = "v_string"`).
    VString,
    /// Dead-end (strain) assembly.
    Strain,
    /// A post insulator: standing on its attachment point, holding the
    /// clamp at its top as a cantilever (version 6).
    Post,
}

/// An insulator assembly as its file gives it: `legs` (version 3) is
/// folded into [`InsulatorAssembly::kind`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssemblyFile {
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    version: Option<u32>,
    id: String,
    name: String,
    kind: AssemblyKind,
    #[serde(default)]
    legs: Option<u32>,
    #[serde(default)]
    source: Option<String>,
    length: Length,
    #[serde(default)]
    weight: Force,
    #[serde(default = "default_stiffness")]
    axial_stiffness: Force,
    #[serde(default)]
    wind_area: Area,
    #[serde(default)]
    half_width: Option<Length>,
    #[serde(default)]
    max_load: Option<Force>,
    #[serde(default)]
    max_swing: Option<Angle>,
    #[serde(default)]
    max_swing_across: Option<Angle>,
    #[serde(default)]
    max_swing_along: Option<Angle>,
    #[serde(default)]
    swing_across: Option<Freedom>,
    #[serde(default)]
    swing_along: Option<Freedom>,
    #[serde(default)]
    twist: Option<Freedom>,
    #[serde(default)]
    strings: Option<u32>,
    #[serde(default)]
    arrangement: Option<Arrangement>,
    #[serde(default)]
    spacing: Option<Length>,
    #[serde(default)]
    shape: Vec<StringShape>,
    #[serde(default)]
    cantilever_load: Option<Force>,
    #[serde(default)]
    compression_load: Option<Force>,
    #[serde(default)]
    ratings: Option<RatingKind>,
    #[serde(default)]
    ice_diameter: Option<Length>,
    #[serde(default)]
    deflection: Option<Deflection>,
}

impl TryFrom<AssemblyFile> for InsulatorAssembly {
    type Error = String;

    fn try_from(f: AssemblyFile) -> Result<Self, String> {
        let kind = match (f.kind, f.legs) {
            (kind, None) => kind,
            (AssemblyKind::Suspension, Some(1)) => AssemblyKind::Suspension,
            (AssemblyKind::Suspension | AssemblyKind::VString, Some(2)) => AssemblyKind::VString,
            (AssemblyKind::Strain, Some(1)) => AssemblyKind::Strain,
            (AssemblyKind::Post, Some(1)) => AssemblyKind::Post,
            (AssemblyKind::Post, Some(2)) => {
                return Err("legs = 2 is for a suspension assembly only".into());
            }
            (AssemblyKind::Strain, Some(2)) => {
                return Err("legs = 2 is for a suspension assembly only".into());
            }
            (_, Some(n)) => return Err(format!("legs = {n}: 1 or 2")),
        };
        Ok(InsulatorAssembly {
            format: f.format,
            version: f.version,
            id: f.id,
            name: f.name,
            kind,
            source: f.source,
            length: f.length,
            weight: f.weight,
            axial_stiffness: f.axial_stiffness,
            wind_area: f.wind_area,
            half_width: f.half_width,
            max_load: f.max_load,
            max_swing: f.max_swing,
            max_swing_across: f.max_swing_across,
            max_swing_along: f.max_swing_along,
            cantilever_load: f.cantilever_load,
            compression_load: f.compression_load,
            ratings: f.ratings,
            ice_diameter: f.ice_diameter,
            deflection: f.deflection,
            volumes: StringVolumes {
                shapes: f.shape,
                swing_across: f.swing_across.unwrap_or_default(),
                swing_along: f.swing_along.unwrap_or_default(),
                twist: f.twist.unwrap_or_default(),
                strings: f.strings.unwrap_or(1),
                arrangement: f.arrangement.unwrap_or_default(),
                spacing: f.spacing.map_or(0.0, |l| l.si()),
            },
        })
    }
}

/// An insulator assembly.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "AssemblyFile")]
pub struct InsulatorAssembly {
    /// `"ohl-insulator"` (optional header).
    #[serde(default)]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default)]
    pub version: Option<u32>,
    /// Unique id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Kind.
    pub kind: AssemblyKind,
    /// Where the data comes from.
    #[serde(default)]
    pub source: Option<String>,
    /// Length from attachment point to clamp (suspension, strain), or each
    /// string's length (two strings to one clamp).
    pub length: Length,
    /// Total weight of the assembly.
    #[serde(default)]
    pub weight: Force,
    /// Axial stiffness of a string / leg.
    #[serde(default = "default_stiffness")]
    pub axial_stiffness: Force,
    /// Projected area for wind load.
    #[serde(default)]
    pub wind_area: Area,
    /// Two strings to one clamp: transverse distance from the centre to
    /// each string's top.
    #[serde(default)]
    pub half_width: Option<Length>,
    /// The tension it is rated for (two strings: each one's); not checked
    /// by OpenOHL ([`InsulatorLimits`]).
    #[serde(default)]
    pub max_load: Option<Force>,
    /// The swing it may take from straight down, any direction (not
    /// checked).
    #[serde(default)]
    pub max_swing: Option<Angle>,
    /// The swing it may take across the line, either side (not checked).
    #[serde(default)]
    pub max_swing_across: Option<Angle>,
    /// The swing it may take along the line, either way (not checked).
    #[serde(default)]
    pub max_swing_along: Option<Angle>,
    /// A post's rating across it at its top, N (version 6; not given:
    /// not checked).
    #[serde(default)]
    pub cantilever_load: Option<Force>,
    /// A post's rating in compression along it, N (version 6).
    #[serde(default)]
    pub compression_load: Option<Force>,
    /// What its ratings are (version 7, decided 2026-12-08): failing loads
    /// or design values; none: not stated, read as failing loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratings: Option<RatingKind>,
    /// A post's **ice diameter** (version 8, 2026-12-26): the diameter over
    /// its sheds, round which a weather case's ice lies
    /// (`ohl_line::insulator_ice`). None: no ice on it, said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ice_diameter: Option<Length>,
    /// A fixed post's **deflection** (version 9, 2026-12-28): how far its top
    /// moves across it under a load there. None: taken rigid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection: Option<Deflection>,
    /// The volumes on its strings, their freedoms, several strings in one
    /// assembly (version 4; none given: [`StringVolumes::is_empty`]).
    #[serde(skip)]
    pub volumes: StringVolumes,
}

/// The optional limits of an insulator assembly or a structure type's
/// string, in SI units (N, degrees) — the same four a line's string
/// carries (`ohl_line::StringLimits`). **Not checked by OpenOHL**:
/// absent, not given; given, available to plugins and reports.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InsulatorLimits {
    /// The tension it is rated for, N.
    pub max_load: Option<f64>,
    /// The swing from straight down, any direction, degrees.
    pub max_swing_deg: Option<f64>,
    /// The swing across the line, either side, degrees.
    pub max_swing_across_deg: Option<f64>,
    /// The swing along the line, either way, degrees.
    pub max_swing_along_deg: Option<f64>,
}

impl InsulatorLimits {
    /// None given.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// From the fields as read.
    pub fn of(
        max_load: Option<Force>,
        max_swing: Option<Angle>,
        max_swing_across: Option<Angle>,
        max_swing_along: Option<Angle>,
    ) -> Self {
        // Degrees as written ("60 deg" is 60, not 59.999…): to 1e-9°.
        let deg = |a: Option<Angle>| a.map(|a| (a.si().to_degrees() * 1e9).round() / 1e9);
        InsulatorLimits {
            max_load: max_load.map(|f| f.si()),
            max_swing_deg: deg(max_swing),
            max_swing_across_deg: deg(max_swing_across),
            max_swing_along_deg: deg(max_swing_along),
        }
    }

    /// These, where given, else `other`'s.
    pub fn or(self, other: InsulatorLimits) -> Self {
        InsulatorLimits {
            max_load: self.max_load.or(other.max_load),
            max_swing_deg: self.max_swing_deg.or(other.max_swing_deg),
            max_swing_across_deg: self.max_swing_across_deg.or(other.max_swing_across_deg),
            max_swing_along_deg: self.max_swing_along_deg.or(other.max_swing_along_deg),
        }
    }

    /// Checks the values given: a load > 0, angles from 0 to 180°.
    pub fn check(&self) -> Result<(), String> {
        if self.max_load.is_some_and(|l| !(l.is_finite() && l > 0.0)) {
            return Err("max_load must be > 0".into());
        }
        for (name, a) in [
            ("max_swing", self.max_swing_deg),
            ("max_swing_across", self.max_swing_across_deg),
            ("max_swing_along", self.max_swing_along_deg),
        ] {
            if a.is_some_and(|a| !(0.0..=180.0).contains(&a)) {
                return Err(format!("{name} must be from 0 to 180°"));
            }
        }
        Ok(())
    }

    /// The `key = "value unit"` lines of the limits given (TOML).
    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        if let Some(l) = self.max_load {
            out += &format!("max_load = \"{l} N\"\n");
        }
        for (key, a) in [
            ("max_swing", self.max_swing_deg),
            ("max_swing_across", self.max_swing_across_deg),
            ("max_swing_along", self.max_swing_along_deg),
        ] {
            if let Some(a) = a {
                out += &format!("{key} = \"{a} deg\"\n");
            }
        }
        out
    }
}

impl InsulatorAssembly {
    /// Its limits (not checked by OpenOHL).
    pub fn limits(&self) -> InsulatorLimits {
        InsulatorLimits::of(
            self.max_load,
            self.max_swing,
            self.max_swing_across,
            self.max_swing_along,
        )
    }

    /// Checks plausibility.
    pub fn validate(&self) -> Result<(), String> {
        ohl_core::files::check_header(
            self.format.as_deref(),
            self.version,
            INSULATOR_FILE_FORMAT,
            INSULATOR_FILE_VERSION,
            "insulator",
        )?;
        if !(self.length.si() > 0.0 && self.length.si() < 50.0) {
            return Err(format!("length {} must be between 0 and 50 m", self.length));
        }
        if self.weight.si() < 0.0 || self.axial_stiffness.si() <= 0.0 {
            return Err("weight must be ≥ 0 and axial stiffness > 0".into());
        }
        self.limits().check()?;
        self.volumes.check(self.length.si())?;
        for (name, l) in [
            ("cantilever_load", self.cantilever_load),
            ("compression_load", self.compression_load),
        ] {
            if self.kind != AssemblyKind::Post && l.is_some() {
                return Err(format!("{name} is for a post insulator (kind = \"post\")"));
            }
            if l.is_some_and(|l| !(l.si().is_finite() && l.si() > 0.0)) {
                return Err(format!("{name} must be > 0"));
            }
        }
        if self.kind != AssemblyKind::Post && self.ice_diameter.is_some() {
            return Err("ice_diameter is for a post insulator (kind = \"post\")".into());
        }
        check_ice_diameter(self.ice_diameter.map(|d| d.si()))?;
        if self.kind != AssemblyKind::Post && self.deflection.is_some() {
            return Err("deflection is for a post insulator (kind = \"post\")".into());
        }
        check_deflection(self.deflection.map(|d| d.si()))?;
        if self.kind == AssemblyKind::Post
            && (self.max_swing.is_some()
                || self.max_swing_across.is_some()
                || self.max_swing_along.is_some())
        {
            return Err("a post insulator does not swing: no swing limits".into());
        }
        match (self.kind, self.half_width) {
            (AssemblyKind::VString, None) => Err("legs = 2 needs half_width".into()),
            (AssemblyKind::VString, Some(hw)) if !(hw.si() > 0.0 && hw < self.length) => {
                Err("half_width must be positive and shorter than the string length".into())
            }
            (AssemblyKind::Suspension | AssemblyKind::Strain | AssemblyKind::Post, Some(_)) => {
                Err("half_width is only for an assembly of two strings (legs = 2)".into())
            }
            _ => Ok(()),
        }
    }

    /// The assembly as an `.ohli` file (what [`Library::load_dir`] reads
    /// back), values in SI units: version 9 with a post's deflection, 8 with its
    /// ice diameter, 7 when
    /// it says what its ratings are, 6 for a post, 5 when one of its shapes is a
    /// torus, else 4 when it gives volumes on the strings, else 3 for two strings to one clamp (`legs = 2`), else 2
    /// when it gives limits, else 1 (the oldest version that holds it, so
    /// an older program still reads it).
    ///
    /// [`Library::load_dir`]: crate::Library::load_dir
    pub fn to_toml(&self) -> String {
        let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let kind = match self.kind {
            AssemblyKind::Suspension | AssemblyKind::VString => "suspension",
            AssemblyKind::Strain => "strain",
            AssemblyKind::Post => "post",
        };
        let version = if self.deflection.is_some() {
            DEFLECTION_VERSION
        } else if self.ice_diameter.is_some() {
            ICE_DIAMETER_VERSION
        } else if self.ratings.is_some() {
            RATINGS_VERSION
        } else if self.kind == AssemblyKind::Post {
            POST_VERSION
        } else if self.volumes.has_torus() {
            TORUS_VERSION
        } else if !self.volumes.is_empty() {
            VOLUMES_VERSION
        } else if self.kind == AssemblyKind::VString {
            LEGS_VERSION
        } else if !self.limits().is_empty() {
            LIMITS_VERSION
        } else {
            1
        };
        let mut out = format!(
            "format = \"{INSULATOR_FILE_FORMAT}\"\nversion = {version}\nid = {}\nname = {}\nkind = \"{kind}\"\n",
            quote(&self.id),
            quote(&self.name)
        );
        if self.kind == AssemblyKind::VString {
            out += "legs = 2\n";
        }
        if let Some(s) = &self.source {
            out += &format!("source = {}\n", quote(s));
        }
        out += &format!(
            "length = \"{} m\"\nweight = \"{} N\"\naxial_stiffness = \"{} N\"\nwind_area = \"{} m²\"\n",
            self.length.si(),
            self.weight.si(),
            self.axial_stiffness.si(),
            self.wind_area.si()
        );
        if let Some(h) = self.half_width {
            out += &format!("half_width = \"{} m\"\n", h.si());
        }
        out += &self.limits().to_toml();
        for (key, l) in [
            ("cantilever_load", self.cantilever_load),
            ("compression_load", self.compression_load),
        ] {
            if let Some(l) = l {
                out += &format!("{key} = \"{} N\"\n", l.si());
            }
        }
        if let Some(k) = self.ratings {
            out += &format!("ratings = \"{}\"\n", k.as_str());
        }
        if let Some(d) = self.ice_diameter {
            out += &format!("ice_diameter = \"{} m\"\n", d.si());
        }
        if let Some(d) = self.deflection {
            out += &format!("deflection = {}\n", d.to_toml());
        }
        out += &self.volumes.to_toml();
        out
    }

    /// Vertical drop from the attachment point to the clamp in still air,
    /// m: the string length for suspension, the depth of two strings to one
    /// clamp, minus the height of a post (its clamp above), 0
    /// for strain assemblies — whose direction and droop are not properties
    /// of the assembly: they follow the conductor tension (a strain string
    /// on a steep down-lead hangs 47° below horizontal in real data), so the
    /// solver models them as free members of their length.
    pub fn vertical_drop(&self) -> f64 {
        match (self.kind, self.half_width) {
            (AssemblyKind::VString, Some(hw)) => {
                (self.length.si().powi(2) - hw.si().powi(2)).sqrt()
            }
            (AssemblyKind::Strain, _) => 0.0,
            (AssemblyKind::Post, _) => -self.length.si(),
            _ => self.length.si(),
        }
    }
}

/// A set of insulator assemblies, by id.
pub type InsulatorLibrary = crate::Library<InsulatorAssembly>;

impl crate::LibraryItem for InsulatorAssembly {
    const EXTENSION: &'static str = INSULATOR_FILE_EXTENSION;
    const KIND: &'static str = "insulator assembly";

    fn id(&self) -> &str {
        &self.id
    }

    fn check(&self) -> Result<(), String> {
        self.validate()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_assembly_is_written_and_read_back() {
        let a = InsulatorAssembly {
            format: None,
            version: None,
            id: "I \"3.5\"".into(),
            name: "I 3.500 m".into(),
            kind: AssemblyKind::VString,
            source: Some("model".into()),
            length: Length::from_meters(3.5),
            weight: Force::from_newtons(900.0),
            axial_stiffness: Force::from_newtons(4e7),
            wind_area: Area::from_square_meters(0.25),
            half_width: Some(Length::from_meters(1.5)),
            max_load: None,
            max_swing: None,
            max_swing_across: None,
            max_swing_along: None,
            cantilever_load: None,
            compression_load: None,
            ratings: Some(RatingKind::DesignValue),
            ice_diameter: None,
            deflection: None,
            volumes: Default::default(),
        };
        assert!(a.to_toml().contains("version = 7\n"));
        let b: InsulatorAssembly = toml::from_str(&a.to_toml()).unwrap();
        assert_eq!(b.ratings, Some(RatingKind::DesignValue));
        assert_eq!(b.id, a.id);
        assert_eq!((b.kind, b.source.clone()), (a.kind, a.source.clone()));
        for (x, y) in [
            (b.length.si(), 3.5),
            (b.weight.si(), 900.0),
            (b.axial_stiffness.si(), 4e7),
            (b.wind_area.si(), 0.25),
            (b.half_width.unwrap().si(), 1.5),
        ] {
            assert!((x - y).abs() < 1e-9, "{x} {y}");
        }
        b.validate().unwrap();
    }

    use super::*;
    use crate::{LibraryError, LibraryItem};
    use std::path::Path;

    fn parse(text: &str) -> Result<InsulatorAssembly, LibraryError> {
        InsulatorAssembly::parse(Path::new("t.ohli"), text)
    }

    /// Two strings to one clamp: `legs = 2` (version 3) and the older
    /// `kind = "v_string"` read the same; written as `legs = 2`, version
    /// 3; `legs` other than 1 or 2, or 2 on a strain assembly, refused.
    #[test]
    fn two_strings_as_legs_and_as_the_older_v_string() {
        let new = parse(
            "format = \"ohl-insulator\"\nversion = 3\nid = \"V1\"\nname = \"V\"\nkind = \"suspension\"\nlegs = 2\nlength = \"5 m\"\nhalf_width = \"3 m\"",
        )
        .unwrap();
        let old = parse(
            "format = \"ohl-insulator\"\nversion = 2\nid = \"V1\"\nname = \"V\"\nkind = \"v_string\"\nlength = \"5 m\"\nhalf_width = \"3 m\"",
        )
        .unwrap();
        assert_eq!(new.kind, AssemblyKind::VString);
        assert_eq!(new.kind, old.kind);
        assert!((new.vertical_drop() - 4.0).abs() < 1e-12);
        let text = old.to_toml();
        assert!(
            text.contains("version = 3")
                && text.contains("kind = \"suspension\"")
                && text.contains("legs = 2")
                && !text.contains("v_string"),
            "{text}"
        );
        assert_eq!(parse(&text).unwrap().kind, AssemblyKind::VString);
        let one =
            parse("id = \"I\"\nname = \"I\"\nkind = \"suspension\"\nlegs = 1\nlength = \"5 m\"")
                .unwrap();
        assert_eq!(one.kind, AssemblyKind::Suspension);
        for bad in [
            "kind = \"suspension\"\nlegs = 3\nlength = \"5 m\"\nhalf_width = \"1 m\"",
            "kind = \"strain\"\nlegs = 2\nlength = \"5 m\"\nhalf_width = \"1 m\"",
            "kind = \"suspension\"\nlegs = 2\nlength = \"5 m\"",
        ] {
            assert!(
                parse(&format!("id = \"X\"\nname = \"X\"\n{bad}")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn suspension_and_v_string() {
        let i = parse(
            "id = \"I1\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"5.2 m\"\nweight = \"1.4 kN\"",
        )
        .unwrap();
        assert_eq!(i.vertical_drop(), 5.2);
        assert_eq!(i.axial_stiffness, Force::from_newtons(5e7));
        let v = parse(
            "id = \"V1\"\nname = \"V\"\nkind = \"v_string\"\nlength = \"5 m\"\nhalf_width = \"3 m\"",
        )
        .unwrap();
        assert!((v.vertical_drop() - 4.0).abs() < 1e-12);
    }

    /// The limits (not checked by OpenOHL): absent stays absent and the
    /// file written stays version 1; given they survive the round trip in
    /// version 2; bad values and unknown keys refused; a newer version
    /// refused as newer.
    #[test]
    fn limits_are_optional_and_round_trip() {
        let base = "id = \"I1\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"5 m\"\n";
        let plain = parse(base).unwrap();
        assert!(plain.limits().is_empty());
        let text = plain.to_toml();
        assert!(
            text.contains("version = 1") && !text.contains("max_"),
            "{text}"
        );
        assert!(parse(&text).unwrap().limits().is_empty());
        let given = parse(&format!(
            "{base}max_load = \"120 kN\"\nmax_swing = \"60 deg\"\nmax_swing_across = \"55 deg\"\nmax_swing_along = \"0.5 rad\"\n"
        ))
        .unwrap();
        let l = given.limits();
        assert_eq!(l.max_load, Some(120_000.0));
        assert!((l.max_swing_deg.unwrap() - 60.0).abs() < 1e-9);
        assert!((l.max_swing_across_deg.unwrap() - 55.0).abs() < 1e-9);
        assert!((l.max_swing_along_deg.unwrap() - 0.5f64.to_degrees()).abs() < 1e-9);
        let text = given.to_toml();
        assert!(text.contains("version = 2"), "{text}");
        let back = parse(&text).unwrap().limits();
        for (a, b) in [
            (back.max_load, l.max_load),
            (back.max_swing_deg, l.max_swing_deg),
            (back.max_swing_across_deg, l.max_swing_across_deg),
            (back.max_swing_along_deg, l.max_swing_along_deg),
        ] {
            assert!((a.unwrap() - b.unwrap()).abs() < 1e-9, "{a:?} {b:?}");
        }
        // Only one given: the others stay absent.
        let one = parse(&format!("{base}max_swing_along = \"30 deg\"\n")).unwrap();
        assert_eq!(one.limits().max_load, None);
        assert_eq!(one.limits().max_swing_deg, None);
        for bad in [
            "max_load = \"0 N\"",
            "max_load = \"-5 kN\"",
            "max_swing = \"200 deg\"",
            "max_swing_across = \"-1 deg\"",
            "max_swing_sideways = \"10 deg\"",
            "max_load = \"10 m\"",
        ] {
            assert!(parse(&format!("{base}{bad}\n")).is_err(), "{bad}");
        }
        let next = INSULATOR_FILE_VERSION + 1;
        let e = parse(&format!(
            "format = \"ohl-insulator\"\nversion = {next}\n{base}"
        ))
        .unwrap_err();
        assert!(e.to_string().contains("newer"), "{e}");
    }

    /// A grading ring of 0.5 m with a tube of 50 mm at the wire end
    /// (INVENTED sizes).
    fn grading_ring() -> crate::string_volumes::StringShape {
        use crate::string_volumes::{Along, ElectricalState, ShapeKind, StringShape};
        let mut r = StringShape::new("ring", ShapeKind::Torus, ElectricalState::Electrified);
        r.at = Along::Fraction(0.95);
        r.diameter = 0.5;
        r.tube = 0.05;
        r
    }

    /// The volumes on the strings (version 4): absent, the file stays as
    /// before; given (INVENTED sizes), they survive the round trip in
    /// version 4; a shape at metres beyond the length, or several strings
    /// without a spacing, refused.
    #[test]
    fn volumes_are_optional_and_round_trip() {
        use crate::string_volumes::{Along, ElectricalState, ShapeKind};
        let base = "id = \"I1\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"3 m\"\n";
        let plain = parse(base).unwrap();
        assert!(plain.volumes.is_empty());
        assert!(!plain.to_toml().contains("version = 4"));
        let given = parse(&format!(
            "{base}twist = \"blocked\"\nstrings = 2\narrangement = \"along\"\nspacing = \"0.4 m\"\n\
             [[shape]]\nname = \"top\"\nkind = \"sphere\"\nstate = \"grounded\"\nat = \"0 m\"\ndiameter = \"0.2 m\"\n\
             [[shape]]\nname = \"yoke\"\nkind = \"box\"\nstate = \"electrified\"\nat_fraction = 1.0\n\
             width = \"0.6 m\"\ndepth = \"0.5 m\"\nlength = \"0.1 m\"\nshared = true\n"
        ))
        .unwrap();
        let v = &given.volumes;
        assert_eq!(v.shapes.len(), 2);
        assert!(v.swing_across.is_free() && !v.twist.is_free());
        assert_eq!((v.strings, v.spacing), (2, 0.4));
        assert_eq!(v.shapes[1].kind, ShapeKind::Box);
        assert_eq!(v.shapes[1].state, ElectricalState::Electrified);
        assert_eq!(v.shapes[1].at, Along::Fraction(1.0));
        assert!(v.shapes[1].shared);
        let text = given.to_toml();
        assert!(text.contains("version = 4"), "{text}");
        assert_eq!(parse(&text).unwrap().volumes, given.volumes);
        // A grading ring: the file of version 5, read back the same.
        let mut ringed = given.clone();
        ringed.volumes.shapes.push(grading_ring());
        let text = ringed.to_toml();
        assert!(
            text.contains("version = 5") && text.contains("kind = \"torus\""),
            "{text}"
        );
        assert_eq!(parse(&text).unwrap().volumes, ringed.volumes);
        for bad in [
            "[[shape]]\nname = \"x\"\nkind = \"sphere\"\nstate = \"grounded\"\nat = \"4 m\"\ndiameter = \"0.2 m\"",
            "strings = 2",
            "twist = \"locked\"",
        ] {
            assert!(parse(&format!("{base}{bad}\n")).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_inconsistent_data() {
        assert!(parse("id = \"V\"\nname = \"V\"\nkind = \"v_string\"\nlength = \"5 m\"").is_err());
        assert!(
            parse("id = \"I\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"500 m\"").is_err()
        );
        assert!(parse("id = \"I\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"5 m\"\nhalf_width = \"1 m\"").is_err());
        // A post: no legs, no half width, no swing limits; its ratings
        // only on a post.
        let post = "id = \"P\"\nname = \"P\"\nkind = \"post\"\nlength = \"1.6 m\"\n";
        assert!(parse(&format!("{post}half_width = \"1 m\"")).is_err());
        assert!(parse(&format!("{post}legs = 2")).is_err());
        assert!(parse(&format!("{post}max_swing = \"10 deg\"")).is_err());
        assert!(parse(&format!("{post}cantilever_load = \"0 N\"")).is_err());
        assert!(
            parse("id = \"I\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"5 m\"\ncantilever_load = \"8 kN\"")
                .is_err()
        );
    }

    /// A post insulator (decided 2026-11-14): its height, its ratings
    /// across, in compression and in tension, written as version 6 and
    /// read back; its clamp above its base.
    #[test]
    fn a_post_insulator_is_read_and_written() {
        let p = parse(
            "id = \"P\"\nname = \"Station post\"\nkind = \"post\"\nlength = \"1.6 m\"\n\
             weight = \"450 N\"\nwind_area = \"0.3 m²\"\ncantilever_load = \"8 kN\"\n\
             compression_load = \"40 kN\"\nmax_load = \"30 kN\"\n",
        )
        .unwrap();
        assert_eq!(p.kind, AssemblyKind::Post);
        assert_eq!(p.cantilever_load.map(|f| f.si()), Some(8000.0));
        assert_eq!(p.compression_load.map(|f| f.si()), Some(40_000.0));
        assert!((p.vertical_drop() + 1.6).abs() < 1e-12);
        let text = p.to_toml();
        assert!(
            text.contains("version = 6") && text.contains("kind = \"post\""),
            "{text}"
        );
        let back = parse(&text).unwrap();
        assert_eq!(
            (back.kind, back.cantilever_load),
            (p.kind, p.cantilever_load)
        );
        assert_eq!(back.compression_load, p.compression_load);
    }

    /// A post's ice diameter (2026-12-26): written at version 8 and read back
    /// to the bit; a post without one keeps its version and its text; on a
    /// string, 0, and a value in millimetres written as metres refused.
    #[test]
    fn a_posts_ice_diameter_is_read_and_written() {
        let post = "id = \"P\"\nname = \"P\"\nkind = \"post\"\nlength = \"1.6 m\"\n";
        let mut p = parse(&format!("{post}ice_diameter = \"220 mm\"")).unwrap();
        assert!((p.ice_diameter.unwrap().si() - 0.22).abs() < 1e-15);
        let text = p.to_toml();
        assert!(text.contains("version = 8\n"), "{text}");
        assert_eq!(parse(&text).unwrap().ice_diameter, p.ice_diameter);
        p.ice_diameter = None;
        let text = p.to_toml();
        assert!(
            text.contains("version = 6\n") && !text.contains("ice_diameter"),
            "{text}"
        );
        for bad in ["0 mm", "-1 mm", "220 m"] {
            assert!(
                parse(&format!("{post}ice_diameter = \"{bad}\"")).is_err(),
                "{bad}"
            );
        }
        let string = post.replace("\"post\"", "\"suspension\"");
        assert!(parse(&format!("{string}ice_diameter = \"220 mm\"")).is_err());
    }

    /// A post's deflection (2026-12-28): written at version 9 and read back to
    /// the bit; a post without one keeps its version and its text; on a
    /// string, one value alone, 0 and metres for millimetres refused.
    #[test]
    fn a_posts_deflection_is_read_and_written() {
        let post = "id = \"P\"\nname = \"P\"\nkind = \"post\"\nlength = \"1.6 m\"\n";
        let bent = "deflection = { by = \"25 mm\", under = \"5 kN\" }\n";
        let mut p = parse(&format!("{post}{bent}")).unwrap();
        let k = p.deflection.unwrap().si().stiffness();
        assert!((k / 200_000.0 - 1.0).abs() < 1e-12, "{k}");
        let text = p.to_toml();
        assert!(text.contains("version = 9\n"), "{text}");
        assert_eq!(parse(&text).unwrap().deflection, p.deflection);
        p.deflection = None;
        let text = p.to_toml();
        assert!(
            text.contains("version = 6\n") && !text.contains("deflection"),
            "{text}"
        );
        for bad in [
            "{ by = \"0 mm\", under = \"5 kN\" }",
            "{ by = \"25 m\", under = \"5 kN\" }",
            "{ by = \"25 mm\", under = \"0 kN\" }",
            "{ by = \"25 mm\" }",
            "{ by = \"25 mm\", under = \"5 kN\", at = \"1 m\" }",
        ] {
            assert!(
                parse(&format!("{post}deflection = {bad}\n")).is_err(),
                "{bad}"
            );
        }
        let string = post.replace("\"post\"", "\"suspension\"");
        assert!(parse(&format!("{string}{bent}")).is_err());
    }
}
