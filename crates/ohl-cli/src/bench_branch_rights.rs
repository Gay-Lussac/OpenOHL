// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project bench-branch-rights`: R4 of the versions per route (O17)
//! measured on a project file (a synthetic country). A branch over the
//! largest route made by USER (an admin of the project), a designer
//! `bench-maker` making a second one, a designer `bench-member` given a
//! grant on it by its maker; then timed, one structure moved per command:
//! the command of the maker (their own rights, as before R4), of the
//! member (their grants on the branch: the command's objects' routes read
//! from a trial taken back), and the network's one function asked on a
//! branch by a member (its giver's rights as the cap) against the same
//! asked on main. Edits the project (users, branches, grants).

use std::path::Path;
use std::time::Instant;

use ohl_session::collab::Grant;
use ohl_session::rights::{
    Assignment, BranchRef, NoModels, Permission, Placement, RightsData, Scope, Subject, Target,
};
use ohl_session::versions::MAIN;
use ohl_session::{Command, Kind, Role, Session};
use serde_json::{Value, json};

use crate::network_bench::summary;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn shift(s: &mut Session, user: &str, id: &str, dx: f64) -> Result<f64, String> {
    let p = s.line().structure(id).ok_or("no structure")?.position;
    let t = Instant::now();
    s.apply(
        user,
        Command::MoveStructure {
            id: id.to_owned(),
            position: [p[0] + dx, p[1], p[2]],
        },
    )
    .map_err(err)?;
    Ok(ms(t))
}

/// Runs the measure. The JSON result.
pub(crate) fn run(project: &Path, user: &str, rounds: usize) -> Result<Value, String> {
    let mut s = Session::open(project).map_err(err)?;
    s.select_line(MAIN).map_err(err)?;
    if !s.status().map_err(err)?.changes.is_empty() || s.head_revision().map_err(err)?.is_none() {
        s.commit(user, "bench-branch-rights: before").map_err(err)?;
    }
    let mut best: Option<(String, Vec<String>)> = None;
    for r in s
        .line()
        .routes
        .iter()
        .map(|r| r.id.clone())
        .collect::<Vec<_>>()
    {
        let ids: Vec<String> = s
            .route_detail(&r)
            .map_err(err)?
            .structures
            .iter()
            .map(|x| x.id.clone())
            .collect();
        if best.as_ref().is_none_or(|(_, b)| ids.len() > b.len()) {
            best = Some((r, ids));
        }
    }
    let (route, ids) = best.ok_or("no route")?;
    // Structures of that route alone (a shared tower reaches others).
    let own: Vec<String> = ids
        .iter()
        .filter(|id| {
            s.object_routes(&[(Kind::Structure, (*id).clone())])
                .first()
                .is_some_and(|r| r.len() == 1)
        })
        .take(rounds.max(1))
        .cloned()
        .collect();
    if own.is_empty() {
        return Err(format!("route {route} has no structure of its own"));
    }
    let (maker, member) = ("bench-maker", "bench-member");
    s.set_user(user, maker, Role::Designer).map_err(err)?;
    s.set_user(user, member, Role::Designer).map_err(err)?;
    let name = format!("bench-rights-{}", std::process::id());
    let on = [route.clone()].into();
    s.create_route_branch(maker, &name, &on, MAIN, "bench")
        .map_err(err)?;
    s.grant(
        maker,
        &Grant {
            subject: member.into(),
            branch: Some(name.clone()),
            ..Grant::default()
        },
    )
    .map_err(err)?;
    s.select_line(&name).map_err(err)?;
    // One command each first (indexes made).
    shift(&mut s, maker, &own[0], 0.01)?;
    shift(&mut s, member, &own[0], 0.01)?;
    let (mut maker_ms, mut member_ms) = (Vec::new(), Vec::new());
    for k in 0..rounds {
        let id = &own[k % own.len()];
        maker_ms.push(shift(&mut s, maker, id, 0.01)?);
        member_ms.push(shift(&mut s, member, id, -0.01)?);
    }
    s.commit(maker, "bench-branch-rights").map_err(err)?;
    s.select_line(MAIN).map_err(err)?;
    // The network's one function: a member's grant on a branch (capped by
    // the maker's rights) against the maker's grant asked on main.
    let mut d = RightsData::shipped();
    for u in [maker, member] {
        d.users.insert(u.into(), true);
    }
    let scope = Scope {
        line: Some("L".into()),
        route: Some(route.clone()),
        ..Scope::default()
    };
    let assign = |id, who: &str, scope: Scope, by: &str| Assignment {
        id,
        subject: Subject::User(who.into()),
        role: Some("designer".into()),
        deny: false,
        scope,
        by: by.into(),
        note: String::new(),
    };
    d.assignments.push(assign(1, maker, scope.clone(), "admin"));
    d.assignments.push(assign(
        2,
        member,
        Scope {
            branch: Some(name.clone()),
            ..scope
        },
        maker,
    ));
    let t = Instant::now();
    let rm = d.compile(maker, &NoModels);
    let maker_compile = ms(t);
    let t = Instant::now();
    let rb = d.compile(member, &NoModels);
    let member_compile = ms(t);
    let routes = vec![route.clone()];
    let b = BranchRef {
        line: "L",
        name: &name,
        maker,
        routes: &routes,
    };
    let n = 100_000;
    let (mut main_ns, mut branch_ns) = (Vec::new(), Vec::new());
    for _ in 0..rounds.max(1) {
        let t = Instant::now();
        let mut yes = 0;
        for k in 0..n {
            let id = &ids[k % ids.len()];
            let at = Placement {
                bounds: None,
                routes: &routes,
            };
            let o = Target::object("L", Kind::Structure, id, at);
            yes += usize::from(rm.allows(Permission::Edit, &o));
        }
        main_ns.push(t.elapsed().as_secs_f64() * 1e9 / n as f64);
        assert_eq!(yes, n);
        let t = Instant::now();
        let mut yes = 0;
        for k in 0..n {
            let id = &ids[k % ids.len()];
            let at = Placement {
                bounds: None,
                routes: &routes,
            };
            let o = Target::object("L", Kind::Structure, id, at);
            let on = Target::OnBranch {
                branch: b,
                target: &o,
            };
            yes += usize::from(rb.allows(Permission::Edit, &on));
        }
        branch_ns.push(t.elapsed().as_secs_f64() * 1e9 / n as f64);
        assert_eq!(yes, n);
    }
    Ok(json!({
        "route": route,
        "structures_on_route": ids.len(),
        "objects": s.line().structures.len(),
        "maker_command_ms": summary(&maker_ms),
        "member_command_ms": summary(&member_ms),
        "network_allows_main_ns": summary(&main_ns),
        "network_allows_on_branch_ns": summary(&branch_ns),
        "network_compile_maker_ms": maker_compile,
        "network_compile_member_ms": member_compile,
    }))
}
