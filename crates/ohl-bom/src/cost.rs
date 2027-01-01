// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Unit costs (`*.ohlcost`, TOML): the user's own prices, in one currency
//! (a label only; nothing is converted).
//!
//! ```toml
//! format = "ohl-cost"
//! version = 3
//! name = "Example unit costs (invented)"
//! currency = "EUR"
//!
//! [labour]
//! per_structure = 2500.0   # erecting a structure (unless its type says)
//! per_span = 1800.0        # stringing, per span between two structures
//!
//! [[structure]]
//! type = "type-02"
//! price = 38000.0          # supply, without extension
//! foundation = 9000.0      # per structure (optional)
//! erection = 4000.0        # replaces labour.per_structure (optional)
//! extensions = { "+3" = 41000.0 }   # price with each extension
//!
//! [[insulator]]
//! id = "I-220-single"      # insulator assembly id, or an inline string's
//! price = 650.0            # name as the bill of materials lists it
//!
//! [[cable]]
//! id = "acsr-drake-26-7"
//! price_per_m = 7.5
//! stringing_per_m = 1.2    # optional
//!
//! [hardware]
//! spacer_interval = "60 m" # bundles: a spacer every … along each span
//! spacer_price = 45.0
//! dampers_per_span = 2     # per subconductor and span
//! damper_price = 60.0
//!
//! [[fixed]]
//! item = "Site establishment"
//! price = 25000.0
//!
//! [order]                  # optional (version 2): what is ordered
//! tail = "15 m"            # per section end and wire (both ends: twice)
//! allowance_percent = 1.0  # of the cut length
//! price_by_order_length = false   # supply by the cut length (default)
//! jumper_overlap = "1 m"   # optional (version 3): jumpers in two halves
//!                          # overlapping by this length (the clamps bind
//!                          # both); empty: one piece
//! cut_at_every_strain_structure = false   # (version 3) default: a wire
//!                          # runs on through strain structures where the
//!                          # drum allows
//!
//! [[order.cable]]          # one wire type's own (optional)
//! id = "acsr-drake-26-7"
//! tail = "20 m"            # replaces order.tail for it
//! max_length = "2500 m"    # one drum, for this estimate: replaces the
//!                          # wire library's max_length
//! jumper_overlap = "1.5 m" # replaces order.jumper_overlap for it
//! ```
//!
//! `[order]` (2026-12-02) adds a stringing allowance to the bill's cut
//! lengths, shown as their own *order lengths* (the cut lengths never
//! change): per wire, cut length × (1 + `allowance_percent` / 100) + 2 ×
//! `tail`; a jumper takes the percentage only (it is not pulled through
//! blocks). A wire type with neither (its own nor the defaults) has no
//! allowance: nothing is added and no order length given. The wire supply
//! is priced by the cut length unless `price_by_order_length = true`.
//!
//! `jumper_overlap` (version 3, decided 2026-12-02: "Two halves
//! overlap"): each jumper wire is two pieces, one from each section's
//! side, overlapping in the middle over this length (the clamps there
//! bind both halves): its order length is the cut length × (1 +
//! `allowance_percent` / 100) + the overlap, two equal halves of that.
//! None by default (no number is assumed): a jumper is then one piece, as
//! before. `cut_at_every_strain_structure` (version 3, 2026-12-02;
//! default false): the drum proposal cuts every wire at every strain
//! structure (one piece per section, as before); else consecutive
//! sections of one wire run on through the strain structures between
//! them from one drum where the drum's length allows ([`crate::drums`]).

use std::collections::BTreeMap;
use std::path::Path;

use crate::versions::{first_own, priced_note};
use ohl_core::units::Length;
use serde::Deserialize;

/// `format` of a cost file.
pub const COST_FILE_FORMAT: &str = "ohl-cost";
/// Newest format version read: 2 adds `[order]` (the stringing
/// allowance, the drum length per wire type, [`Order`]; 2026-12-02), 3
/// its `jumper_overlap` and `cut_at_every_strain_structure` (2026-12-02)
/// — a file needs it only when it has them; files of versions 1 and 2
/// read unchanged.
pub const COST_FILE_VERSION: u32 = 3;
/// File extension of cost files.
pub const COST_FILE_EXTENSION: &str = "ohlcost";

