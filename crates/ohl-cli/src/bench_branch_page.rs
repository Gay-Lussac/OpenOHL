// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project bench-branch-page`: R3 of the versions per route (O17)
//! measured on a project file (a synthetic country): a branch over N
//! routes with C structures moved on it, committed, beside a second open
//! branch moving some of the same structures; then timed — the page *What
//! this branch changes* made whole, read again with nothing changed, read
//! again after one command (the update), the overlap index after one
//! command, the page with the work not committed, and the routes read
//! live. With `--replace N`, N of the structures are also replaced in
//! place on both branches (the replacements found by place, the objects
//! added under one id compared by place). Edits the project (branches
//! made).

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use ohl_session::versions::MAIN;
use ohl_session::{Command, Kind, Session};
use serde_json::{Value, json};

use crate::bench_util::{err, move_all, ms};
use crate::network_bench::summary;

/// Runs the measure. The JSON result.
pub(crate) fn run(
    project: &Path,
    user: &str,
    changes: usize,
    routes: usize,
    rounds: usize,
    flat: bool,
    replace: usize,
) -> Result<Value, String> {
    let mut s = Session::open(project).map_err(err)?;
    s.set_split_trees(!flat);
    s.select_line(MAIN).map_err(err)?;
    if !s.status().map_err(err)?.changes.is_empty() || s.head_revision().map_err(err)?.is_none() {
        s.commit(user, "bench-branch-page: before").map_err(err)?;
    }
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
    let tag = std::process::id();
    let (name, other) = (
        format!("bench-page-{tag}"),
        format!("bench-page-other-{tag}"),
    );
    // The second branch: a tenth of the same structures moved.
    s.create_route_branch(user, &other, &on, MAIN, "bench")
        .map_err(err)?;
    s.select_line(&other).map_err(err)?;
    let some: Vec<String> = moved.iter().step_by(10).cloned().collect();
    move_all(&mut s, user, &some, 0.02)?;
    // One by one, those the branch may replace (one whose sections or
    // jumpers lie on another route is refused and left).
    let mut replaced: Vec<String> = Vec::new();
    for id in &some {
        if replaced.len() == replace {
            break;
        }
        if replace_in_place(&mut s, user, id).is_ok() {
            replaced.push(id.clone());
        }
    }
    s.commit(user, "bench: the other branch").map_err(err)?;
    s.select_line(MAIN).map_err(err)?;
    s.create_route_branch(user, &name, &on, MAIN, "bench")
        .map_err(err)?;
    s.select_line(&name).map_err(err)?;
    move_all(&mut s, user, &moved, 0.01)?;
    for id in &replaced {
        replace_in_place(&mut s, user, id)?;
    }
    // Not committed yet: the page with the work not committed.
    let mut uncommitted_ms = Vec::new();
    for _ in 0..rounds {
        s.forget_branch_pages();
        let t = Instant::now();
        s.branch_page(&name).map_err(err)?;
        uncommitted_ms.push(ms(t));
    }
    s.commit(user, "bench: the branch's work").map_err(err)?;
    let (mut whole_ms, mut kept_ms, mut update_ms, mut command_ms, mut overlap_ms) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut page = s.branch_page(&name).map_err(err)?;
    let moved: Vec<String> = moved
        .into_iter()
        .filter(|id| !replaced.contains(id))
        .collect();
    for k in 0..rounds {
        // This branch's page made whole (the other branch's kept, as it
        // is between commands).
        s.forget_branch_page(&name);
        let t = Instant::now();
        page = s.branch_page(&name).map_err(err)?;
        whole_ms.push(ms(t));
        let t = Instant::now();
        s.branch_page(&name).map_err(err)?;
        kept_ms.push(ms(t));
        s.indexed_overlaps(&name).map_err(err)?;
        // One command, then the page and the overlap index brought up to
        // date (each read again on its own).
        let id = &moved[k % moved.len()];
        let t = Instant::now();
        move_all(&mut s, user, std::slice::from_ref(id), 0.001)?;
        command_ms.push(ms(t));
        let t = Instant::now();
        let n = s.branch_page_refresh(&name).map_err(err)?;
        update_ms.push(ms(t));
        if n.is_none() {
            return Err("the page was made whole after one command".into());
        }
        move_all(&mut s, user, std::slice::from_ref(id), -0.001)?;
        let t = Instant::now();
        s.indexed_overlaps(&name).map_err(err)?;
        overlap_ms.push(ms(t));
    }
    // Commands in a row, each on another structure, the page brought up
    // to date after each (as while working: the base trees' nodes read
    // before kept).
    let mut row_ms = Vec::new();
    for id in moved.iter().take(40) {
        move_all(&mut s, user, std::slice::from_ref(id), 0.001)?;
        let t = Instant::now();
        let n = s.branch_page_refresh(&name).map_err(err)?;
        row_ms.push(ms(t));
        if n.is_none() {
            return Err("the page was made whole after one command".into());
        }
    }
    // Main moves on elsewhere; the branch is worked on again: the routes
    // read live.
    s.select_line(MAIN).map_err(err)?;
    move_all(&mut s, user, &elsewhere, 0.01)?;
    s.commit(user, "bench: main moved on elsewhere")
        .map_err(err)?;
    let t = Instant::now();
    let live = s.refresh_route_branch(user, &name).map_err(err)?;
    let live_ms = ms(t);
    let t = Instant::now();
    let checks = s.branch_checks(&name).map_err(err)?;
    let checks_ms = ms(t);
    Ok(json!({
        "trees": if flat { "flat" } else { "split" },
        "objects": s.object_keys().count(),
        "routes": on,
        "structures_moved": moved.len(),
        "structures_replaced": replaced.len(),
        "page_replacements": page.replaced.len(),
        "page_objects": page.objects.len(),
        "page_sections": page.sections.len(),
        "page_structures_loaded": page.structures.len(),
        "overlapping_branches": page.overlaps.len(),
        "page_made_whole_ms": summary(&whole_ms),
        "page_kept_read_ms": summary(&kept_ms),
        "page_uncommitted_made_whole_ms": summary(&uncommitted_ms),
        "one_command_ms": summary(&command_ms),
        "update_after_one_command_ms": summary(&update_ms),
        "update_commands_in_a_row_ms": summary(&row_ms),
        "overlap_index_after_one_command_ms": summary(&overlap_ms),
        "routes_read_live": live.live,
        "objects_read_live": live.objects,
        "read_live_ms": live_ms,
        "checks": checks.len(),
        "checks_ms": checks_ms,
    }))
}

