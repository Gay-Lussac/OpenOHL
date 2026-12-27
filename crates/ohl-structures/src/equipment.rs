// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Equipment fixed to a structure — a switch, an antenna, a platform, a
//! cable end — for the loads it puts on it (`[[equipment]]`, 2026-12-27,
//! built, in active development, not approved yet; ROADMAP O21):
//!
//! ```toml
//! [[equipment]]
//! label = "S1"                  # a name for the messages (optional)
//! joint = "J12"                 # the joint it is fixed to (a lattice)
//! at = ["1.2 m", "0 m", "9 m"]  # its middle, local axes as the points
//! weight = "1.5 kN"             # with its brackets and bolts
//! drag = 2.0                    # times the two areas (left out: they hold it)
//! wind_area_across = "0.6 m²"   # for a wind across the line
//! wind_area_along = "0.9 m²"    # for a wind along the line
//! size = ["0.5 m", "0.8 m", "1.2 m"] # a box: right, ahead, up
//! length = "6 m"                # an open frame, for ice: of all its bars together
//! outline = "200 mm"            # an open frame, for ice: the perimeter of one bar
//! plan_area = "0.4 m²"          # for snow: its area seen from above
//! ```
//!
//! On a pole `at` says where it is; on a lattice `joint`, and `at` where its
//! middle is not in the joint (its lever). Every other value may be missing:
//! what a case then leaves out is said as not on the safe side. The loads are
//! made in `ohl_loads::equipment`; the equipment itself and its fixing are not
//! checked.

use ohl_core::units::{Area, Force, Length};
use serde::Deserialize;

use crate::StructureType;

/// The structure file version of `[[equipment]]`: an older program would
/// leave the equipment out without saying so, so it refuses the file by its
/// version.
pub const EQUIPMENT_VERSION: u32 = 44;

/// The longest length read, m.
const LONGEST: f64 = 200.0;

/// One piece of equipment.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equipment {
    /// Its name in messages.
    #[serde(default)]
    pub label: Option<String>,
    /// The joint it is fixed to.
    #[serde(default)]
    pub joint: Option<String>,
    /// Its middle, where its loads act (local axes; none: in its joint).
    #[serde(default)]
    pub at: Option<[Length; 3]>,
    /// Its weight, with its brackets.
    #[serde(default)]
    pub weight: Option<Force>,
    /// The drag factor on its areas (none: they hold it).
    #[serde(default)]
    pub drag: Option<f64>,
    /// Its area for a wind across the line.
    #[serde(default)]
    pub wind_area_across: Option<Area>,
    /// Its area for a wind along the line.
    #[serde(default)]
    pub wind_area_along: Option<Area>,
    /// The box it is, or that holds it: right of the line, ahead, up.
    #[serde(default)]
    pub size: Option<[Length; 3]>,
    /// The length of all the bars of an open frame together (ice).
    #[serde(default)]
    pub length: Option<Length>,
    /// The perimeter of one of these bars (ice).
    #[serde(default)]
    pub outline: Option<Length>,
    /// Its area seen from above (snow; none: its box's).
    #[serde(default)]
    pub plan_area: Option<Area>,
}

impl Equipment {
    /// Its name in messages; `k`: its place in the list, from 0.
    pub fn name(&self, k: usize) -> String {
        match self.label.as_deref().map(str::trim) {
            Some(l) if !l.is_empty() => l.to_owned(),
            _ => format!("equipment {}", k + 1),
        }
    }

    /// Its box, m: right of the line, ahead, up.
    pub fn box_size(&self) -> Option<[f64; 3]> {
        self.size.map(|s| s.map(|v| v.si()))
    }

    /// Drag factor × area for a wind across and along the line, m²: the area
    /// given; without it that of its box, where a drag factor is given (the
    /// bare area of a box has none in it). None: not known.
    pub fn drag_areas(&self) -> [Option<f64>; 2] {
        let of = |given: Option<Area>, side: fn([f64; 3]) -> f64| match given {
            Some(a) => Some(a.si() * self.drag.unwrap_or(1.0)),
            None => Some(side(self.box_size()?) * self.drag?),
        };
        [
            of(self.wind_area_across, |[_, y, z]| y * z),
            of(self.wind_area_along, |[x, _, z]| x * z),
        ]
    }

    /// Its area seen from above, m²: that given, else its box's.
    pub fn plan(&self) -> Option<f64> {
        (self.plan_area.map(|a| a.si())).or_else(|| self.box_size().map(|[x, y, _]| x * y))
    }