/// Unit costs of one structure type.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructurePrice {
    /// Structure type id.
    #[serde(rename = "type")]
    pub structure_type: String,
    /// Supply price without extension (none: only its extensions are
    /// priced).
    #[serde(default)]
    pub price: Option<f64>,
    /// Supply price with each extension, by extension name.
    #[serde(default)]
    pub extensions: BTreeMap<String, f64>,
    /// Foundation, per structure.
    #[serde(default)]
    pub foundation: Option<f64>,
    /// Erection labour, per structure (replaces `labour.per_structure`).
    #[serde(default)]
    pub erection: Option<f64>,
}

/// Price of one insulator assembly.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InsulatorPrice {
    /// Insulator assembly id (or an inline string's name in the bill of
    /// materials).
    pub id: String,
    /// Price per assembly.
    pub price: f64,
}

/// Prices of one cable.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CablePrice {
    /// Cable id in the wire library.
    pub id: String,
    /// Supply per metre.
    pub price_per_m: f64,
    /// Stringing labour per metre (optional).
    #[serde(default)]
    pub stringing_per_m: Option<f64>,
}

/// Labour prices that apply to every structure and span.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Labour {
    /// Erecting one structure (a type's `erection` replaces it).
    #[serde(default)]
    pub per_structure: Option<f64>,
    /// Stringing one span between two structures (all its wires).
    #[serde(default)]
    pub per_span: Option<f64>,
}

/// Hardware counted by rule.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hardware {
    /// Bundles: one spacer every this distance along each span (none: no
    /// spacers counted).
    #[serde(default)]
    pub spacer_interval: Option<Length>,
    /// Price per spacer.
    #[serde(default)]
    pub spacer_price: Option<f64>,
    /// Vibration dampers per subconductor and span (0: none counted).
    #[serde(default)]
    pub dampers_per_span: u32,
    /// Price per damper.
    #[serde(default)]
    pub damper_price: Option<f64>,
}

/// A fixed item of the estimate (site establishment, design, …).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedItem {
    /// What it is.
    pub item: String,
    /// Its price.
    pub price: f64,
}

/// What is ordered (`[order]`, cost file version 2, 2026-12-02): the
/// stringing allowance added to the cut lengths as their own order
/// lengths, and the drum length per wire type for this estimate.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    /// Per section end and wire, every wire type without its own (both
    /// ends: twice per wire).
    #[serde(default)]
    pub tail: Option<Length>,
    /// Of the cut length, %, every wire type without its own.
    #[serde(default)]
    pub allowance_percent: Option<f64>,
    /// Price the wire supply by the order length (default: the cut
    /// length, as before).
    #[serde(default)]
    pub price_by_order_length: bool,
    /// The length two jumper halves overlap (the clamps bind both),
    /// every wire type without its own (version 3); none: a jumper is
    /// one piece.
    #[serde(default)]
    pub jumper_overlap: Option<Length>,
    /// The drum proposal cuts each wire at every strain structure (one
    /// piece per section, version 3); default false: consecutive sections
    /// of one wire run on from one drum where it allows.
    #[serde(default)]
    pub cut_at_every_strain_structure: bool,
    /// Per wire type.
    #[serde(rename = "cable", default)]
    pub cables: Vec<OrderCable>,
}

/// One wire type's own allowance and drum length (`[[order.cable]]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderCable {
    /// Wire type id.
    pub id: String,
    /// Per section end and wire (replaces [`Order::tail`]).
    #[serde(default)]
    pub tail: Option<Length>,
    /// Of the cut length, % (replaces [`Order::allowance_percent`]).
    #[serde(default)]
    pub allowance_percent: Option<f64>,
    /// The longest piece in one length (one drum) for this estimate:
    /// replaces the wire library's `max_length`.
    #[serde(default)]
    pub max_length: Option<Length>,
    /// Its jumper halves' overlap (replaces [`Order::jumper_overlap`]).
    #[serde(default)]
    pub jumper_overlap: Option<Length>,
}

