// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The quantities `ohl_core::units` does not have: force per volume (the
//! weight of a soil, the modulus of subgrade reaction) and bending
//! stiffness. Read like the others: text with a unit, or a plain number in
//! SI.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize};

/// The weight of water per volume, N/m³: 1000 kg/m³ at standard gravity.
pub const WATER: ForcePerVolume = ForcePerVolume(1000.0 * ohl_core::units::STANDARD_GRAVITY);

/// A quantity kept in its SI unit: `si` that unit, `shown` the two units it
/// is written in (kilo below 10⁶, mega above), `read` those it is read in.
macro_rules! quantity {
    ($(#[$doc:meta])* $name:ident, si = $si:literal, shown = ($kilo:literal, $mega:literal),
     like = $like:literal, units = $units:literal, read = [$($unit:pat => $factor:expr;)+]) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize)]
        #[serde(transparent)]
        pub struct $name(f64);

        impl $name {
            #[doc = concat!("From ", $si, ".")]
            pub const fn new(si: f64) -> Self {
                Self(si)
            }

            #[doc = concat!("In ", $si, ".")]
            pub const fn si(self) -> f64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                if self.0.abs() < 1e6 {
                    write!(f, concat!("{:.1} ", $kilo), self.0 / 1e3)
                } else {
                    write!(f, concat!("{:.1} ", $mega), self.0 / 1e6)
                }
            }
        }

        impl FromStr for $name {
            type Err = String;

            fn from_str(text: &str) -> Result<Self, String> {
                let text = text.trim();
                let (number, unit) = text
                    .split_once(char::is_whitespace)
                    .ok_or_else(|| format!(concat!("\"{}\": a number and a unit (", $units, ")"), text))?;
                let factor = match unit.trim() {
                    $($unit => $factor,)+
                    other => {
                        return Err(format!(
                            concat!("\"{}\": unit \"{}\" is not ", $units),
                            text, other
                        ));
                    }
                };
                let value: f64 = number
                    .parse()
                    .map_err(|_| format!("\"{text}\": not a number"))?;
                Ok(Self(value * factor))
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct V;
                impl serde::de::Visitor<'_> for V {
                    type Value = $name;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str($like)
                    }
                    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<$name, E> {
                        v.parse().map_err(E::custom)
                    }
                    fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<$name, E> {
                        Ok($name(v))
                    }
                    #[allow(clippy::cast_precision_loss)]
                    fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<$name, E> {
                        Ok($name(v as f64))
                    }
                    #[allow(clippy::cast_precision_loss)]
                    fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<$name, E> {
                        Ok($name(v as f64))
                    }
                }
                d.deserialize_any(V)
            }
        }
    };
}

quantity!(
    /// A force per volume, N/m³.
    ForcePerVolume,
    si = "N/m³",
    shown = ("kN/m³", "MN/m³"),
    like = "a force per volume, like \"19 kN/m3\"",
    units = "kN/m3 or MN/m3",
    read = [
        "N/m3" | "N/m³" => 1.0;
        "kN/m3" | "kN/m³" => 1e3;
        "MN/m3" | "MN/m³" => 1e6;
    ]
);

quantity!(
    /// A bending stiffness E·I, N·m².
    BendingStiffness,
    si = "N·m²",
    shown = ("kN·m²", "MN·m²"),
    like = "a bending stiffness, like \"25 MN m2\"",
    units = "kN m2 or MN m2",
    read = [
        "N m2" | "N·m²" | "N m²" => 1.0;
        "kN m2" | "kN·m²" | "kN m²" => 1e3;
        "MN m2" | "MN·m²" | "MN m²" => 1e6;
    ]
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_and_shown() {
        assert_eq!("25 MN m2".parse(), Ok(BendingStiffness::new(25e6)));
        assert_eq!("25 MN·m²".parse(), Ok(BendingStiffness::new(25e6)));
        assert_eq!(BendingStiffness::new(25e6).to_string(), "25.0 MN·m²");
        assert_eq!(ForcePerVolume::new(19e3).to_string(), "19.0 kN/m³");
        let e = "25 MN".parse::<BendingStiffness>().unwrap_err();
        assert_eq!(e, "\"25 MN\": unit \"MN\" is not kN m2 or MN m2");
        assert!(
            "19".parse::<ForcePerVolume>()
                .unwrap_err()
                .contains("a unit")
        );
    }
}
