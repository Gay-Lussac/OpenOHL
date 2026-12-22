// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Force per volume (N/m³): the weight of a soil and the modulus of
//! subgrade reaction, which `ohl_core::units` does not have. Read like the
//! other quantities: text with a unit, or a plain number in SI.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize};

/// The weight of water per volume, N/m³: 1000 kg/m³ at standard gravity.
pub const WATER: ForcePerVolume = ForcePerVolume(1000.0 * ohl_core::units::STANDARD_GRAVITY);

/// A force per volume, N/m³.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize)]
#[serde(transparent)]
pub struct ForcePerVolume(f64);

impl ForcePerVolume {
    /// From N/m³.
    pub const fn new(si: f64) -> Self {
        Self(si)
    }

    /// In N/m³.
    pub const fn si(self) -> f64 {
        self.0
    }
}

impl fmt::Display for ForcePerVolume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.abs() < 1e6 {
            write!(f, "{:.1} kN/m³", self.0 / 1e3)
        } else {
            write!(f, "{:.1} MN/m³", self.0 / 1e6)
        }
    }
}

impl FromStr for ForcePerVolume {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (number, unit) = text
            .split_once(char::is_whitespace)
            .ok_or_else(|| format!("\"{text}\": a number and a unit (kN/m3 or MN/m3)"))?;
        let factor = match unit.trim() {
            "N/m3" | "N/m³" => 1.0,
            "kN/m3" | "kN/m³" => 1e3,
            "MN/m3" | "MN/m³" => 1e6,
            other => {
                return Err(format!(
                    "\"{text}\": unit \"{other}\" is not kN/m3 or MN/m3"
                ));
            }
        };
        let value: f64 = number
            .parse()
            .map_err(|_| format!("\"{text}\": not a number"))?;
        Ok(Self(value * factor))
    }
}

impl<'de> Deserialize<'de> for ForcePerVolume {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = ForcePerVolume;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a force per volume, like \"19 kN/m3\"")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<ForcePerVolume, E> {
                v.parse().map_err(E::custom)
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<ForcePerVolume, E> {
                Ok(ForcePerVolume(v))
            }
            #[allow(clippy::cast_precision_loss)]
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<ForcePerVolume, E> {
                Ok(ForcePerVolume(v as f64))
            }
            #[allow(clippy::cast_precision_loss)]
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<ForcePerVolume, E> {
                Ok(ForcePerVolume(v as f64))
            }
        }
        d.deserialize_any(V)
    }
}