/// A wire type's stringing allowance.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Allowance {
    /// Per section end and wire, m.
    pub tail_m: f64,
    /// Of the cut length, %.
    pub percent: f64,
}

impl Allowance {
    /// The order length of one wire whose cut length is `cut`, m, with
    /// `ends` tails (2 for a section, 0 for a jumper).
    pub fn order_length(&self, cut: f64, ends: u32) -> f64 {
        cut * (1.0 + self.percent / 100.0) + f64::from(ends) * self.tail_m
    }
}

impl Order {
    /// The allowance of wire type `cable`: its own tail and percentage,
    /// else the defaults, each on its own; none when neither is given
    /// (nothing added).
    pub fn allowance(&self, cable: &str) -> Option<Allowance> {
        let own = self.own(cable);
        let tail = own.and_then(|c| c.tail).or(self.tail);
        let percent = own
            .and_then(|c| c.allowance_percent)
            .or(self.allowance_percent);
        (tail.is_some() || percent.is_some()).then(|| Allowance {
            tail_m: tail.map_or(0.0, |t| t.si()),
            percent: percent.unwrap_or(0.0),
        })
    }

    /// The overlap of the two halves of wire type `cable`'s jumpers, m:
    /// its own, else the default; none: one piece.
    pub fn jumper_overlap(&self, cable: &str) -> Option<f64> {
        self.own(cable)
            .and_then(|c| c.jumper_overlap)
            .or(self.jumper_overlap)
            .map(|l| l.si())
    }

    /// The drum length this file gives wire type `cable`, m.
    pub fn max_length(&self, cable: &str) -> Option<f64> {
        self.own(cable).and_then(|c| c.max_length).map(|l| l.si())
    }

    /// Wire type `cable`'s own entry; a route's release of it (its
    /// qualified id, C3's question 24) takes the model's entry where the
    /// file names no entry of its own for it
    /// ([`ohl_line::route_libraries::entry_of`]).
    fn own(&self, cable: &str) -> Option<&OrderCable> {
        self.cables.iter().find(|c| c.id == cable).or_else(|| {
            let entry = ohl_line::route_libraries::entry_of(cable);
            (entry != cable)
                .then(|| self.cables.iter().find(|c| c.id == entry))
                .flatten()
        })
    }

    fn check(&self) -> Result<(), String> {
        let tail = |what: String, t: Option<Length>| match t {
            Some(t) if !(t.si().is_finite() && t.si() >= 0.0) => {
                Err(format!("{what}: tail must be a length ≥ 0"))
            }
            _ => Ok(()),
        };
        let percent = |what: String, p: Option<f64>| match p {
            Some(p) if !(p.is_finite() && p >= 0.0) => {
                Err(format!("{what}: allowance_percent must be a number ≥ 0"))
            }
            _ => Ok(()),
        };
        let overlap = |what: String, t: Option<Length>| match t {
            Some(t) if !(t.si().is_finite() && t.si() >= 0.0) => {
                Err(format!("{what}: jumper_overlap must be a length ≥ 0"))
            }
            _ => Ok(()),
        };
        tail("order".into(), self.tail)?;
        percent("order".into(), self.allowance_percent)?;
        overlap("order".into(), self.jumper_overlap)?;
        let mut seen = std::collections::BTreeSet::new();
        for c in &self.cables {
            let what = format!("order, wire type {}", c.id);
            if !seen.insert(c.id.as_str()) {
                return Err(format!("{what} given twice"));
            }
            tail(what.clone(), c.tail)?;
            percent(what.clone(), c.allowance_percent)?;
            overlap(what.clone(), c.jumper_overlap)?;
            if c.max_length
                .is_some_and(|l| !(l.si().is_finite() && l.si() > 0.0))
            {
                return Err(format!("{what}: max_length must be a length above 0"));
            }
        }
        Ok(())
    }
}

