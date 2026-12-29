// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The default values a jumper is solved with where it gives none of its own
//! (its stiffness factor and the angles it leaves its clamps at) and whose they
//! are, for Properties, the Jumpers table and the jumper window: those of the
//! route it hangs under where routes have parameters of their own (2026-12-29;
//! before, the line's were shown).

use std::collections::HashMap;

use ohl_line::Jumper;
use ohl_line::parameters::ParameterSets;

use crate::model::Model;

/// The parameter sets of the line's routes and which one each jumper hangs
/// under ([`ohl_loads::jumper_sets::drawn_under`]), by its id.
#[derive(Debug)]
pub struct JumperSets {
    sets: ParameterSets,
    of: HashMap<String, usize>,
}

/// [`JumperSets`] kept by the line's version. None: every jumper hangs under
/// the line's parameters.
pub type KeptJumperSets = crate::kept::Kept<u64, Option<std::sync::Arc<JumperSets>>>;

impl Model {
    /// The default values `jumper` is solved with, and whose they are ("the
    /// line's default", "route B's parameters"). One not in the line yet: as
    /// between its ends.
    pub fn jumper_defaults(&self, jumper: &Jumper) -> (ohl_line::Defaults, String) {
        let line = &self.line;
        let made = self.kept.jumper_sets.get(self.line_version, || {
            let sets = (line.has_route_parameters())
                .then(|| line.parameter_sets())
                .filter(|s| !s.is_trivial())?;
            let ids = line.jumpers.iter().map(|j| j.id.clone());
            let of = ids.zip(ohl_loads::jumper_sets::drawn_under(line, &sets));
            let of = of.collect();
            Some(std::sync::Arc::new(JumperSets { sets, of }))
        });
        let Some(made) = made else {
            return (line.defaults, "the line's default".into());
        };
        // (In its window with other ends than in the line: not kept.)
        let as_kept = (line.jumper_by_id(&jumper.id))
            .is_some_and(|j| j.from == jumper.from && j.to == jumper.to);
        let kept = made.of.get(&jumper.id).copied().filter(|_| as_kept);
        let set = kept.unwrap_or_else(|| {
            let section = line.jumper_section(jumper).map(|s| &s.id);
            let at = section.and_then(|id| line.sections.iter().position(|s| s.id == *id));
            if let Some(k) = at {
                return made.sets.governing(k);
            }
            let routes = self.routes_of();
            let ends = [&jumper.from, &jumper.to].into_iter();
            let on = ends.filter_map(|e| routes.structures.get(e.structure()?));
            let sets = &made.sets.sets;
            let set_of = |r: &String| sets.iter().position(|(_, of)| of.contains(r));
            on.flatten().filter_map(set_of).min().unwrap_or(0)
        });
        (made.sets.sets[set].0.defaults, made.sets.words(set))
    }
}

/// The angles `jumper` leaves its clamps at, and where each comes from.
pub fn exit_words(model: &Model, jumper: &Jumper) -> String {
    let (defaults, whose) = model.jumper_defaults(jumper);
    let of = |own: Option<f64>| match own {
        Some(a) => (a, "set on the jumper"),
        None => (defaults.jumper_exit_angle_deg, whose.as_str()),
    };
    let ((a, a_from), (b, b_from)) = (of(jumper.angle_from_deg), of(jumper.angle_to_deg));
    if a_from == b_from {
        format!("{a:.0}° / {b:.0}° below the conductor ({a_from})")
    } else {
        format!("{a:.0}° ({a_from}) / {b:.0}° ({b_from}) below the conductor")
    }
}

/// The bending stiffness of `jumper` on `wire` (its type as read), and where it
/// comes from.
pub fn stiffness_words(model: &Model, jumper: &Jumper, wire: &str) -> String {
    let c = match (jumper.bending_stiffness, model.library.get(wire)) {
        (Some(0.0), _) => return "0 (hinged ends)".into(),
        (Some(e), _) => return format!("{e:.1} N·m² (set on the jumper)"),
        (None, Some(c)) => c,
        (None, None) => return "—".into(),
    };
    let (defaults, whose) = model.jumper_defaults(jumper);
    let (factor, whose) = match jumper.stiffness_factor {
        Some(f) => (f, "set on the jumper"),
        None => (defaults.jumper_stiffness_factor, whose.as_str()),
    };
    format!(
        "{:.1} N·m² (estimated: {factor:.2}, {whose}, × the wire's solid-bar {:.0} N·m²{})",
        ohl_line::jumper::jumper_bending_stiffness(jumper, c, &defaults),
        c.bending_stiffness_max(),
        c.bending_stiffness_min().map_or(String::new(), |m| format!(
            ", not below its strands slipping, {m:.0} N·m²"
        ))
    )
}
