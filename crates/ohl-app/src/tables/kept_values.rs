// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a string keeps when its insulator assembly is deleted (the
//! Insulator assemblies table) or taken off it ("(given here)" in the
//! strings window, the library cell emptied in the Strings table):
//! everything the assembly gave it ([`keep`]); and what it has of its own
//! once it takes another assembly ([`replace`]).
//!
//! Every field of a string, an assembly and its volumes is named here,
//! without `..`: a field added to one of them does not build until somebody
//! says whether a string keeps it.

use ohl_line::InsulatorString;
use ohl_structures::insulators::PostDeflection;
use ohl_structures::{AssemblyKind, InsulatorAssembly, StringShape, StringVolumes};

/// Gives `own`, a string as stored, the values it had from its assembly `a`,
/// which is deleted or taken off it. `resolved` is the same string as the line had it: its
/// own values over its assembly's, a V's leg with its share of the weight
/// and the wind area.
///
/// # Errors
///
/// What the assembly gave cannot be held by a string.
pub(crate) fn keep(
    own: &mut InsulatorString,
    resolved: &InsulatorString,
    a: &InsulatorAssembly,
) -> Result<(), String> {
    let InsulatorAssembly {
        // The file's own, not a string's.
        format: _,
        version: _,
        id,
        name: _,
        source: _,
        // A string has its own length, and a V's tops are points of the
        // structure.
        length: _,
        half_width: _,
        // Taken from the string as the line had it, below.
        kind: _,
        weight: _,
        axial_stiffness: _,
        wind_area: _,
        max_load: _,
        max_swing: _,
        max_swing_across: _,
        max_swing_along: _,
        cantilever_load: _,
        compression_load: _,
        ice_diameter: _,
        deflection: _,
        ratings: _,
        volumes,
    } = a;
    let shapes = shapes(&own.shapes, volumes).map_err(|e| format!("{id}: {e}"))?;
    let InsulatorString {
        // The string's own, whatever its assembly.
        description: _,
        label: _,
        top: _,
        wire: _,
        length: _,
        angle_deg: _,
        direction_deg: _,
        hinged: _,
        hinge_friction_nm: _,
        exit_angle_deg: _,
        exit_direction_deg: _,
        // None from now on; its volumes merged above.
        insulator: _,
        shapes: _,
        // Its own, or its assembly's.
        weight,
        wind_area,
        stiffness,
        compression,
        strain,
        max_load,
        max_swing_deg,
        max_swing_across_deg,
        max_swing_along_deg,
        post,
        cantilever_load,
        ice_diameter,
        deflection,
        ratings,
    } = resolved.clone();
    own.insulator = None;
    own.shapes = shapes;
    own.weight = weight;
    own.wind_area = wind_area;
    own.stiffness = stiffness;
    own.compression = compression;
    own.strain = strain;
    own.max_load = max_load;
    own.max_swing_deg = max_swing_deg;
    own.max_swing_across_deg = max_swing_across_deg;
    own.max_swing_along_deg = max_swing_along_deg;
    own.post = post;
    own.cantilever_load = cantilever_load;
    own.ice_diameter = ice_diameter;
    own.deflection = deflection;
    own.ratings = ratings;
    Ok(())
}

/// `own`, a string as stored, takes assembly `new` where it had `old` (none:
/// it had no library label, or one not in the library). Length, clamp,
/// weight, wind area and stiffness are the new one's; so is every rating and
/// limit of its own that is only what `old` gives, and with an old post goes
/// what is a post's. Its other values, its shapes among them, are its own
/// and stand over the new assembly's as they stood over the old one's.
pub(crate) fn replace(
    own: &mut InsulatorString,
    old: Option<&InsulatorAssembly>,
    new: &InsulatorAssembly,
) {
    let InsulatorString {
        // Its own, whatever its assembly.
        description: _,
        label: _,
        top: _,
        wire: _,
        angle_deg: _,
        direction_deg: _,
        shapes: _,
        insulator,
        length,
        weight,
        wind_area,
        stiffness,
        strain,
        compression,
        max_load,
        max_swing_deg,
        max_swing_across_deg,
        max_swing_along_deg,
        post,
        hinged,
        hinge_friction_nm,
        cantilever_load,
        exit_angle_deg,
        exit_direction_deg,
        ice_diameter,
        deflection,
        ratings,
    } = own;
    *insulator = Some(new.id.clone());
    *length = new.length.si();
    // The library's when the line is resolved (a V's shared by its legs).
    (*weight, *wind_area, *stiffness) = (0.0, 0.0, None);
    *strain = new.kind == AssemblyKind::Strain;
    let drop = |own: &mut Option<f64>, entrys: Option<f64>| {
        if let (Some(a), Some(b)) = (*own, entrys)
            && same(a, b)
        {
            *own = None;
        }
    };
    if let Some(old) = old {
        let limits = old.limits();
        drop(max_load, limits.max_load);
        drop(max_swing_deg, limits.max_swing_deg);
        drop(max_swing_across_deg, limits.max_swing_across_deg);
        drop(max_swing_along_deg, limits.max_swing_along_deg);
        drop(compression, old.compression_load.map(|f| f.si()));
        drop(cantilever_load, old.cantilever_load.map(|f| f.si()));
        drop(ice_diameter, old.ice_diameter.map(|d| d.si()));
        if same_deflection(*deflection, old.deflection.map(|d| d.si())) {
            *deflection = None;
        }
        if old.kind == AssemblyKind::Post && new.kind != AssemblyKind::Post {
            (*post, *hinged) = (false, false);
            *hinge_friction_nm = None;
            *cantilever_load = None;
            *exit_angle_deg = None;
            *exit_direction_deg = None;
            *ice_diameter = None;
            *deflection = None;
        }
    }
    if max_load.is_none() && compression.is_none() && cantilever_load.is_none() {
        *ratings = None;
    }
}

