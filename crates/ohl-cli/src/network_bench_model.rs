// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl network bench-model`: what the plan for one country-wide model
//! (ROADMAP O17, phase C1, 2026-12-09) measures that no other bench does,
//! on one model (the synthetic country imported as one):
//!
//! 1. As the network's writer (no server running): the model opened, its
//!    circuits stored as a row (the synthetic country gives them only by
//!    the names on its sections, as files of before circuits were
//!    objects; a section's wind factor set and back before, as the line
//!    came); with
//!    `--log-edits N`, a log made longer by N edits (a section's first
//!    span given a local wind factor of 1.1 and back through the store,
//!    each a log entry); the
//!    history read before and after (every log entry of the model, as a
//!    history window reads it today).
//! 2. The server in this process (the idle solve off): its start; the
//!    model read again as after a command not kept (the authority held
//!    meanwhile) and the plugins it names worked out; a circuit's
//!    description changed and back (a settings row: the whole way), a
//!    structure moved and back, and a section's wind factor set and back
//!    (an edit that moves nothing), each answered to a client, with the
//!    time the authority held for each.
//!
//! Edits the network (log entries; the circuit and the structures as they
//! were at the end). Every wait is bounded.

use std::time::{Duration, Instant};

use ohl_server::client::{Joined, NetJoin, join_network};
use ohl_server::{ClientMsg, Op, ServerMsg};
use ohl_session::store::Store;
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use serde_json::{Value, json};

use crate::network_bench::{pump, summary};

/// What to measure.
pub struct ModelBench {
    pub database: String,
    pub user: String,
    /// The model (default: the network's with the most structures).
    pub line: Option<String>,
    /// Each measure's repetitions.
    pub rounds: usize,
    /// Edits added to the log before the history is read again.
    pub log_edits: usize,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// Every log entry of model `code` read (`rounds` times): seconds each and
/// the entries.
fn history(net: &Network, code: &str, rounds: usize) -> Result<(Vec<f64>, usize), String> {
    let store = net.store(code).map_err(err)?;
    let mut s = Vec::new();
    let mut n = 0;
    for _ in 0..rounds.max(1) {
        let t = Instant::now();
        n = store.entries().map_err(err)?.len();
        s.push(t.elapsed().as_secs_f64());
    }
    Ok((s, n))
}

/// Sends `command` on `code`'s main line as `id`; the answer's time, ms.
fn request(j: &mut Joined, id: u64, code: &str, command: Command) -> Result<f64, String> {
    let t = Instant::now();
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: code.to_owned(),
            op: Op::Do { command },
            line: "main".into(),
        })
        .map_err(err)?;
    let got = pump(
        j,
        Duration::from_secs(600),
        |m| matches!(m, ServerMsg::Response { id: i, .. } if *i == id),
    )?;
    match got.last() {
        Some(ServerMsg::Response { result: Err(e), .. }) => Err(format!("refused: {e}")),
        _ => Ok(ms(t)),
    }
}

/// Edit `k` of a series: a section's first span given a wind factor of 1.1
/// (even `k`) and back to 1 (odd), the sections taken in turn.
fn wind(sections: &[String], k: usize) -> Command {
    Command::SetWindFactor {
        section: sections[(k / 2 * 31) % sections.len()].clone(),
        spans: [0, 0],
        factor: if k.is_multiple_of(2) { 1.1 } else { 1.0 },
    }
}

