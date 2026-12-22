// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Micropiles under a footing's pad: a hole drilled to `diameter`, a steel
//! bar in it, a casing round its upper part where there is one, grout. One
//! `[[footing.pile]]` per row of the same piles:
//!
//! ```toml
//! [[footing.pile]]
//! name = "outer row"
//! at = [["0.7 m", "-0.7 m"], ["0.7 m", "0.7 m"]]   # the heads, see below
//! rake = "10 deg"              # off the upright; not given: upright
//! towards = "90 deg"           # the way the toe goes, seen from above
//! length = "9 m"               # along the pile, from the pad's underside
//! bond_length = "6 m"          # the lowest part, that holds in the ground
//! diameter = "180 mm"          # the hole's
//! bar_diameter = "40 mm"       # or bar_area
//! bar_yield = "500 MPa"
//! casing = { diameter = "140 mm", wall = "8 mm", length = "3 m", yield = "240 MPa", threaded = true }
//! elasticity = "200 GPa"       # of the steel
//! grout_strength = "30 MPa"    # optional: else only the steel carries a push
//! grout_elasticity = "20 GPa"  # optional: else only the steel is stiff
//! head = "hinged"              # optional: or "fixed"; not given: both are calculated
//! tested = { push = "900 kN", stiffness = "120000 kN/m", origin = "test" }  # optional
//! ```
//!
//! The heads are counted from the middle of the pad: across the line, then
//! along it, **as they are under the leg ahead on the right**. Under the
//! other legs they are mirrored, positions and directions: a positive number
//! always points away from the middle of the structure. `towards` is
//! clockwise from the line ahead, under that same leg.
//!
//! What the ground holds on a pile (`bond_strength`) belongs to the ground's
//! layers; what a pile held in a load test comes here and counts instead.

use ohl_core::units::{Angle, Area, Force, ForcePerLength, Length, Stress};
use serde::{Deserialize, Serialize};

use crate::origin::Origin;

/// A row of the same micropiles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PileRow {
    /// Name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The heads from the middle of the pad, across the line and along it,
    /// under the leg ahead on the right.
    pub at: Vec<[Length; 2]>,
    /// Off the upright.
    #[serde(default)]
    pub rake: Angle,
    /// The way the toe goes, from the line ahead, clockwise from above,
    /// under the leg ahead on the right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub towards: Option<Angle>,
    /// Along the pile, from the pad's underside to the toe.
    pub length: Length,
    /// The lowest part of it, that holds in the ground.
    pub bond_length: Length,
    /// The hole's diameter.
    pub diameter: Length,
    /// The bar's area; or `bar_diameter`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_area: Option<Area>,
    /// The bar's diameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_diameter: Option<Length>,
    /// The bar's yield strength.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_yield: Option<Stress>,
    /// A casing that stays in the hole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casing: Option<Casing>,
    /// The steel's modulus of elasticity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elasticity: Option<Stress>,
    /// The grout's compressive strength; none: only the steel carries a
    /// push.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grout_strength: Option<Stress>,
    /// The grout's modulus of elasticity; none: only the steel is stiff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grout_elasticity: Option<Stress>,
    /// How the pad holds its head; none: not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<PileHead>,
    /// A load test on such a pile in the same ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested: Option<PileTest>,
}

/// How a pad holds the head of a pile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PileHead {
    /// It turns only with the pad.
    Fixed,
    /// It turns freely.
    Hinged,
}

/// A steel tube round the upper part of a pile, from its head down.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Casing {
    /// Its outer diameter, less what may rust away.
    pub diameter: Length,
    /// Its wall, less the same.
    pub wall: Length,
    /// From the pad's underside down.
    pub length: Length,
    /// Its yield strength.
    #[serde(rename = "yield")]
    pub yields_at: Stress,
    /// Whether its pieces are screwed together; none: not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threaded: Option<bool>,
}

/// What a pile did in a load test on site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PileTest {
    /// Where its values come from.
    pub origin: Origin,
    /// The document they are in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The most the ground held on it, pulled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<Force>,
    /// The same, pushed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<Force>,
    /// The force over the movement of its head.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stiffness: Option<ForcePerLength>,
}

/// The area of a circle.
fn circle(diameter: f64) -> f64 {
    std::f64::consts::FRAC_PI_4 * diameter * diameter
}

/// The areas in a pile's section, m².
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    /// The bar's.
    pub bar: f64,
    /// The casing's (0 below it).
    pub casing: f64,
    /// The grout's: inside the casing, or in the whole hole below it.
    pub grout: f64,
}

