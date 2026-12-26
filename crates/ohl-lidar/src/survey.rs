// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Survey points by their feature codes (O28, decided 2026-12-08: the same
//! classes and roles as the LiDAR points, one rule set for both).
//!
//! A class scheme's `[[survey_code]]` entries
//! ([`crate::classes::SurveyCode`]) give a code its class and the height
//! of the object standing on the surveyed point. [`split`] sorts a survey
//! file's points:
//!
//! - **no code**, or a code **no entry maps**: ground, as before (the
//!   codes not mapped are counted and said, [`SurveySplit::notes`]);
//! - a class with the **ground role**: stays in the terrain surface, and
//!   is a target of the point rules of its class too, at its object
//!   height above the point (a road surface with a vehicle's height);
//! - **any other class**: leaves the terrain surface (no bump in the
//!   ground where a crossing wire or a roof was surveyed) and is a target
//!   of the point rules of its class only, at its object height above
//!   the point. A target whose class no rule checks is said as unchecked
//!   by the check ([`unchecked_note`], NOT ON THE SAFE SIDE), as is a
//!   coded ground point that neither its class nor the ground is checked
//!   for ([`unchecked_notes`]).
//!
//! A point at a height no ground has ([`ohl_terrain::is_height`]: −9999 and
//! the like) is no target; of the ground it makes a hole. Both are counted
//! and said ([`SurveySplit::notes`]).
//!
//! Cost: one pattern match per point and entry — negligible beside the
//! triangulation.

use std::collections::BTreeMap;
use std::sync::Arc;

use ohl_terrain::SurveyPoint;

use crate::ClassScheme;

/// A survey point that is a target of the point rules.
#[derive(Debug, Clone, PartialEq)]
pub struct SurveyTarget {
    /// The target: the surveyed point raised by its code's object height,
    /// m.
    pub xyz: [f64; 3],
    /// Its class (of the scheme).
    pub class: u8,
    /// Its feature code as surveyed (shared by the points of one code).
    pub code: Arc<str>,
    /// The object height added, m.
    pub height: f64,
    /// Whether it left the terrain surface (its class has no ground role).
    pub left_ground: bool,
}

impl SurveyTarget {
    /// Whether it is an object, not the ground itself: it left the
    /// terrain surface or stands above its point (what the profile and
    /// the plan draw with a symbol; a coded ground point is the ground).
    pub fn is_object(&self) -> bool {
        self.left_ground || self.height > 0.0
    }
}

/// A survey file's points sorted by their codes ([`split`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurveySplit {
    /// The points of the terrain surface, in file order (breaklines kept
    /// between the points left).
    pub ground: Vec<SurveyPoint>,
    /// The points that are targets of the point rules.
    pub targets: Vec<SurveyTarget>,
    /// Codes with no class mapped, with their points: kept as ground.
    pub unmapped: Vec<(String, usize)>,
    /// Points at no height ([`ohl_terrain::is_height`]), and those of them
    /// that would be targets of the point rules.
    pub no_height: (usize, usize),
}

impl SurveySplit {
    /// How many points left the terrain surface.
    pub fn left(&self) -> usize {
        self.targets.iter().filter(|t| t.left_ground).count()
    }

    /// What the codes did, in words (none when no point has a code).
    pub fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.no_height.0 > 0 {
            let targets = match self.no_height.1 {
                0 => String::new(),
                n => format!(
                    " {n} of them have a code of the point rules' classes: no rule checks the \
                     wires against them, and a wire can be too near to what stands there."
                ),
            };
            notes.push(format!(
                "NOT ON THE SAFE SIDE: {}: there is no ground around them, and what lies over \
                 the hole is not checked.{targets} Safe: a survey with their heights",
                ohl_terrain::no_height_words(self.no_height.0)
            ));
        }
        if !self.targets.is_empty() {
            let mut by_class: BTreeMap<u8, usize> = BTreeMap::new();
            for t in self.targets.iter().filter(|t| t.is_object()) {
                *by_class.entry(t.class).or_default() += 1;
            }
            let classes: Vec<String> = by_class
                .iter()
                .map(|(c, n)| format!("class {c}: {n}"))
                .collect();
            let objects: usize = by_class.values().sum();
            let ground = self.targets.len() - objects;
            notes.push(format!(
                "survey codes: {objects} object point(s) are targets of the point rules of their \
                 class{}, {} of them left the terrain surface; {ground} coded ground point(s) \
                 stay ground (targets of the rules of their ground class too)",
                if classes.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", classes.join(", "))
                },
                self.left()
            ));
        }
        if !self.unmapped.is_empty() {
            let n: usize = self.unmapped.iter().map(|(_, n)| n).sum();
            notes.push(format!(
                "survey codes with no class in the class scheme, kept as ground (as before): {} \
                 point(s) — {}",
                n,
                list(&self.unmapped)
            ));
        }
        notes
    }
}

