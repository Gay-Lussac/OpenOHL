// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Point class schemes (`*.ohlc`).
//!
//! What a class number means depends on who classified the data: the ASPRS
//! LAS standard ([`ClassScheme::asprs`]) or a utility's or surveyor's own
//! scheme. A scheme file names every class and gives it **roles** — free
//! words such as `ground`, `vegetation`, `building`, `conductor` — and
//! tools pick classes by role ([`ClassScheme::codes_with_role`]), so the
//! same tools work with any scheme. A class may have several roles (an
//! asphalt road is `ground` and `road`); roles are not a fixed list.
//!
//! ```toml
//! format = "ohl-lidar-classes"
//! version = 1
//! id = "my-survey"
//! name = "Survey company X, project Y"
//!
//! [[class]]
//! code = 1
//! name = "Terrain"
//! roles = ["ground"]
//! color = "#96805f"   # display colour (optional; else from the roles)
//! ```
//!
//! Survey points take the same classes (decided 2026-12-08: one rule set
//! for LiDAR and survey points): `[[survey_code]]` maps a survey file's
//! feature codes to a class, with the height of the object standing on
//! the surveyed point ([`SurveyCode`], [`crate::survey`]; file version 2,
//! written only when the scheme has survey codes):
//!
//! ```toml
//! [[survey_code]]
//! code = "BLD*"       # `*` any text, `?` one character, case-insensitive
//! class = 6
//! height = 0.0        # m above the surveyed point (default 0)
//! ```
//!
//! Roles used by OpenOHL so far: `ground` (terrain surface). Suggested for
//! clearance rules and future tools: `vegetation`, `building`, `water`,
//! `road`, `railway`, `bridge`, `structure`, `insulator`, `conductor`,
//! `shield_wire`, `load_object`, `other_line_structure`,
//! `other_line_conductor`, `object`, `noise`, `temporary`,
//! `unclassified`.

use std::collections::BTreeSet;
use std::path::Path;

use ohl_core::text::parse_rgb;
use serde::{Deserialize, Serialize};

/// File extension of class schemes.
pub const CLASS_FILE_EXTENSION: &str = "ohlc";
/// Format identifier.
pub const CLASS_FILE_FORMAT: &str = "ohl-lidar-classes";
/// Newest format version read, and the one written with survey codes
/// (without them version 1 is written, as before: older builds read it).
pub const CLASS_FILE_VERSION: u32 = 2;

const ASPRS: &str = include_str!("../../../libraries/lidar-classes/asprs-las-1.4.ohlc");

/// One class of a scheme.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClassDef {
    /// Class number in the point cloud.
    pub code: u8,
    /// Name.
    pub name: String,
    /// Roles (free words, lower case).
    #[serde(default)]
    pub roles: Vec<String>,
    /// Notes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Display colour `#rrggbb` (none: from the roles).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl ClassDef {
    /// The display colour given, as RGB.
    pub fn rgb(&self) -> Option<[u8; 3]> {
        self.color.as_deref().and_then(parse_rgb)
    }
}

/// A survey feature code mapped to a class of the scheme (2026-12-12).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SurveyCode {
    /// The feature code: `*` any text, `?` one character,
    /// case-insensitive ([`ohl_core::pattern::matches`]); the first entry
    /// matching a point's code gives its class.
    pub code: String,
    /// The class (a class of the scheme): its roles say what the point is
    /// — a class with the `ground` role stays in the terrain surface, any
    /// other leaves it and is a target of the point rules only.
    pub class: u8,
    /// The height of the object standing on the surveyed point, m (a
    /// building measured at its foot, a road's vehicle height): the
    /// target is that much above the point; 0 for a point surveyed on
    /// the object itself (a wire, a roof).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub height: f64,
    /// Notes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// The highest object height a survey code may give, m.
pub const MAX_SURVEY_HEIGHT: f64 = 500.0;

/// A class scheme.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClassScheme {
    /// `"ohl-lidar-classes"` (optional header).
    #[serde(default)]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default)]
    pub version: Option<u32>,
    /// Id.
    pub id: String,
    /// Name.
    pub name: String,
    /// Where the scheme comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Classes.
    #[serde(rename = "class", default)]
    pub classes: Vec<ClassDef>,
    /// Survey feature codes mapped to classes (version 2; none: every
    /// survey point is ground, as before).
    #[serde(rename = "survey_code", default, skip_serializing_if = "Vec::is_empty")]
    pub survey_codes: Vec<SurveyCode>,
}