/// Replaces structure `id` where it stands, in one command: a copy named
/// `ID-r` at the same place, the sections naming it strung on the copy,
/// the old one deleted (refused when any of them is not the user's to
/// change).
fn replace_in_place(s: &mut Session, user: &str, id: &str) -> Result<(), String> {
    let Some(t) = s.line().structure(id) else {
        return Ok(());
    };
    let new = format!("{id}-r");
    let mut t = t.clone();
    t.id = new.clone();
    let mut commands = vec![Command::Put {
        kind: Kind::Structure,
        id: new.clone(),
        value: serde_json::to_value(&t).map_err(err)?,
        ord: None,
    }];
    for x in &s.line().sections {
        if !x.points.iter().any(|p| p.structure == id) {
            continue;
        }
        let mut x = x.clone();
        for p in x.points.iter_mut().filter(|p| p.structure == id) {
            p.structure = new.clone();
        }
        commands.push(Command::Put {
            kind: Kind::Section,
            id: x.id.clone(),
            value: serde_json::to_value(&x).map_err(err)?,
            ord: None,
        });
    }
    commands.push(Command::Delete {
        kind: Kind::Structure,
        id: id.to_owned(),
        confirm: true,
    });
    s.apply(user, Command::Batch { commands }).map_err(err)?;
    Ok(())
}