/// `CODE (n), …`, the first 12, then how many more.
fn list(codes: &[(String, usize)]) -> String {
    let mut parts: Vec<String> = codes
        .iter()
        .take(12)
        .map(|(c, n)| format!("{c} ({n})"))
        .collect();
    if codes.len() > 12 {
        parts.push(format!("and {} more", codes.len() - 12));
    }
    parts.join(", ")
}

/// Sorts `points` by their codes with `scheme`'s survey codes; classes
/// with `ground_role` stay in the terrain surface. Without survey codes
/// every point is ground, as before.
pub fn split(points: &[SurveyPoint], scheme: &ClassScheme, ground_role: &str) -> SurveySplit {
    split_owned(points.to_vec(), scheme, ground_role)
}

/// [`split`] taking the points: those that stay ground are kept in their
/// buffer, not copied (a survey file of a million points: some 70 MB
/// less at the peak). Each
/// distinct code is matched against the entries once.
pub fn split_owned(
    points: Vec<SurveyPoint>,
    scheme: &ClassScheme,
    ground_role: &str,
) -> SurveySplit {
    let mut out = SurveySplit::default();
    let mut unmapped: BTreeMap<String, usize> = BTreeMap::new();
    // Per distinct code: its entry's class, height and whether it stays
    // ground (none: not mapped).
    #[allow(clippy::type_complexity)]
    let mut taken: std::collections::HashMap<String, (Arc<str>, Option<(u8, f64, bool)>)> =
        std::collections::HashMap::new();
    // In place: the points that stay ground are kept in the same buffer.
    let mut points = points;
    out.no_height.0 = points
        .iter()
        .filter(|p| !ohl_terrain::is_height(p.z))
        .count();
    points.retain(|p| {
        let code = p.code.trim();
        let (shared, entry) = match taken.get(code) {
            Some((c, e)) => (c.clone(), *e),
            None => {
                let e = scheme
                    .survey_code(code)
                    .map(|sc| (sc.class, sc.height, scheme.has_role(sc.class, ground_role)));
                let c: Arc<str> = Arc::from(code);
                taken.insert(code.to_owned(), (c.clone(), e));
                (c, e)
            }
        };
        let Some((class, height, ground)) = entry else {
            if !code.is_empty() {
                *unmapped.entry(code.to_owned()).or_default() += 1;
            }
            return true;
        };
        if !ohl_terrain::is_height(p.z) {
            out.no_height.1 += 1;
            return ground;
        }
        out.targets.push(SurveyTarget {
            xyz: [p.x, p.y, p.z + height],
            class,
            code: shared,
            height,
            left_ground: !ground,
        });
        ground
    });
    out.ground = points;
    out.unmapped = unmapped.into_iter().collect();
    out
}

/// The note of the survey targets that left the terrain surface and that
/// no point rule of the check takes (`checked`: the classes the check's
/// point rules take): NOT ON THE SAFE SIDE, with what is left out, why it
/// can be unsafe and what makes it safe; none when every one is checked.
pub fn unchecked_note(targets: &[SurveyTarget], checked: &[u8]) -> Option<String> {
    let (n, codes) = by_code(
        targets
            .iter()
            .filter(|t| t.left_ground && !checked.contains(&t.class)),
    )?;
    Some(format!(
        "NOT ON THE SAFE SIDE: {n} coded survey point(s) left the terrain surface and no point \
         rule applying in this check takes their class — {} — so nothing checks the wires against them \
         (they are not ground either): a wire can come closer to these objects than any rule \
         allows without a finding. Safe when a point rule takes their classes (or roles), or \
         when the codes are mapped to a ground class",
        list(&codes)
    ))
}