impl ClassScheme {
    /// Parses and checks a scheme.
    pub fn parse(text: &str) -> Result<Self, String> {
        let scheme: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            scheme.format.as_deref(),
            scheme.version,
            CLASS_FILE_FORMAT,
            CLASS_FILE_VERSION,
            "class scheme",
        )?;
        let mut codes = BTreeSet::new();
        for c in &scheme.classes {
            if !codes.insert(c.code) {
                return Err(format!("class {} is defined twice", c.code));
            }
            if let Some(col) = &c.color
                && parse_rgb(col).is_none()
            {
                return Err(format!("class {}: color \"{col}\" is not #rrggbb", c.code));
            }
            if let Some(r) = c.roles.iter().find(|r| {
                r.is_empty()
                    || !r
                        .chars()
                        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
            }) {
                return Err(format!(
                    "class {}: role \"{r}\" must be lower-case letters, digits and _",
                    c.code
                ));
            }
        }
        for (k, sc) in scheme.survey_codes.iter().enumerate() {
            let at = format!("survey code {} (\"{}\")", k + 1, sc.code);
            if sc.code.trim().is_empty() {
                return Err(format!("{at}: no code"));
            }
            if scheme.class(sc.class).is_none() {
                return Err(format!("{at}: class {} is not in the scheme", sc.class));
            }
            if !(sc.height.is_finite() && (0.0..=MAX_SURVEY_HEIGHT).contains(&sc.height)) {
                return Err(format!(
                    "{at}: height {} m is not between 0 and {MAX_SURVEY_HEIGHT} m",
                    sc.height
                ));
            }
        }
        Ok(scheme)
    }

    /// The survey code entry a point's feature `code` takes: the first
    /// that matches; none for an empty code or one not mapped.
    pub fn survey_code(&self, code: &str) -> Option<&SurveyCode> {
        let code = code.trim();
        if code.is_empty() {
            return None;
        }
        self.survey_codes
            .iter()
            .find(|c| ohl_core::pattern::matches(c.code.trim(), code))
    }

    /// Whether class `code` has the role `role`.
    pub fn has_role(&self, code: u8, role: &str) -> bool {
        self.class(code)
            .is_some_and(|c| c.roles.iter().any(|r| r == role))
    }

    /// Reads a scheme file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The text of the scheme file `path` to keep with an import, checked;
    /// `Err` says why it cannot be used. An import never stops for it
    /// (decided 2026-10-27): the caller warns and imports with the
    /// standard classes ([`ClassScheme::asprs`]), the classes kept as they
    /// are in the files.
    pub fn text_for_import(path: &Path) -> Result<String, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(text)
    }

    /// The scheme as a file (`.ohlc`).
    pub fn to_toml(&self) -> String {
        let mut s = self.clone();
        s.format = Some(CLASS_FILE_FORMAT.into());
        // Version 1 without survey codes: older builds read it.
        s.version = Some(if s.survey_codes.is_empty() {
            1
        } else {
            CLASS_FILE_VERSION
        });
        toml::to_string(&s).unwrap_or_default()
    }

    /// The ASPRS LAS 1.4 standard classes (`libraries/lidar-classes`).
    pub fn asprs() -> Self {
        Self::parse(ASPRS).expect("built-in scheme is valid")
    }

    /// The class with this number.
    pub fn class(&self, code: u8) -> Option<&ClassDef> {
        self.classes.iter().find(|c| c.code == code)
    }

    /// Class numbers having `role`, ascending.
    pub fn codes_with_role(&self, role: &str) -> Vec<u8> {
        let mut codes: Vec<u8> = self
            .classes
            .iter()
            .filter(|c| c.roles.iter().any(|r| r == role))
            .map(|c| c.code)
            .collect();
        codes.sort_unstable();
        codes
    }

    /// All roles used.
    pub fn roles(&self) -> BTreeSet<&str> {
        self.classes
            .iter()
            .flat_map(|c| c.roles.iter().map(String::as_str))
            .collect()
    }
}

#[cfg(test)]
mod tests {

