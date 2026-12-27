// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The undersides of the ground's layers as what can be dragged in the
//! Section ([`crate::handles`]): of a ground with one depth for each layer the
//! line itself, with boreholes the depth in each borehole in the cut, between
//! which the line is straight. The end of a borehole is none: that is how far
//! somebody looked, not where a layer ends.

use ohl_foundation_model::ground::{GroundProfile, Plane};

use crate::forms::to_confirm;
use crate::lie::Lie;
use crate::measures::{DOWN, Grows, Mark, Measure, Under};
use crate::picked::Picked;

/// Layers thinner than that are not there, m.
const NONE: f64 = 1e-6;

/// Where a value of the table `way` comes from: a test, a report, records.
fn is_sure(p: &Picked<GroundProfile>, way: &str) -> bool {
    let of = |way: &str| p.value(way).and_then(toml::Value::as_str);
    let own = (!way.is_empty()).then(|| of(&format!("{way}.origin")));
    let origin = own.flatten().or_else(|| of("origin"));
    origin.is_some_and(|o| !o.trim().is_empty() && !to_confirm(o))
}

fn underside(way: String, name: String, at: [f64; 3], value: f64, mark: Option<Mark>) -> Measure {
    Measure {
        way,
        name: name.into(),
        under: Under::All,
        at,
        out: DOWN,
        grows: Grows::By(1.0),
        value,
        mark,
    }
}

/// The undersides of `p`, which reads as `g` and lies as `lie`: taken hold of
/// at the place `at` in plan, those of the boreholes that are `in_cut` at the
/// borehole.
pub(crate) fn undersides(
    p: &Picked<GroundProfile>,
    g: &GroundProfile,
    lie: &Lie,
    at: [f64; 2],
    in_cut: impl Fn([f64; 2]) -> bool,
) -> Vec<Measure> {
    let mut out = Vec::new();
    if g.boreholes.is_empty() {
        let mark = is_sure(p, "").then_some(Mark::Comment);
        let mut above = lie.surface(at);
        for (k, l) in g.layers.iter().enumerate() {
            let z = lie.height_of(Plane::Underside(k), at);
            let (Some(to), Some(z)) = (l.to, z) else {
                continue;
            };
            // (Where the layer ends before, there is nothing to take hold of.)
            if z < above - NONE {
                above = z;
                out.push(underside(
                    format!("layer.{k}.to"),
                    format!("{} down to", l.name),
                    [at[0], at[1], z],
                    to.si(),
                    mark.clone(),
                ));
            }
        }
    }
    for (k, (place, b)) in lie.boreholes().enumerate() {
        if !in_cut(place) {
            continue;
        }
        let way = format!("borehole.{k}");
        let mark = is_sure(p, &way).then(|| Mark::Origin(format!("{way}.origin")));
        let found = b.layers.iter().enumerate();
        for (j, f) in found.take(b.layers.len().saturating_sub(1)) {
            let to = f.to.si();
            out.push(underside(
                format!("{way}.layer.{j}.to"),
                format!("{} down to, borehole {}", f.name, b.name),
                [place[0], place[1], lie.surface(place) - to],
                to,
                mark.clone(),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms;
    use crate::handles::write;
    use crate::picked::Kept;

    const LAYERS: &str = "id = \"g\"\norigin = \"report\"\nsource = \"r\"\nslope = \"0 deg\"\n\
         [[layer]]\nname = \"Loam\"\nto = \"1.5 m\"  # as told\n[[layer]]\nname = \"Clay\"\nto = \
         3\n[[layer]]\nname = \"Gravel\"\n";
    const HOLES: &str = "id = \"g\"\norigin = \"report\"\nsource = \"r\"\n[[layer]]\nname = \
         \"Loam\"\n[[layer]]\nname = \"Gravel\"\n[[borehole]]\nname = \"A\"\nat = [0.0, 0.0]\nlayer \
         = [{ name = \"Loam\", to = \"1.5 m\" }, { name = \"Gravel\", to = \"6 m\" }]\n\
         [[borehole]]\nname = \"B\"\nat = [9.0, 0.0]\norigin = \"assumed\"\nlayer = [{ name = \
         \"Loam\", to = \"2 m\" }, { name = \"Gravel\", to = \"6 m\" }]\n";

    fn of(p: &Picked<GroundProfile>) -> Vec<Measure> {
        let g = p.shown().unwrap();
        let lie = Lie::new(Some(g), None, &[[0.0; 3]], 0);
        undersides(p, g, &lie, [0.0; 2], |at| at[0] < 5.0)
    }

    fn put(p: &mut Picked<GroundProfile>, m: &Measure, to: &str) -> Result<(), String> {
        write(p, m, to.into(), m.mark.as_ref(), "drag", &[])
    }

    /// Every one leads to a depth of the file; the last layer has none.
    #[test]
    fn each_is_a_depth_of_the_file() {
        let mut p = Picked::new(LAYERS.to_owned());
        let all = of(&p);
        let names: Vec<&str> = all.iter().map(|m| &*m.name).collect();
        assert_eq!(names, ["Loam down to", "Clay down to"]);
        assert!(all.iter().all(|m| (m.at[2] + m.value).abs() < 1e-9));
        assert!((all.iter()).all(|m| forms::field(GroundProfile::FORM, &m.way).is_some()));
        put(&mut p, &all[0], "1.75 m").unwrap();
        let text = p.doc.plain();
        let line = "to = \"1.75 m\"  # as told; dragged in the Section, to be confirmed\n";
        assert!(text.contains(line), "{text}");
        // (Said once, however often it is dragged.)
        p.doc.end();
        put(&mut p, &all[0], "1.8 m").unwrap();
        assert_eq!(p.doc.plain().matches("to be confirmed").count(), 1);
        assert!(put(&mut p, &all[0], "3.2 m").is_err(), "below the clay");
    }

    /// With boreholes: at each in the cut, not its end; dragged, the borehole's
    /// values are no longer the report's.
    #[test]
    fn a_boreholes_depth_is_to_be_confirmed() {
        let mut p = Picked::new(HOLES.to_owned());
        assert!(p.read.is_ok(), "{:?}", p.read);
        let all = of(&p);
        let ways: Vec<&str> = all.iter().map(|m| m.way.as_str()).collect();
        assert_eq!(ways, ["borehole.0.layer.0.to"]);
        assert_eq!(all[0].name, "Loam down to, borehole A");
        assert!(forms::field(GroundProfile::FORM, ways[0]).is_some());
        put(&mut p, &all[0], "1.75 m").unwrap();
        let g = p.read.as_ref().unwrap();
        assert!(g.boreholes[0].origin.unwrap().to_confirm());
        assert!((g.boreholes[0].layers[0].to.si() - 1.75).abs() < 1e-9);
        // One that is assumed already needs no mark.
        let there = p.shown().unwrap();
        let lie = Lie::new(Some(there), None, &[[0.0; 3]], 0);
        let all = undersides(&p, there, &lie, [0.0; 2], |_| true);
        assert!(all.len() == 2 && all.iter().all(|m| m.mark.is_none()));
    }
}