/// Every coded survey point no rule of the check checks the wires against,
/// in notes: [`unchecked_note`], and those that stay ground whose class no
/// point rule takes (`checked`), where it matters (2026-12-25): the object
/// standing on the point (a vehicle's height on a road) is checked by no
/// rule, and without a ground rule (`ground`: one applies) the point itself
/// is not either.
pub fn unchecked_notes(targets: &[SurveyTarget], checked: &[u8], ground: bool) -> Vec<String> {
    let stay =
        by_code(targets.iter().filter(|t| {
            !t.left_ground && !checked.contains(&t.class) && (!ground || t.height > 0.0)
        }))
        .map(|(n, codes)| {
            let (what, safe) = if ground {
                (
                    "so the wires are checked against the ground there, not against the object \
                 standing on it (the height of its code, such as a vehicle's on a road)",
                    "",
                )
            } else {
                (
                    "nor does a ground rule apply, so nothing checks the wires against them",
                    ", and a ground rule applies in a weather case checked",
                )
            };
            format!(
                "NOT ON THE SAFE SIDE: {n} coded survey point(s) that stay ground: no point rule \
             applying in this check takes their class — {} — {what}: a wire can come closer than \
             any rule allows without a finding. Safe when a point rule takes their classes (or \
             roles){safe}",
                list(&codes)
            )
        });
    unchecked_note(targets, checked)
        .into_iter()
        .chain(stay)
        .collect()
}