    /// A scheme kept with an import is checked; one that does not read
    /// (here: an old format) says why, so the caller can warn and import
    /// with the standard classes (decided 2026-10-27).
    #[test]
    fn a_scheme_for_an_import_is_checked() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-lidar-{}-import", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.ohlc");
        std::fs::write(
            &good,
            "format = \"ohl-lidar-classes\"\nid = \"x\"\nname = \"X\"\n[[class]]\ncode = 2\nname = \"ground\"\nroles = [\"ground\"]\n",
        )
        .unwrap();
        assert!(
            ClassScheme::text_for_import(&good)
                .unwrap()
                .contains("ground")
        );
        let old = dir.join("old.ohlc");
        std::fs::write(
            &old,
            std::fs::read_to_string(&good)
                .unwrap()
                .replace("ohl-", "ols-"),
        )
        .unwrap();
        let e = ClassScheme::text_for_import(&old).unwrap_err();
        assert!(e.contains("old.ohlc"), "{e}");
        assert!(ClassScheme::text_for_import(&dir.join("missing.ohlc")).is_err());
    }

    use super::*;

    #[test]
    fn colours_are_read_checked_and_written() {
        let text = "id = \"x\"\nname = \"X\"\n[[class]]\ncode = 3\nname = \"Tree\"\nroles = [\"vegetation\"]\ncolor = \"#40a050\"\n[[class]]\ncode = 4\nname = \"Other\"\n";
        let s = ClassScheme::parse(text).unwrap();
        assert_eq!(s.class(3).unwrap().rgb(), Some([0x40, 0xa0, 0x50]));
        assert_eq!(s.class(4).unwrap().rgb(), None);
        assert_eq!(ClassScheme::parse(&s.to_toml()).unwrap(), {
            let mut t = s.clone();
            t.format = Some(CLASS_FILE_FORMAT.into());
            t.version = Some(1);
            t
        });
        assert!(ClassScheme::parse(&text.replace("#40a050", "green")).is_err());
    }

    /// Survey codes (2026-12-12): read, checked, matched by pattern (the
    /// first entry), written as version 2; a scheme without them stays
    /// version 1.
    #[test]
    fn survey_codes_are_read_checked_and_written() {
        let base = "id = \"x\"\nname = \"X\"\n[[class]]\ncode = 2\nname = \"Ground\"\nroles = [\"ground\"]\n[[class]]\ncode = 6\nname = \"Building\"\nroles = [\"building\"]\n";
        let text = format!(
            "{base}[[survey_code]]\ncode = \"BLD*\"\nclass = 6\nheight = 8.5\n[[survey_code]]\ncode = \"*\"\nclass = 2\n"
        );
        let s = ClassScheme::parse(&text).unwrap();
        assert_eq!(s.survey_code("bld-roof").unwrap().class, 6);
        assert_eq!(s.survey_code("bld-roof").unwrap().height, 8.5);
        assert_eq!(s.survey_code("GND").unwrap().class, 2);
        assert!(s.survey_code("  ").is_none());
        assert!(s.has_role(6, "building") && !s.has_role(6, "ground"));
        let written = s.to_toml();
        assert!(written.contains("version = 2"), "{written}");
        assert_eq!(
            ClassScheme::parse(&written).unwrap().survey_codes,
            s.survey_codes
        );
        // Without survey codes: version 1 as before.
        assert!(
            ClassScheme::parse(base)
                .unwrap()
                .to_toml()
                .contains("version = 1")
        );
        // A class not in the scheme, a height out of range, no code.
        for bad in [
            "[[survey_code]]\ncode = \"W\"\nclass = 14\n",
            "[[survey_code]]\ncode = \"W\"\nclass = 6\nheight = -1.0\n",
            "[[survey_code]]\ncode = \" \"\nclass = 6\n",
        ] {
            assert!(
                ClassScheme::parse(&format!("{base}{bad}")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn asprs_scheme_has_ground_and_wires() {
        let s = ClassScheme::asprs();
        assert_eq!(s.codes_with_role("ground"), vec![2, 9, 11]);
        assert_eq!(s.codes_with_role("conductor"), vec![14]);
        assert_eq!(s.class(6).unwrap().name, "Building");
        assert!(s.roles().contains("vegetation"));
    }

    #[test]
    fn any_scheme_and_roles() {
        let s = ClassScheme::parse(
            "id = \"x\"\nname = \"X\"\n[[class]]\ncode = 72\nname = \"Leiter\"\nroles = [\"conductor\", \"own_line\"]\n[[class]]\ncode = 1\nname = \"Boden\"\nroles = [\"ground\"]\n",
        )
        .unwrap();
        assert_eq!(s.codes_with_role("own_line"), vec![72]);
        assert_eq!(s.codes_with_role("ground"), vec![1]);
        assert!(s.codes_with_role("water").is_empty());
        assert!(ClassScheme::parse("id = \"x\"\nname = \"X\"\n[[class]]\ncode = 1\nname = \"a\"\n[[class]]\ncode = 1\nname = \"b\"\n").is_err());
        assert!(ClassScheme::parse("id = \"x\"\nname = \"X\"\n[[class]]\ncode = 1\nname = \"a\"\nroles = [\"Ground\"]\n").is_err());
    }
}
