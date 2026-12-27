// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where the network's lines run in plan: what the corridor of a terrain
//! background is laid around (roadmap O50). Read only, from the main
//! branches, without opening the models.

use std::collections::HashMap;

use crate::{NetError, Network, lock};

/// A model in plan.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanLines {
    /// Its alignments as polylines (x, y).
    pub alignments: Vec<Vec<[f64; 2]>>,
    /// Its structures' places, in the line's order.
    pub structures: Vec<[f64; 2]>,
    /// The spans of its sections, from place to place (each section's own:
    /// one for every phase).
    pub spans: Vec<([f64; 2], [f64; 2])>,
}

impl Network {
    /// The alignments, structures and spans of every model's main branch,
    /// by model.
    pub fn plan_lines(&self) -> Result<Vec<PlanLines>, NetError> {
        let shared = self.shared();
        let mut c = lock(&shared);
        let mut rows = |kind: &str| -> Result<Vec<(String, String)>, NetError> {
            Ok(c.client
                .query(
                    "SELECT line_id, json FROM object
                     WHERE branch = 'main' AND gone = 0 AND kind = $1 ORDER BY line_id, ord",
                    &[&kind],
                )?
                .into_iter()
                .map(|r| (r.get(0), r.get(1)))
                .collect())
        };
        fn read<T: serde::de::DeserializeOwned>(line: &str, json: &str) -> Result<T, NetError> {
            serde_json::from_str(json)
                .map_err(|e| NetError::Refused(format!("line {line}: an object is not read: {e}")))
        }
        let mut out: std::collections::BTreeMap<String, PlanLines> = Default::default();
        let mut points: HashMap<(String, String), [f64; 2]> = HashMap::new();
        for (line, json) in rows("alignment_point")? {
            let p: ohl_line::AlignmentPoint = read(&line, &json)?;
            points.insert((line, p.id), [p.position[0], p.position[1]]);
        }
        for (line, json) in rows("alignment")? {
            let a: ohl_line::Alignment = read(&line, &json)?;
            let at = |id: &String| points.get(&(line.clone(), id.clone())).copied();
            let places: Vec<[f64; 2]> = a.points.iter().filter_map(at).collect();
            if !places.is_empty() {
                out.entry(line).or_default().alignments.push(places);
            }
        }
        let mut towers: HashMap<(String, String), [f64; 2]> = HashMap::new();
        for (line, json) in rows("structure")? {
            let s: ohl_line::Structure = read(&line, &json)?;
            let at = [s.position[0], s.position[1]];
            out.entry(line.clone()).or_default().structures.push(at);
            towers.insert((line, s.id), at);
        }
        for (line, json) in rows("section")? {
            let s: ohl_line::Section = read(&line, &json)?;
            let at = |p: &ohl_line::SectionPoint| {
                towers.get(&(line.clone(), p.structure.clone())).copied()
            };
            let spans = s.points.windows(2).filter_map(|w| {
                let (a, b) = (at(&w[0])?, at(&w[1])?);
                (a != b).then_some((a, b))
            });
            let spans: Vec<_> = spans.collect();
            out.entry(line).or_default().spans.extend(spans);
        }
        Ok(out.into_values().collect())
    }
}
