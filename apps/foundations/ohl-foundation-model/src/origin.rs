// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a value comes from ([`Given`]), and a value nobody gave
//! ([`Missing`]).

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{IntoDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

/// Where a value comes from, the surest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// A test at the site or on a sample from it.
    Test,
    /// A ground report for the site.
    Report,
    /// Plans or records of an existing foundation.
    Records,
    /// A map or a profile of another place.
    Map,
    /// A typical value for this kind of ground: to be confirmed.
    Typical,
    /// Assumed: to be confirmed.
    Assumed,
}

impl Origin {
    /// Whether the value has still to be confirmed at the site.
    pub fn to_confirm(self) -> bool {
        self >= Self::Map
    }

    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Test => "test",
            Self::Report => "ground report",
            Self::Records => "records",
            Self::Map => "map or another place, to be confirmed",
            Self::Typical => "typical value, to be confirmed",
            Self::Assumed => "assumed, to be confirmed",
        }
    }
}

/// A value with its origin. Written as a plain value that takes the origin
/// of the table it stands in (`weight = "19 kN/m3"`), or with its own:
/// `weight = { value = "19 kN/m3", origin = "test", source = "sample 4" }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Given<T> {
    /// The value.
    pub value: T,
    /// Its own origin; none: that of its table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// The document, sample or person it is from.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
}

impl<T> Given<T> {
    /// A value of its table's origin.
    pub fn plain(value: T) -> Self {
        Self {
            value,
            origin: None,
            source: String::new(),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Given<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Full<T> {
            value: T,
            #[serde(default)]
            origin: Option<Origin>,
            #[serde(default)]
            source: String,
        }
        struct V<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for V<T> {
            type Value = Given<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a value with a unit, or { value, origin, source }")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Given<T>, E> {
                T::deserialize(v.into_deserializer()).map(Given::plain)
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Given<T>, E> {
                T::deserialize(v.into_deserializer()).map(Given::plain)
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Given<T>, E> {
                T::deserialize(v.into_deserializer()).map(Given::plain)
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Given<T>, E> {
                T::deserialize(v.into_deserializer()).map(Given::plain)
            }
            fn visit_map<A: MapAccess<'de>>(self, m: A) -> Result<Given<T>, A::Error> {
                let f = Full::<T>::deserialize(MapAccessDeserializer::new(m))?;
                Ok(Given {
                    value: f.value,
                    origin: f.origin,
                    source: f.source,
                })
            }
        }
        d.deserialize_any(V(PhantomData))
    }
}

/// A value a calculation needs and nobody gave: the calculation stops and
/// says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    /// What: "friction angle".
    pub what: String,
    /// Of what: "layer 2 (moraine) of ground BH-3".
    pub of: String,
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: no {} given", self.of, self.what)
    }
}

impl std::error::Error for Missing {}