impl PileRow {
    /// Its name, or its number (`k` from 0).
    pub fn title(&self, k: usize) -> String {
        if self.name.is_empty() {
            format!("row {}", k + 1)
        } else {
            self.name.clone()
        }
    }

    /// The bar's area, m².
    pub fn bar(&self) -> f64 {
        self.bar_area
            .map(Area::si)
            .or(self.bar_diameter.map(|d| circle(d.si())))
            .unwrap_or(0.0)
    }

    /// The section inside the casing (none: it has none) and below it.
    pub fn sections(&self) -> (Option<Section>, Section) {
        let bar = self.bar();
        let cased = self.casing.map(|c| {
            let inside = circle(c.diameter.si() - 2.0 * c.wall.si());
            Section {
                bar,
                casing: circle(c.diameter.si()) - inside,
                grout: inside - bar,
            }
        });
        let below = Section {
            bar,
            casing: 0.0,
            grout: circle(self.diameter.si()) - bar,
        };
        (cased, below)
    }

    /// The way the pile goes from its head under the leg ahead on the
    /// right, a unit vector: right, ahead, down.
    pub fn axis(&self) -> [f64; 3] {
        let (sin, cos) = self.rake.si().sin_cos();
        let (right, ahead) = self.towards.map_or((0.0, 0.0), |a| a.si().sin_cos());
        [sin * right, sin * ahead, cos]
    }

    /// Whether it can be drilled under a pad `pad` m across and along.
    pub(crate) fn check(&self, k: usize, pad: [f64; 2]) -> Result<(), String> {
        let row = format!("pile {}", self.title(k));
        let positive = |what: &str, v: f64| {
            if v.is_finite() && v > 0.0 {
                Ok(())
            } else {
                Err(format!("{row}: {what} is not above 0"))
            }
        };
        if self.at.is_empty() {
            return Err(format!("{row}: no pile in it (`at`)"));
        }
        for (what, v) in [
            ("length", self.length.si()),
            ("bond_length", self.bond_length.si()),
            ("diameter", self.diameter.si()),
        ] {
            positive(what, v)?;
        }
        for (what, v) in [
            ("bar_yield", self.bar_yield),
            ("elasticity", self.elasticity),
            ("grout_strength", self.grout_strength),
            ("grout_elasticity", self.grout_elasticity),
        ] {
            v.map_or(Ok(()), |v| positive(what, v.si()))?;
        }
        if self.bar_area.is_some() == self.bar_diameter.is_some() {
            return Err(format!("{row}: a bar takes bar_area or bar_diameter"));
        }
        let bar = (self.bar_area.map(Area::si)).or(self.bar_diameter.map(Length::si));
        positive("the bar", bar.unwrap_or(0.0))?;
        if self.bond_length > self.length {
            return Err(format!("{row}: bond_length is longer than the pile"));
        }
        if !(0.0..std::f64::consts::FRAC_PI_2).contains(&self.rake.si()) {
            return Err(format!("{row}: rake from 0 to below 90 deg"));
        }
        if (self.rake.si() > 0.0) != self.towards.is_some() {
            return Err(format!("{row}: rake and towards belong together"));
        }
        if self.towards.is_some_and(|a| !a.si().is_finite()) {
            return Err(format!("{row}: towards is not a number"));
        }
        if let Some(c) = &self.casing {
            for (what, v) in [
                ("the casing's diameter", c.diameter.si()),
                ("the casing's wall", c.wall.si()),
                ("the casing's length", c.length.si()),
                ("the casing's yield", c.yields_at.si()),
            ] {
                positive(what, v)?;
            }
            if c.length > self.length || c.diameter > self.diameter {
                return Err(format!("{row}: the casing does not fit into the hole"));
            }
        }
        let (cased, below) = self.sections();
        if [cased, Some(below)]
            .into_iter()
            .flatten()
            .any(|s| s.grout < 0.0)
            || self
                .casing
                .is_some_and(|c| c.wall.si() * 2.0 >= c.diameter.si())
        {
            return Err(format!("{row}: the bar does not fit into it"));
        }
        if let Some(t) = &self.tested {
            for (what, v) in [
                ("the tested pull", t.pull.map(Force::si)),
                ("the tested push", t.push.map(Force::si)),
                ("the tested stiffness", t.stiffness.map(ForcePerLength::si)),
            ] {
                v.map_or(Ok(()), |v| positive(what, v))?;
            }
        }
        let half = self.diameter.si() / 2.0;
        for p in &self.at {
            let out = |i: usize| p[i].si().abs() + half > pad[i] / 2.0 + 1e-9;
            if !(p[0].si().is_finite() && p[1].si().is_finite()) || out(0) || out(1) {
                return Err(format!(
                    "{row}: a head at {}, {} is not under the pad",
                    p[0], p[1]
                ));
            }
        }
        Ok(())
    }
}