/// A cost file.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CostData {
    /// `"ohl-cost"` (optional header).
    #[serde(default)]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default)]
    pub version: Option<u32>,
    /// Name.
    #[serde(default)]
    pub name: String,
    /// Currency label, e.g. `"EUR"`.
    #[serde(default)]
    pub currency: String,
    /// Labour prices.
    #[serde(default)]
    pub labour: Labour,
    /// Structure types.
    #[serde(rename = "structure", default)]
    pub structures: Vec<StructurePrice>,
    /// Insulator assemblies.
    #[serde(rename = "insulator", default)]
    pub insulators: Vec<InsulatorPrice>,
    /// Cables.
    #[serde(rename = "cable", default)]
    pub cables: Vec<CablePrice>,
    /// Hardware rules and prices.
    #[serde(default)]
    pub hardware: Hardware,
    /// Fixed items.
    #[serde(rename = "fixed", default)]
    pub fixed: Vec<FixedItem>,
    /// What is ordered: the stringing allowance and drum lengths
    /// (version 2; none: nothing added).
    #[serde(default)]
    pub order: Order,
}

impl CostData {
    /// Parses and checks a cost file's text.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let data: CostData = toml::from_str(text).map_err(|e| e.to_string())?;
        data.check()?;
        Ok(data)
    }

    /// Reads a cost file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn check(&self) -> Result<(), String> {
        ohl_core::files::check_header(
            self.format.as_deref(),
            self.version,
            COST_FILE_FORMAT,
            COST_FILE_VERSION,
            "cost",
        )?;
        let price = |what: String, p: f64| {
            if p.is_finite() && p >= 0.0 {
                Ok(())
            } else {
                Err(format!("{what}: price must be a number ≥ 0"))
            }
        };
        let mut seen = std::collections::BTreeSet::new();
        for s in &self.structures {
            if !seen.insert(s.structure_type.as_str()) {
                return Err(format!("structure type {} priced twice", s.structure_type));
            }
            for p in [s.price, s.foundation, s.erection].into_iter().flatten() {
                price(format!("structure type {}", s.structure_type), p)?;
            }
            for (e, p) in &s.extensions {
                price(
                    format!("structure type {} extension {e}", s.structure_type),
                    *p,
                )?;
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for i in &self.insulators {
            if !seen.insert(i.id.as_str()) {
                return Err(format!("insulator {} priced twice", i.id));
            }
            price(format!("insulator {}", i.id), i.price)?;
        }
        let mut seen = std::collections::BTreeSet::new();
        for c in &self.cables {
            if !seen.insert(c.id.as_str()) {
                return Err(format!("wire type {} priced twice", c.id));
            }
            price(format!("wire type {}", c.id), c.price_per_m)?;
            if let Some(p) = c.stringing_per_m {
                price(format!("wire type {} stringing", c.id), p)?;
            }
        }
        for p in [self.labour.per_structure, self.labour.per_span]
            .into_iter()
            .flatten()
        {
            price("labour".into(), p)?;
        }
        for p in [self.hardware.spacer_price, self.hardware.damper_price]
            .into_iter()
            .flatten()
        {
            price("hardware".into(), p)?;
        }
        if self
            .hardware
            .spacer_interval
            .is_some_and(|i| i.si().is_nan() || i.si() <= 0.0)
        {
            return Err("hardware.spacer_interval must be above 0".into());
        }
        for f in &self.fixed {
            price(format!("fixed item {}", f.item), f.price)?;
        }
        self.order.check()
    }

    /// The prices of a structure type.
    pub fn structure(&self, structure_type: &str) -> Option<&StructurePrice> {
        // A route's version of a type: the model's prices where the file names
        // none of its own, as for a wire (said: [`Self::priced_as_the_models`]).
        first_own(structure_type, |id| {
            self.structures.iter().find(|s| s.structure_type == id)
        })
        .map(|x| x.0)
    }

    /// What is said of the versions in `bom` ([`crate::versions`]) that this
    /// file has no price of their own for, priced as the model's.
    pub(crate) fn priced_as_the_models(&self, bom: &crate::Bom) -> Vec<String> {
        let mut types: Vec<&str> = (bom.structures.iter())
            .filter_map(|s| s.structure_type.as_deref())
            .filter(|t| !self.structures.iter().any(|s| s.structure_type == *t))
            .filter(|t| self.structure(t).is_some())
            .collect();
        types.dedup();
        let assemblies = (bom.insulators.iter())
            .map(|i| i.id.as_str())
            .filter(|i| !self.insulators.iter().any(|x| x.id == *i))
            .filter(|i| self.insulator(i).is_some());
        (types.into_iter().map(|t| priced_note("structure type", t)))
            .chain(assemblies.map(|i| priced_note("insulator assembly", i)))
            .collect()
    }

    /// Supply price of a structure type with an extension (none: the
    /// type's base price).
    pub fn structure_supply(&self, structure_type: &str, extension: Option<&str>) -> Option<f64> {
        let s = self.structure(structure_type)?;
        match extension {
            None => s.price,
            Some(e) => s.extensions.get(e).copied(),
        }
    }

    /// Everything one structure of a type costs: supply, foundation and
    /// erection (none without a supply price).
    pub fn structure_total(&self, structure_type: &str, extension: Option<&str>) -> Option<f64> {
        let supply = self.structure_supply(structure_type, extension)?;
        let s = self.structure(structure_type)?;
        Some(
            supply
                + s.foundation.unwrap_or(0.0)
                + s.erection.or(self.labour.per_structure).unwrap_or(0.0),
        )
    }

    /// The price of an insulator assembly.
    pub fn insulator(&self, id: &str) -> Option<f64> {
        first_own(id, |id| self.insulators.iter().find(|i| i.id == id)).map(|x| x.0.price)
    }

    /// The prices of a cable.
    pub fn cable(&self, id: &str) -> Option<&CablePrice> {
        // A route's release of a wire (C3's question 24): the model's
        // price where the file names none of its own.
        self.cables.iter().find(|c| c.id == id).or_else(|| {
            let entry = ohl_line::route_libraries::entry_of(id);
            (entry != id)
                .then(|| self.cables.iter().find(|c| c.id == entry))
                .flatten()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_documented_example() {
        let doc = include_str!("cost.rs")
            .lines()
            .skip_while(|l| !l.starts_with("//! ```toml"))
            .skip(1)
            .take_while(|l| !l.starts_with("//! ```"))
            .map(|l| l.trim_start_matches("//!").trim_start())
            .collect::<Vec<_>>()
            .join("\n");
        let c = CostData::from_toml(&doc).unwrap();
        assert_eq!(c.currency, "EUR");
        assert_eq!(c.structure_supply("type-02", None), Some(38000.0));
        assert_eq!(c.structure_supply("type-02", Some("+3")), Some(41000.0));
        assert_eq!(c.structure_total("type-02", None), Some(51000.0));
        assert_eq!(c.hardware.spacer_interval.unwrap().si(), 60.0);
        assert_eq!(c.cable("acsr-drake-26-7").unwrap().price_per_m, 7.5);
        // The allowance: the wire type's own tail, the default percentage.
        let a = c.order.allowance("acsr-drake-26-7").unwrap();
        assert_eq!((a.tail_m, a.percent), (20.0, 1.0));
        let other = c.order.allowance("other").unwrap();
        assert_eq!((other.tail_m, other.percent), (15.0, 1.0));
        assert_eq!(c.order.max_length("acsr-drake-26-7"), Some(2500.0));
        assert_eq!(c.order.max_length("other"), None);
        assert!(!c.order.price_by_order_length);
        assert_eq!(c.order.jumper_overlap("acsr-drake-26-7"), Some(1.5));
        assert_eq!(c.order.jumper_overlap("other"), Some(1.0));
        assert!(!c.order.cut_at_every_strain_structure);
    }

    /// `jumper_overlap` and `cut_at_every_strain_structure` (version 3,
    /// 2026-12-02): files of version 1 and 2 read unchanged (no overlap,
    /// not cut at every strain structure); bad values refused.
    #[test]
    fn jumper_overlap_and_old_files() {
        for v in [1, 2] {
            let old = CostData::from_toml(&format!(
                "format = \"ohl-cost\"\nversion = {v}\n[[cable]]\nid = \"a\"\nprice_per_m = 2.0"
            ))
            .unwrap();
            assert_eq!(old.order.jumper_overlap("a"), None);
            assert!(!old.order.cut_at_every_strain_structure);
        }
        let v2 = CostData::from_toml("version = 2\n[order]\ntail = \"10 m\"").unwrap();
        assert_eq!(v2.order.jumper_overlap("a"), None);
        let c = CostData::from_toml(
            "version = 3\n[order]\njumper_overlap = \"1 m\"\n\
             cut_at_every_strain_structure = true\n\
             [[order.cable]]\nid = \"a\"\njumper_overlap = \"0.8 m\"",
        )
        .unwrap();
        assert_eq!(c.order.jumper_overlap("a"), Some(0.8));
        assert_eq!(c.order.jumper_overlap("b"), Some(1.0));
        assert!(c.order.cut_at_every_strain_structure);
        // An overlap alone gives no stringing allowance.
        assert_eq!(c.order.allowance("b"), None);
        assert!(CostData::from_toml("[order]\njumper_overlap = \"-1 m\"").is_err());
        assert!(
            CostData::from_toml("[[order.cable]]\nid = \"a\"\njumper_overlap = \"-1 m\"").is_err()
        );
        assert!(CostData::from_toml("version = 4").is_err());
    }

    /// `[order]` (version 2, 2026-12-02): a file without it (version 1)
    /// reads as before, no allowance for any wire type; by hand, 1000 m
    /// cut with 2 % and 10 m tails: 1000 × 1.02 + 2 × 10 = 1040 m; a
    /// jumper (no tails) 10 m → 10.2 m; bad values refused.
    #[test]
    fn order_allowance_by_hand_and_old_files() {
        let old = CostData::from_toml(
            "format = \"ohl-cost\"\nversion = 1\n[[cable]]\nid = \"a\"\nprice_per_m = 2.0",
        )
        .unwrap();
        assert_eq!(old.order, Order::default());
        assert_eq!(old.order.allowance("a"), None);
        let c = CostData::from_toml(
            "version = 2\n[order]\nallowance_percent = 2.0\n[[order.cable]]\nid = \"a\"\n\
             tail = \"10 m\"\n[[order.cable]]\nid = \"b\"\nmax_length = \"2 km\"",
        )
        .unwrap();
        let a = c.order.allowance("a").unwrap();
        assert_eq!(a.order_length(1000.0, 2), 1040.0);
        assert!((a.order_length(10.0, 0) - 10.2).abs() < 1e-12);
        let b = c.order.allowance("b").unwrap();
        assert_eq!((b.tail_m, b.percent), (0.0, 2.0));
        assert_eq!(c.order.max_length("b"), Some(2000.0));
        assert!(CostData::from_toml("[order]\ntail = \"-1 m\"").is_err());
        assert!(CostData::from_toml("[order]\nallowance_percent = -1.0").is_err());
        assert!(CostData::from_toml("[[order.cable]]\nid = \"a\"\nmax_length = \"0 m\"").is_err());
        assert!(
            CostData::from_toml("[[order.cable]]\nid = \"a\"\n[[order.cable]]\nid = \"a\"")
                .is_err()
        );
        assert!(CostData::from_toml("[order]\nunknown = 1").is_err());
    }

    #[test]
    fn rejects_bad_prices_and_duplicates() {
        assert!(CostData::from_toml("[[cable]]\nid = \"a\"\nprice_per_m = -1.0").is_err());
        assert!(
            CostData::from_toml(
                "[[insulator]]\nid = \"a\"\nprice = 1.0\n[[insulator]]\nid = \"a\"\nprice = 2.0"
            )
            .is_err()
        );
        assert!(CostData::from_toml("format = \"ohl-line\"").is_err());
        assert!(CostData::from_toml("unknown = 1").is_err());
    }
}
