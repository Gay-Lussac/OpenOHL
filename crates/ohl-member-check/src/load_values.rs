// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The wind and snow values of the standard** a structure takes where the
//! user gives none (2026-12-22, roadmap O4 stage 2; built, in active
//! development, not approved yet): those of SIA 261 from the bundled plugin
//! `sia263` ([`PLUGIN`]), through its `structure-load-values` export —
//! whatever code checks the structure, an ASCE 10-97 tower too (as before,
//! when the core held them).
//!
//! - **Data, asked once per process** ([`wind`], [`snow`]) and kept: the
//!   member wind runs over every member, load case and structure, so no
//!   call goes into the plugin there.
//! - **Handed on as an argument** ([`WindSource`]): `ohl-structures-fe` and
//!   `ohl-line` hold no value and have no default to fall back on.
//! - **Missing or failing**: an error at start ([`crate::check_bundled`]);
//!   the wind then takes the generic drag factor 1 and the snow none, each
//!   said NOT ON THE SAFE SIDE with why — never another plugin's values.
//!   The program does not ask again: started anew once the plugin is there.

use std::sync::OnceLock;

use ohl_plugins::load_values as wit;
pub use ohl_plugins::load_values::{SnowCoefficient, SnowValues};
use ohl_structures_fe::wind_law::{
    Curve, ForceCoefficient, ReferenceWidth, ShaftCoefficient, WindSource, WindValues,
};

/// The bundled plugin whose standard gives the values.
pub const PLUGIN: &str = "sia263";

/// What the plugin gives, read.
struct Values {
    wind: WindValues,
    snow: SnowValues,
}

/// The values of [`PLUGIN`], asked once per process. Err: why there are
/// none.
fn values() -> Result<&'static Values, &'static str> {
    static KNOWN: OnceLock<Result<Values, String>> = OnceLock::new();
    KNOWN
        .get_or_init(|| read().map_err(|why| format!("the bundled plugin {PLUGIN} {why}")))
        .as_ref()
        .map_err(String::as_str)
}

fn read() -> Result<Values, String> {
    let dir = crate::bundled_root()
        .ok_or("is not found: OpenOHL's plugins/codes folder is not beside the program")?
        .join(PLUGIN);
    let host = crate::host().map_err(|e| format!("cannot run: {e}"))?;
    let given = host
        .structure_load_values(&dir)
        .map_err(|e| format!("does not load: {e}"))?
        .ok_or(
            "gives no wind and snow values (not built, or built without structure-load-values)",
        )?;
    Ok(Values {
        wind: wind_values(given.wind.ok_or("gives no wind values")?),
        snow: given.snow.ok_or("gives no snow values")?,
    })
}

/// The wind values of the standard, or why there are none.
///
/// Expected cost: the first call in a process compiles the plugin; the
/// others nothing.
pub fn wind() -> WindSource<'static> {
    values().map(|v| &v.wind)
}

/// The snow values of the standard as the plugin gives them, or why there
/// are none (`ohl_loads` reads them into the line's own records).
pub fn snow() -> Result<&'static SnowValues, &'static str> {
    values().map(|v| &v.snow)
}

fn curve(i: wit::Inclination) -> Curve {
    Curve {
        angles: i.angles,
        rows: i.rows,
        table: i.table,
        page: i.page,
        profiles: i.profiles,
        name: i.name,
    }
}

fn wind_values(w: wit::WindValues) -> WindValues {
    let shaft = |s: wit::ShaftCoefficient| ShaftCoefficient {
        coefficient: s.coefficient,
        source: s.source,
    };
    WindValues {
        standard: w.standard,
        coefficients: w
            .coefficients
            .into_iter()
            .map(|c| ForceCoefficient {
                shape: c.shape,
                back_legs_up_to: c.back_legs_up_to,
                coefficient: c.coefficient,
                reference: match c.reference {
                    wit::ReferenceWidth::LargerExtent => ReferenceWidth::LargerExtent,
                    wit::ReferenceWidth::Diameter => ReferenceWidth::Diameter,
                    wit::ReferenceWidth::AcrossCorners => ReferenceWidth::AcrossCorners,
                },
                source: c.source,
            })
            .collect(),
        plate: w.plate,
        sharp_edged: curve(w.sharp_edged),
        round: curve(w.round),
        round_shaft: shaft(w.round_shaft),
        polygonal_shaft: shaft(w.polygonal_shaft),
    }
}
