// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project bench-route-merge`: R2 of the versions per route (O17)
//! measured on a project file (a synthetic country): a branch over N
//! routes made from main, C structures moved on it (spread over its
//! routes) and committed, main moved on meanwhile elsewhere, then the
//! branch merged into the routes' mains all at once — the merge's plan and
//! the whole merge (plan, working state, revision and route revisions)
//! timed. Edits the project (branches made and merged).

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use ohl_session::versions::{Choices, MAIN};
use ohl_session::{Command, Session};
use serde_json::{Value, json};

use crate::network_bench::summary;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Every structure of `ids` moved by `dx` (one command).
fn move_all(s: &mut Session, user: &str, ids: &[String], dx: f64) -> Result<(), String> {
    let commands: Vec<Command> = ids
        .iter()
        .filter_map(|id| {
            let p = s.line().structure(id)?.position;
            Some(Command::MoveStructure {
                id: id.clone(),
                position: [p[0] + dx, p[1], p[2]],
            })
        })
        .collect();
    s.apply(user, Command::Batch { commands }).map_err(err)?;
    Ok(())
}

/// Runs the measure: `changes` structures over `routes` routes, `rounds`
/// times. The JSON result.
pub(crate) fn run(
    project: &Path,
    user: &str,
    changes: usize,
    routes: usize,
    rounds: usize,
    flat: bool,
) -> Result<Value, String> {
    let t = Instant::now();
    let mut s = Session::open(project).map_err(err)?;
    let open_ms = ms(t);
    // Split trees as a network's models keep them (a project file's are
    // flat: `--flat`).
    s.set_split_trees(!flat);
    s.select_line(MAIN).map_err(err)?;
    let t = Instant::now();
    if !s.status().map_err(err)?.changes.is_empty() || s.head_revision().map_err(err)?.is_none() {
        s.commit(user, "bench-route-merge: before").map_err(err)?;
    }
    let first_ms = ms(t);
    // The routes with the most structures, and the structures on each.
    let all: Vec<String> = s.line().routes.iter().map(|r| r.id.clone()).collect();
    let mut picked: Vec<(String, Vec<String>)> = Vec::new();
    for r in all {
        let ids: Vec<String> = s
            .route_detail(&r)
            .map_err(err)?
            .structures
            .iter()
            .map(|x| x.id.clone())
            .collect();
        picked.push((r, ids));
    }
    picked.sort_by_key(|(_, ids)| std::cmp::Reverse(ids.len()));
    if picked.len() < routes + 1 {
        return Err(format!("{routes} routes and one more needed"));
    }
    let on: BTreeSet<String> = picked[..routes].iter().map(|(r, _)| r.clone()).collect();
    let per = changes.div_ceil(routes);
    let mut moved: Vec<String> = Vec::new();
    for (_, ids) in &picked[..routes] {
        moved.extend(
            ids.iter()
                .filter(|id| !moved.contains(*id))
                .take(per)
                .cloned()
                .collect::<Vec<_>>(),
        );
    }
    moved.truncate(changes);
    let elsewhere: Vec<String> = picked[routes].1.iter().take(10).cloned().collect();
    let (mut plan_ms, mut merge_ms, mut commit_ms, mut make_ms) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut keys = Vec::new();
    for k in 0..rounds {
        let name = format!("bench-merge-{}-{k}", std::process::id());
        let dx = if k % 2 == 0 { 0.01 } else { -0.01 };
        let t = Instant::now();
        s.create_route_branch(user, &name, &on, MAIN, "bench")
            .map_err(err)?;
        make_ms.push(ms(t));
        s.select_line(&name).map_err(err)?;
        move_all(&mut s, user, &moved, dx)?;
        let t = Instant::now();
        s.commit(user, "bench: the branch's work").map_err(err)?;
        commit_ms.push(ms(t));
        s.select_line(MAIN).map_err(err)?;
        move_all(&mut s, user, &elsewhere, dx)?;
        s.commit(user, "bench: main moved on elsewhere")
            .map_err(err)?;
        let t = Instant::now();
        let plan = s
            .route_merge_plan(&name, None, &Choices::new())
            .map_err(err)?;
        plan_ms.push(ms(t));
        keys.push(plan.keys.len() as f64);
        let t = Instant::now();
        s.merge_route_branch(user, &name, None, None, &Choices::new())
            .map_err(err)?;
        merge_ms.push(ms(t));
    }
    Ok(json!({
        "trees": if flat { "flat" } else { "split" },
        "objects": s.object_keys().count(),
        "routes": on,
        "structures_moved": moved.len(),
        "open_ms": open_ms,
        "first_commit_ms": first_ms,
        "branch_made_ms": summary(&make_ms),
        "branch_commit_ms": summary(&commit_ms),
        "merge_plan_ms": summary(&plan_ms),
        "merge_ms": summary(&merge_ms),
        "keys_merged": summary(&keys),
    }))
}