/// Whether the rows can stand together under a pad `pad` m across and along.
pub(crate) fn check(rows: &[PileRow], pad: [f64; 2]) -> Result<(), String> {
    let mut heads: Vec<([f64; 2], f64)> = Vec::new();
    for (k, row) in rows.iter().enumerate() {
        row.check(k, pad)?;
        for p in &row.at {
            let at = p.map(Length::si);
            let d = row.diameter.si();
            if (heads.iter())
                .any(|(q, e)| (at[0] - q[0]).hypot(at[1] - q[1]) < (d + e) / 2.0 - 1e-9)
            {
                return Err(format!(
                    "pile {}: a head at {}, {} is in another pile",
                    row.title(k),
                    p[0],
                    p[1]
                ));
            }
            heads.push((at, d));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::foundation::FoundationType;

    const PILED: &str = r#"
        id = "f"
        [footing]
        length = "2 m"
        width = "2 m"
        pad_height = "0.6 m"
        chimney_width = "0.6 m"
        depth = "1.6 m"
        [[footing.pile]]
        at = [["0.7 m", "-0.7 m"], ["0.7 m", "0.7 m"]]
        rake = "10 deg"
        towards = "90 deg"
        length = "9 m"
        bond_length = "6 m"
        diameter = "180 mm"
        bar_diameter = "40 mm"
        bar_yield = "500 MPa"
        casing = { diameter = "140 mm", wall = "8 mm", length = "3 m", yield = "240 MPa" }
        elasticity = "200 GPa"
        tested = { push = "900 kN", stiffness = "120000 kN/m", origin = "typical" }
        [concrete]
        density = "2400 kg/m3"
    "#;

    #[test]
    fn a_row_is_read_and_written() {
        let f = FoundationType::parse(PILED).unwrap();
        let row = &f.footing.as_ref().unwrap().piles[0];
        let (cased, below) = row.sections();
        let quarter = std::f64::consts::FRAC_PI_4;
        let bar = quarter * 1.6e-3;
        let cased = cased.unwrap();
        assert!((cased.casing - quarter * (0.14f64.powi(2) - 0.124f64.powi(2))).abs() < 1e-12);
        assert!((cased.grout - (quarter * 0.124f64.powi(2) - bar)).abs() < 1e-12);
        assert!((below.grout - (quarter * 0.18f64.powi(2) - bar)).abs() < 1e-12);
        let [right, ahead, down] = row.axis();
        assert!((right - 10f64.to_radians().sin()).abs() < 1e-12 && ahead.abs() < 1e-12);
        assert!((down - 10f64.to_radians().cos()).abs() < 1e-12);
        assert_eq!(
            f.to_confirm(),
            ["pile row 1 of foundation f: load test (typical value, to be confirmed)"]
        );
        let again = FoundationType::parse(&toml::to_string(&f).unwrap()).unwrap();
        assert_eq!(again, f);
    }

    #[test]
    fn what_cannot_be_drilled_is_refused() {
        for (from, to, says) in [
            (
                "bond_length = \"6 m\"",
                "bond_length = \"10 m\"",
                "longer than",
            ),
            ("rake = \"10 deg\"", "", "belong together"),
            (
                "diameter = \"180 mm\"",
                "diameter = \"130 mm\"",
                "does not fit",
            ),
            (
                "bar_diameter = \"40 mm\"",
                "bar_diameter = \"130 mm\"",
                "does not fit",
            ),
            ("bar_diameter = \"40 mm\"", "", "bar_area or"),
            (
                "[\"0.7 m\", \"0.7 m\"]",
                "[\"0.95 m\", \"0.7 m\"]",
                "under the pad",
            ),
            (
                "[\"0.7 m\", \"0.7 m\"]",
                "[\"0.7 m\", \"-0.6 m\"]",
                "in another pile",
            ),
            (", origin = \"typical\"", "", "origin"),
            (
                "bar_yield = \"500 MPa\"",
                "bar_yield = \"-1 MPa\"",
                "above 0",
            ),
        ] {
            assert!(PILED.contains(from), "{from}");
            let e = FoundationType::parse(&PILED.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains(says), "{from}: {e}");
        }
    }
}