/// The same value, to the digits a file keeps.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs()
}

/// [`same`] for a post's deflection, both values given.
fn same_deflection(a: Option<PostDeflection>, b: Option<PostDeflection>) -> bool {
    a.zip(b)
        .is_some_and(|(a, b)| same(a.by, b.by) && same(a.under, b.under))
}

/// What an assembly gives a string that has none of its own, as the program
/// takes it when the line is read.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Gives {
    /// The assembly.
    pub id: String,
    /// It makes the string a post.
    pub post: bool,
    /// Weight, N (a V's: this leg's share).
    pub weight: f64,
    /// Wind area, m² (a V's: this leg's share).
    pub wind_area: f64,
    /// A post's compression rating, N.
    pub compression: Option<f64>,
    /// A post's cantilever rating, N.
    pub cantilever_load: Option<f64>,
    /// A post's ice diameter, m.
    pub ice_diameter: Option<f64>,
    /// A post's deflection.
    pub deflection: Option<PostDeflection>,
    /// Limits.
    pub limits: ohl_line::StringLimits,
}

impl Gives {
    /// What `a` gives one of `legs` strings to one wire point.
    pub fn of(a: &InsulatorAssembly, legs: usize) -> Self {
        let post = a.kind == AssemblyKind::Post;
        let share = if a.kind == AssemblyKind::VString {
            1.0 / legs.max(1) as f64
        } else {
            1.0
        };
        let l = a.limits();
        Self {
            id: a.id.clone(),
            post,
            weight: a.weight.si() * share,
            wind_area: a.wind_area.si() * share,
            compression: a.compression_load.map(|f| f.si()).filter(|_| post),
            cantilever_load: a.cantilever_load.map(|f| f.si()).filter(|_| post),
            ice_diameter: a.ice_diameter.map(|d| d.si()).filter(|_| post),
            deflection: a.deflection.map(|d| d.si()).filter(|_| post),
            limits: ohl_line::StringLimits {
                max_load: l.max_load,
                max_swing_deg: l.max_swing_deg,
                max_swing_across_deg: l.max_swing_across_deg,
                max_swing_along_deg: l.max_swing_along_deg,
            },
        }
    }

    /// `resolved`, a string that is not stored itself (its structure type's),
    /// without what the assembly gives it: a value equal to the assembly's is
    /// the assembly's. Its clamp stays: a string of the structure's own does
    /// not take that from its assembly.
    pub fn taken_from(&self, resolved: &InsulatorString) -> InsulatorString {
        let mut own = resolved.clone();
        if same(own.weight, self.weight) {
            own.weight = 0.0;
        }
        if same(own.wind_area, self.wind_area) {
            own.wind_area = 0.0;
        }
        // A type gives none.
        own.stiffness = None;
        own.post &= !self.post;
        if same_deflection(own.deflection, self.deflection) {
            own.deflection = None;
        }
        for (v, entrys) in [
            (&mut own.compression, self.compression),
            (&mut own.cantilever_load, self.cantilever_load),
            (&mut own.ice_diameter, self.ice_diameter),
            (&mut own.max_load, self.limits.max_load),
            (&mut own.max_swing_deg, self.limits.max_swing_deg),
            (
                &mut own.max_swing_across_deg,
                self.limits.max_swing_across_deg,
            ),
            (
                &mut own.max_swing_along_deg,
                self.limits.max_swing_along_deg,
            ),
        ] {
            if v.zip(entrys).is_some_and(|(a, b)| same(a, b)) {
                *v = None;
            }
        }
        if own.max_load.is_none() && own.compression.is_none() && own.cantilever_load.is_none() {
            own.ratings = None;
        }
        own
    }
}

/// The shapes of a string whose own are `own` and whose assembly had the
/// volumes `v`, as shapes of the string alone: the same shapes at the same
/// places. An assembly of several strings: one of each per string, a shared
/// one once.
fn shapes(own: &[StringShape], v: &StringVolumes) -> Result<Vec<StringShape>, String> {
    let merged = v.with_overrides(own);
    let StringVolumes {
        shapes: _,
        swing_across,
        swing_along,
        twist,
        strings,
        arrangement: _,
        spacing: _,
    } = v;
    if merged.is_empty() {
        return Ok(merged);
    }
    let blocked: Vec<&str> = [
        ("swing across", swing_across),
        ("swing along", swing_along),
        ("twist", twist),
    ]
    .iter()
    .filter(|(_, f)| !f.is_free())
    .map(|(name, _)| *name)
    .collect();
    if !blocked.is_empty() {
        return Err(format!(
            "its shapes are blocked ({}), and a string cannot keep that as its own: give its strings another assembly first",
            blocked.join(", ")
        ));
    }
    if *strings <= 1 {
        return Ok(merged);
    }
    let mut out: Vec<StringShape> = Vec::new();
    for s in &merged {
        if s.shared {
            out.push(StringShape {
                shared: false,
                ..s.clone()
            });
            continue;
        }
        for (k, o) in v.string_offsets().iter().enumerate() {
            let mut name = format!("{} (string {})", s.name, k + 1);
            while merged.iter().chain(&out).any(|t| t.name == name) {
                name.push('\'');
            }
            out.push(StringShape {
                name,
                offset: [o[0] + s.offset[0], o[1] + s.offset[1]],
                ..s.clone()
            });
        }
    }
    Ok(out)
}
