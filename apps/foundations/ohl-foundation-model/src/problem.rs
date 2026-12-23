// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a file's values cannot be, and which value it is: for a program that
//! edits the file, which says it at the field.

use std::fmt;

/// Something that cannot be built or calculated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The value it is said of, as the way to it in the file:
    /// `footing.pad_height`, `footing.pile.0.casing.wall` (rows counted from
    /// 0). Empty: the whole file.
    pub at: String,
    /// The other values it depends on.
    pub with: Vec<String>,
    /// Of what, where the text alone does not say it ("layer 2 (Moraine) of
    /// ground BH-3").
    pub of: String,
    /// In words.
    pub text: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.of.is_empty() {
            write!(f, "{}: ", self.of)?;
        }
        f.write_str(&self.text)
    }
}

/// The problems found, in the order looked for.
#[derive(Default)]
pub(crate) struct Problems {
    pub all: Vec<Problem>,
    /// What the ways start with.
    pub base: String,
    /// Of what they are.
    pub of: String,
}

impl Problems {
    /// `text` said of `at`, a way below [`Self::base`].
    pub fn say(&mut self, at: &str, text: impl Into<String>) {
        self.say_with(at, &[], text);
    }

    /// The same, where the values `with` count too.
    pub fn say_with(&mut self, at: &str, with: &[&str], text: impl Into<String>) {
        let way = |to: &str| match (self.base.as_str(), to) {
            ("", to) => to.to_owned(),
            (base, "") => base.to_owned(),
            (base, to) => format!("{base}.{to}"),
        };
        self.all.push(Problem {
            at: way(at),
            with: with.iter().map(|w| way(w)).collect(),
            of: self.of.clone(),
            text: text.into(),
        });
    }

    /// The one said last depends on `others` too, whole ways.
    pub fn also_with(&mut self, others: impl IntoIterator<Item = String>) {
        if let Some(p) = self.all.last_mut() {
            p.with.extend(others);
        }
    }

    /// Said where `v` is not finite and above 0; `what` names it.
    pub fn positive(&mut self, at: &str, what: &str, v: f64) {
        if !(v.is_finite() && v > 0.0) {
            self.say(at, format!("{what} is not above 0"));
        }
    }

    /// The first one, in words.
    pub fn first(self) -> Result<(), String> {
        (self.all.into_iter().next()).map_or(Ok(()), |p| Err(p.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use crate::foundation::FoundationType;
    use crate::ground::GroundProfile;

    /// Each with the way to its value; the refusal is the first.
    #[test]
    fn every_problem_is_said_at_its_value() {
        let f: FoundationType = toml::from_str(
            r#"
            id = "f"
            [footing]
            length = "2 m"
            width = "2 m"
            pad_height = "3 m"
            chimney_width = "2.5 m"
            depth = "1 m"
            [[footing.pile]]
            at = [["0.95 m", "0 m"]]
            length = "9 m"
            bond_length = "10 m"
            diameter = "180 mm"
            bar_diameter = "200 mm"
            casing = { diameter = "190 mm", wall = "8 mm", length = "3 m", yield = "240 MPa" }
            "#,
        )
        .unwrap();
        let all = f.problems();
        let at: Vec<&str> = all.iter().map(|p| p.at.as_str()).collect();
        assert_eq!(
            at,
            [
                "footing.chimney_width",
                "footing.pad_height",
                "footing.pile.0.bond_length",
                "footing.pile.0.casing.diameter",
                "footing.pile.0.bar_diameter",
                "footing.pile.0.at"
            ]
        );
        assert_eq!(all[1].with, ["footing.depth"]);
        assert_eq!(
            all[5].with,
            ["footing.pile.0.diameter", "footing.width", "footing.length"]
        );
        assert_eq!(
            all[2].to_string(),
            "pile row 1: bond_length is longer than the pile"
        );
        assert_eq!(f.check().unwrap_err(), all[0].to_string());

        let g: GroundProfile = toml::from_str(
            r#"
            id = "g"
            origin = "report"
            [[layer]]
            name = "a"
            weight = "20 kN/m3"
            weight_saturated = "19 kN/m3"
            [[layer]]
            name = "b"
            poisson_ratio = 0.6
            "#,
        )
        .unwrap();
        let at: Vec<String> = g.problems().into_iter().map(|p| p.at).collect();
        assert_eq!(
            at,
            [
                "layer.0.to",
                "layer.0.weight_saturated",
                "layer.1.poisson_ratio"
            ]
        );
    }
}