/// The authority's time for the last command applied, ms.
fn last_applied(server: &ohl_server::server::Server) -> Result<f64, String> {
    let stats: Value =
        serde_json::from_str(&server.probe(ohl_server::network::Probe::Stats)?).map_err(err)?;
    stats["applied_ms"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(Value::as_f64)
        .ok_or_else(|| "no command applied".to_owned())
}

pub fn bench(b: &ModelBench) -> Result<Value, String> {
    let rounds = b.rounds.max(1);
    let net = Network::connect_writer(&b.database).map_err(err)?;
    let code = match &b.line {
        Some(l) => l.clone(),
        None => net
            .lines()
            .map_err(err)?
            .into_iter()
            .next()
            .map(|l| l.id)
            .ok_or("the network has no model")?,
    };
    // The network admin (the first, when the network has none).
    {
        use ohl_store_pg::rights::RightsCommand as R;
        if net.rights().map_err(err)?.network_admins().is_empty() {
            net.rights_command(
                &b.user,
                &R::Bootstrap {
                    user: b.user.clone(),
                },
            )
            .map_err(err)?;
        }
    }
    eprintln!("bench-model: model {code} opened");
    let t = Instant::now();
    let mut s = Session::open_on(Box::new(net.store(&code).map_err(err)?), &code).map_err(err)?;
    let open_s = t.elapsed().as_secs_f64();
    let objects = s.object_keys().count();
    let structures: Vec<(String, [f64; 3])> = s
        .line()
        .structures
        .iter()
        .map(|x| (x.id.clone(), x.position))
        .collect();
    let sections: Vec<String> = s.line().sections.iter().map(|x| x.id.clone()).collect();
    if structures.is_empty() || sections.is_empty() {
        return Err(format!("model {code} has no structure or section"));
    }
    // The circuits as the line has them (a file of before circuits were
    // objects, as the synthetic country's: one per name on the sections,
    // not yet a row).
    let circuits = serde_json::to_value(&s.line().circuits).map_err(err)?;
    if circuits.as_array().is_none_or(|a| a.is_empty()) {
        return Err(format!("model {code} has no circuit"));
    }
    // A section's wind factor set and back on the line as it came (its
    // circuits only by the names on its sections, when it had no row):
    // in place since 2026-12-10 (C1's question 2).
    let mut names_only_ms = Vec::new();
    for k in 0..2 * rounds {
        let t = Instant::now();
        s.apply(&b.user, wind(&sections, k)).map_err(err)?;
        names_only_ms.push(ms(t));
    }
    // The circuits stored as a row first, as a file of today holds them
    // (the row `{"circuits": […]}`; before 2026-12-10 the bench put the
    // bare list, a row never read: C1's question 2).
    s.apply(
        &b.user,
        Command::Put {
            kind: Kind::Meta,
            id: "circuits".into(),
            value: json!({ "circuits": circuits }),
            ord: None,
        },
    )
    .map_err(err)?;
    let (history_before, entries_before) = history(&net, &code, rounds)?;
    // A longer log: a section's first span given a wind factor and back,
    // each an entry (an edit that moves nothing: what it costs is the log's).
    let mut edit_ms = Vec::new();
    if b.log_edits > 0 {
        eprintln!("bench-model: {} edits logged", b.log_edits);
    }
    for k in 0..b.log_edits {
        let t = Instant::now();
        s.apply(&b.user, wind(&sections, k)).map_err(err)?;
        edit_ms.push(ms(t));
    }
    drop(s);
    let (history_after, entries_after) = history(&net, &code, rounds)?;
    drop(net);

    eprintln!("bench-model: the server started");
    let t = Instant::now();
    let server = crate::network_offline_run::host(&b.database)?;
    let start_s = t.elapsed().as_secs_f64();
    let (mut reload_s, mut plugins_s) = (Vec::new(), Vec::new());
    for _ in 0..rounds {
        let r: Value =
            serde_json::from_str(&server.probe(ohl_server::network::Probe::Reload(code.clone()))?)
                .map_err(err)?;
        reload_s.push(r["reload_s"].as_f64().unwrap_or(f64::NAN));
        plugins_s.push(r["plugins_s"].as_f64().unwrap_or(f64::NAN));
    }
    let mut j = join_network(
        &server.invitation_for(&b.user),
        &b.user,
        &NetJoin::default(),
        &mut |_| {},
    )?;
    pump(&mut j, Duration::from_secs(120), |m| {
        matches!(m, ServerMsg::Network(_))
    })?;
    eprintln!("bench-model: a circuit changed and a structure moved");
    let mut changed = circuits.clone();
    let first = &mut changed[0];
    let was = first
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    first["description"] = json!(format!("{was} (bench)"));
    let mut id = 0u64;
    let (mut circuit_ms, mut circuit_held_ms) = (Vec::new(), Vec::new());
    let (mut move_ms, mut move_held_ms) = (Vec::new(), Vec::new());
    for k in 0..2 * rounds {
        let value = json!({
            "circuits": if k.is_multiple_of(2) { &changed } else { &circuits }
        });
        id += 1;
        circuit_ms.push(request(
            &mut j,
            id,
            &code,
            Command::Put {
                kind: Kind::Meta,
                id: "circuits".into(),
                value,
                ord: None,
            },
        )?);
        circuit_held_ms.push(last_applied(&server)?);
    }
    for k in 0..2 * rounds.max(10) {
        let (sid, p) = &structures[(k / 2 * 37 + 5) % structures.len()];
        let dx = if k.is_multiple_of(2) { 1.0 } else { 0.0 };
        id += 1;
        move_ms.push(request(
            &mut j,
            id,
            &code,
            Command::MoveStructure {
                id: sid.clone(),
                position: [p[0] + dx, p[1], p[2]],
            },
        )?);
        move_held_ms.push(last_applied(&server)?);
    }
    let (mut wind_ms, mut wind_held_ms) = (Vec::new(), Vec::new());
    for k in 0..2 * rounds.max(10) {
        id += 1;
        wind_ms.push(request(&mut j, id, &code, wind(&sections, k))?);
        wind_held_ms.push(last_applied(&server)?);
    }
    drop(j);
    server.stop();
    let secs = |v: &[f64]| summary(&v.iter().map(|x| x * 1e3).collect::<Vec<_>>());
    Ok(json!({
        "model": code,
        "objects": objects,
        "structures": structures.len(),
        "open_s": (open_s * 1000.0).round() / 1000.0,
        "wind_factor_before_the_row_ms": summary(&names_only_ms),
        "history_ms": {
            "entries_before": entries_before,
            "before": secs(&history_before),
            "log_edits": b.log_edits,
            "edit_ms": summary(&edit_ms),
            "entries_after": entries_after,
            "after": secs(&history_after),
        },
        "server_start_s": (start_s * 1000.0).round() / 1000.0,
        "reload_ms": secs(&reload_s),
        "named_plugins_ms": secs(&plugins_s),
        "circuit_change_answered_ms": summary(&circuit_ms),
        "circuit_change_held_ms": summary(&circuit_held_ms),
        "move_answered_ms": summary(&move_ms),
        "move_held_ms": summary(&move_held_ms),
        "wind_factor_answered_ms": summary(&wind_ms),
        "wind_factor_held_ms": summary(&wind_held_ms),
    }))
}