/// How many `targets`, and each code with its class and its points; none:
/// no target.
fn by_code<'a>(
    targets: impl Iterator<Item = &'a SurveyTarget>,
) -> Option<(usize, Vec<(String, usize)>)> {
    let mut left: BTreeMap<(u8, &str), usize> = BTreeMap::new();
    for t in targets {
        *left.entry((t.class, &*t.code)).or_default() += 1;
    }
    (!left.is_empty()).then(|| {
        (
            left.values().sum(),
            left.into_iter()
                .map(|((c, code), n)| (format!("{code} → class {c}"), n))
                .collect(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheme() -> ClassScheme {
        ClassScheme::parse(
            "id = \"x\"\nname = \"X\"\n\
             [[class]]\ncode = 2\nname = \"Ground\"\nroles = [\"ground\"]\n\
             [[class]]\ncode = 11\nname = \"Road surface\"\nroles = [\"road\", \"ground\"]\n\
             [[class]]\ncode = 64\nname = \"Crossed line\"\nroles = [\"other_line_conductor\"]\n\
             [[survey_code]]\ncode = \"ROAD*\"\nclass = 11\nheight = 4.5\n\
             [[survey_code]]\ncode = \"XW\"\nclass = 64\n",
        )
        .unwrap()
    }

    fn p(x: f64, z: f64, code: &str, line: &str) -> SurveyPoint {
        SurveyPoint {
            x,
            y: 0.0,
            z,
            code: code.into(),
            line: line.into(),
        }
    }

    /// The example's scheme reads, and sorts the example survey: the road
    /// points stay ground and are targets 4.5 m up, no code is left
    /// unmapped, the ground keeps every point.
    #[test]
    fn a_coded_point_at_no_height_is_no_target_and_said() {
        let points = [
            p(0.0, 400.0, "", ""),
            p(1.0, -9999.0, "", ""),
            p(2.0, -9999.0, "XW", ""),
            p(3.0, 410.0, "XW", ""),
        ];
        let s = split(&points, &scheme(), "ground");
        assert_eq!((s.targets.len(), s.no_height), (1, (2, 1)));
        let notes = s.notes();
        assert!(
            notes[0].starts_with("NOT ON THE SAFE SIDE: 2 points at a height no ground has"),
            "{notes:?}"
        );
    }

    #[test]
    fn the_example_scheme_sorts_the_example_survey() {
        let scheme = ClassScheme::parse(include_str!(
            "../../../examples/synthetic-line/survey-codes.ohlc"
        ))
        .unwrap();
        let points = ohl_terrain::read_points(include_str!(
            "../../../examples/synthetic-line/synthetic-survey.csv"
        ))
        .unwrap();
        let s = split(&points, &scheme, "ground");
        assert_eq!(s.ground.len(), points.len());
        assert!(s.unmapped.is_empty(), "{:?}", s.unmapped);
        let roads: Vec<&SurveyTarget> = s.targets.iter().filter(|t| t.class == 11).collect();
        assert_eq!(roads.len(), 80);
        assert!(roads.iter().all(|t| t.height == 4.5 && !t.left_ground));
        assert_eq!(s.left(), 0);
    }

    /// A road point (a ground class) stays in the ground and is a target
    /// at its vehicle height; a crossing wire point leaves the ground; an
    /// unknown code is ground and said; no code: ground, not said.
    #[test]
    fn codes_split_ground_and_targets() {
        let points = [
            p(0.0, 500.0, "", ""),
            p(10.0, 500.2, "road-l", "r1"),
            p(20.0, 512.0, "XW", ""),
            p(30.0, 500.4, "TREE", ""),
            p(40.0, 500.5, "tree", ""),
        ];
        let s = split(&points, &scheme(), "ground");
        assert_eq!(
            s.ground.iter().map(|g| g.x).collect::<Vec<_>>(),
            [0.0, 10.0, 30.0, 40.0]
        );
        assert_eq!(s.targets.len(), 2);
        assert_eq!(s.targets[0].class, 11);
        assert!((s.targets[0].xyz[2] - 504.7).abs() < 1e-9);
        assert!(!s.targets[0].left_ground);
        assert_eq!(s.targets[1].class, 64);
        assert_eq!(s.targets[1].xyz, [20.0, 0.0, 512.0]);
        assert!(s.targets[1].left_ground);
        assert_eq!(s.left(), 1);
        // Codes are kept as written (two codes).
        assert_eq!(s.unmapped, [("TREE".into(), 1), ("tree".into(), 1)]);
        let notes = s.notes().join("\n");
        assert!(notes.contains("2 object point(s) are targets"), "{notes}");
        assert!(
            notes.contains("kept as ground (as before): 2 point(s)"),
            "{notes}"
        );
        // The crossing wire is unchecked when no rule takes class 64.
        let n = unchecked_note(&s.targets, &[11]).unwrap();
        assert!(n.starts_with("NOT ON THE SAFE SIDE") && n.contains("XW → class 64 (1)"));
        assert!(unchecked_note(&s.targets, &[11, 64]).is_none());
        // The road point stays ground: the vehicle on it is not checked by
        // a ground rule, nothing is without one.
        let of = |checked: &[u8], ground| unchecked_notes(&s.targets, checked, ground);
        assert!(of(&[11, 64], false).is_empty());
        let road = of(&[64], true);
        assert_eq!(road.len(), 1, "{road:?}");
        assert!(road[0].contains("road-l → class 11 (1)") && road[0].contains("a vehicle's"));
        let none = of(&[], false);
        assert_eq!(none.len(), 2, "{none:?}");
        assert!(none[0].contains("XW → class 64 (1)"));
        assert!(none[1].contains("nor does a ground rule apply"));
        assert!(none.iter().all(|n| n.starts_with("NOT ON THE SAFE SIDE")));
        // The ground no longer bumps at the crossing wire: built from the
        // ground points, its height there is the ground's (between 500
        // and 500.4), not the wire's 512 as with every point.
        let mut grid: Vec<SurveyPoint> = Vec::new();
        for i in 0..5 {
            for y in [-10.0, 10.0] {
                let mut q = p(10.0 * f64::from(i), 500.0, "", "");
                q.y = y;
                grid.push(q);
            }
        }
        grid.extend(points.iter().cloned());
        let s = split(&grid, &scheme(), "ground");
        let with = |pts: &[SurveyPoint]| {
            ohl_terrain::Terrain::from_points(pts, None)
                .unwrap()
                .height(20.0, 0.0)
                .unwrap()
        };
        assert!((with(&grid) - 512.0).abs() < 1e-9);
        assert!(with(&s.ground) < 500.5, "{}", with(&s.ground));
        // A scheme without survey codes: every point ground, as before.
        let plain = split(&points, &ClassScheme::asprs(), "ground");
        assert_eq!(plain.ground.len(), points.len());
        assert!(plain.targets.is_empty());
    }
}