    fn check(&self, foot: f64) -> Result<(), String> {
        if self.joint.as_deref().is_some_and(|j| j.trim().is_empty()) {
            return Err("joint: the id of a joint".into());
        }
        if self.joint.is_none() && self.at.is_none() {
            return Err("give the joint it is fixed to, or its place (at)".into());
        }
        if let Some(at) = self.at.map(|p| p.map(|v| v.si()))
            && (!at.iter().all(|v| v.is_finite()) || at[2] < foot)
        {
            return Err("at: a place above the ground".into());
        }
        let not_negative = [
            self.weight.map(|v| v.si()),
            self.wind_area_across.map(|v| v.si()),
            self.wind_area_along.map(|v| v.si()),
            self.plan_area.map(|v| v.si()),
        ];
        if (not_negative.into_iter().flatten()).any(|v| !(v.is_finite() && v >= 0.0)) {
            return Err("weight and areas 0 or more".into());
        }
        if self.drag.is_some_and(|c| !(c.is_finite() && c > 0.0)) {
            return Err("drag above 0".into());
        }
        let lengths = [self.length, self.outline]
            .into_iter()
            .flatten()
            .chain(self.size.into_iter().flatten());
        for v in lengths {
            if !(v.si() > 0.0 && v.si() <= LONGEST) {
                return Err(format!(
                    "size, length and outline above 0, up to {LONGEST} m"
                ));
            }
        }
        Ok(())
    }
}

impl StructureType {
    /// The equipment as read: each piece in itself possible. (A joint the
    /// structure does not have is said by every result: a body built again
    /// can lose one, and the file must still open.)
    pub(crate) fn check_equipment(&self) -> Result<(), String> {
        for (k, e) in self.equipment.iter().enumerate() {
            e.check(self.foot_level())
                .map_err(|why| format!("equipment {}: {why}", e.name(k)))?;
        }
        Ok(())
    }

    /// Where the middle of `e` is, m (local axes): its place, else that of
    /// its joint. None: its joint is not one of the type's own (a separate
    /// model's, or none at all).
    pub fn equipment_place(&self, e: &Equipment) -> Option<[f64; 3]> {
        (e.at.map(|p| p.map(|v| v.si()))).or_else(|| self.joint_place(e.joint.as_deref()?))
    }

    /// The place of the type's own joint `id`, m (local axes).
    pub fn joint_place(&self, id: &str) -> Option<[f64; 3]> {
        (self.nodes.iter())
            .find(|n| n.id == id)
            .map(|n| n.point.map(|v| v.si()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::LibraryItem;
    use crate::structures::STRUCTURE_FILE_VERSION;

    const HEAD: &str = "format = \"ohl-structure\"\nversion = 44\nid = \"T\"\nname = \"t\"\n\
                        kind = \"lattice\"\n[[node]]\nid = \"J\"\n\
                        point = [\"1 m\", \"0 m\", \"10 m\"]\n[[equipment]]\n";

    fn read(piece: &str) -> Result<StructureType, String> {
        StructureType::parse(Path::new("t.ohls"), &format!("{HEAD}{piece}")).map_err(|e| e.message)
    }

    #[test]
    fn a_piece_is_read_with_what_it_leaves_out() {
        const { assert!(EQUIPMENT_VERSION <= STRUCTURE_FILE_VERSION) };
        let t = read(
            "label = \"S1\"\njoint = \"J\"\nat = [\"1.5 m\", \"0 m\", \"10 m\"]\n\
             weight = \"2 kN\"\ndrag = 2.0\nwind_area_across = \"0.5 m²\"\n\
             size = [\"0.5 m\", \"0.8 m\", \"1 m\"]\n",
        )
        .unwrap();
        let e = &t.equipment[0];
        assert_eq!(e.name(0), "S1");
        assert_eq!(t.equipment_place(e), Some([1.5, 0.0, 10.0]));
        // The area given; along the line the box's 0.5 m × 1 m.
        let near = |a: Option<f64>, b: f64| assert!((a.unwrap() - b).abs() < 1e-12, "{a:?} {b}");
        near(e.drag_areas()[0], 1.0);
        near(e.drag_areas()[1], 1.0);
        near(e.plan(), 0.4);

        // An area alone holds its factor; a box alone gives no wind area: the
        // factor is not known.
        let t = read("joint = \"J\"\nwind_area_across = \"0.5 m²\"\n").unwrap();
        let e = &t.equipment[0];
        assert_eq!(e.name(0), "equipment 1");
        assert_eq!(e.drag_areas(), [Some(0.5), None]);
        assert_eq!(t.equipment_place(e), Some([1.0, 0.0, 10.0]));
        let t = read("joint = \"J\"\nsize = [\"0.5 m\", \"0.8 m\", \"1 m\"]\n").unwrap();
        assert_eq!(t.equipment[0].drag_areas(), [None, None]);
        // A joint that is not there: read, for the results to say.
        let t = read("joint = \"K\"\n").unwrap();
        assert_eq!(t.equipment_place(&t.equipment[0]), None);
    }

    #[test]
    fn what_cannot_be_is_refused() {
        for bad in [
            "weight = \"2 kN\"\n",
            "joint = \" \"\n",
            "joint = \"J\"\nweight = \"-1 kN\"\n",
            "joint = \"J\"\nwind_area_along = \"-1 m²\"\n",
            "joint = \"J\"\ndrag = 0.0\n",
            "joint = \"J\"\noutline = \"0 mm\"\n",
            "joint = \"J\"\nsize = [\"1 m\", \"0 m\", \"1 m\"]\n",
            "at = [\"0 m\", \"0 m\", \"-1 m\"]\n",
            "joint = \"J\"\nwind_area = \"1 m²\"\n",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
