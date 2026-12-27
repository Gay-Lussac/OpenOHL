// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where the network's lines run in plan: what the corridor of a terrain
//! background is laid around (roadmap O50). Read only, from the main
//! branches, without opening the models.

use std::collections::HashMap;

use crate::{NetError, Network, lock};

impl Network {
    /// The alignments of every model's main branch as polylines (x, y). A
    /// model without alignments gives each of its structures as a place of
    /// its own.
    pub fn plan_lines(&self) -> Result<Vec<Vec<[f64; 2]>>, NetError> {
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
        let mut at: HashMap<(String, String), [f64; 2]> = HashMap::new();
        for (line, json) in rows("alignment_point")? {
            let p: ohl_line::AlignmentPoint = read(&line, &json)?;
            at.insert((line, p.id), [p.position[0], p.position[1]]);
        }
        let mut out = Vec::new();
        let mut drawn = std::collections::HashSet::new();
        for (line, json) in rows("alignment")? {
            let a: ohl_line::Alignment = read(&line, &json)?;
            let points: Vec<[f64; 2]> = a
                .points
                .iter()
                .filter_map(|id| at.get(&(line.clone(), id.clone())).copied())
                .collect();
            if !points.is_empty() {
                out.push(points);
                drawn.insert(line);
            }
        }
        for (line, json) in rows("structure")? {
            if !drawn.contains(&line) {
                let s: ohl_line::Structure = read(&line, &json)?;
                out.push(vec![[s.position[0], s.position[1]]]);
            }
        }
        Ok(out)
    }
}
