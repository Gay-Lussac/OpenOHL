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
        ratings,
    } = own;
    *insulator = Some(new.id.clone());
    *length = new.length.si();
    // The library's when the line is resolved (a V's shared by its legs).
    (*weight, *wind_area, *stiffness) = (0.0, 0.0, None);
    *strain = new.kind == AssemblyKind::Strain;
    let drop = |own: &mut Option<f64>, entrys: Option<f64>| {
        if let (Some(a), Some(b)) = (*own, entrys)
            && (a - b).abs() <= 1e-9 * b.abs()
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
        if old.kind == AssemblyKind::Post && new.kind != AssemblyKind::Post {
            (*post, *hinged) = (false, false);
            *hinge_friction_nm = None;
            *cantilever_load = None;
            *exit_angle_deg = None;
            *exit_direction_deg = None;
            *ice_diameter = None;
        }
    }
    if max_load.is_none() && compression.is_none() && cantilever_load.is_none() {
        *ratings = None;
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
