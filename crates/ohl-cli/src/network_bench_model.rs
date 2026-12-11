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
//!    time the authority held for each; a structure moved and a section's
//!    wind factor set whose commit is made to fail (C3's question 17,
//!    2026-12-10: put back from the session's journal of the unit, the
//!    time the authority held for it, then the model compared with the
//!    model read again).
//!
//!    Then Update library pins (C3's question 20, 2026-12-11): the
//!    network's wire file released and the model's pins moved to it, then
//!    releases changing no entry the model uses (in place) and releases
//!    changing its wire (at large), the time the plan and the carrying
//!    out held the authority for each, then the model compared with the
//!    model read again.
//!
//! 3. With `--routes` (C2, 2026-12-10): what routes in place of lines
//!    cost — a user given *designer* on every route of the model, one
//!    route-scoped assignment each (as the migration makes a line's), moving
//!    the same structures and setting the same wind factors (a section on
//!    several routes needs edit on each); then every route protected, the
//!    network admin (the route admin of every route) doing the same, and
//!    the designer's move refused; the protection taken off at the end.
//!
//! Edits the network (log entries; the circuit and the structures as they
//! were at the end; the wire library's file and releases, the model pinned
//! to the last; with `--routes`, a user `bench-routes` and its
//! assignments). Every wait is bounded.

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
    /// C2: route-scoped rights and protected routes measured too.
    pub routes: bool,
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
    request_op(j, id, code, Op::Do { command })
}

/// Sends `op` on `code`'s main line as `id`; the answer's time, ms.
fn request_op(j: &mut Joined, id: u64, code: &str, op: Op) -> Result<f64, String> {
    let t = Instant::now();
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: code.to_owned(),
            op,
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

/// The answer to `command` as `id`: refused or not, and its time, ms.
fn refusal(j: &mut Joined, id: u64, code: &str, command: Command) -> Result<(bool, f64), String> {
    match request(j, id, code, command) {
        Ok(t) => Ok((false, t)),
        Err(e) if e.starts_with("refused") => Ok((true, f64::NAN)),
        Err(e) => Err(e),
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
    let routes: Vec<String> = s.line().routes.iter().map(|x| x.id.clone()).collect();
    // Sections on several routes (C2: edited only with edit on each).
    let keys: Vec<(Kind, String)> = sections
        .iter()
        .map(|id| (Kind::Section, id.clone()))
        .collect();
    let on_several = s
        .object_routes(&keys)
        .iter()
        .filter(|r| r.len() > 1)
        .count();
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
    // C3's question 17: a command not kept (its commit made to fail), put
    // back from the session's journal; the model then compared once with
    // the model read again.
    eprintln!("bench-model: commands not kept");
    let mut not_kept = Vec::new();
    let mut put_back = Vec::new();
    for k in 0..2 * rounds {
        server.probe(ohl_server::network::Probe::FailNextCommit)?;
        let command = if k.is_multiple_of(2) {
            let (sid, p) = &structures[(k * 41 + 3) % structures.len()];
            Command::MoveStructure {
                id: sid.clone(),
                position: [p[0] + 2.0, p[1], p[2]],
            }
        } else {
            wind(&sections, k + 1)
        };
        id += 1;
        match request(&mut j, id, &code, command) {
            Err(e) if e.contains("not kept") => {}
            other => return Err(format!("a commit made to fail: {other:?}")),
        }
        let stats: Value =
            serde_json::from_str(&server.probe(ohl_server::network::Probe::Stats)?).map_err(err)?;
        not_kept.push(
            stats["not_kept_ms"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(Value::as_f64)
                .unwrap_or(f64::NAN),
        );
        put_back.push(
            stats["not_kept_put_back"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(Value::as_bool)
                .unwrap_or(false),
        );
    }
    let t = Instant::now();
    let compared = server
        .probe(ohl_server::network::Probe::Compare(code.clone()))
        .map(|_| "the same as read again".to_owned())
        .unwrap_or_else(|e| format!("DIFFERS: {e}"));
    let compare_s = t.elapsed().as_secs_f64();
    eprintln!("bench-model: library pins");
    let pins = library_pins(&server, &mut j, &mut id, b, &code, rounds)?;
    let route_rules = if b.routes {
        Some(route_rules(
            &server,
            &mut j,
            &mut id,
            b,
            &code,
            &routes,
            &structures,
            &sections,
            rounds,
        )?)
    } else {
        None
    };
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
        "not_kept_held_ms": summary(&not_kept),
        "not_kept_put_back": put_back,
        "not_kept_compared": compared,
        "not_kept_compare_s": (compare_s * 1000.0).round() / 1000.0,
        "library_pins": pins,
        "routes": routes.len(),
        "sections_on_several_routes": on_several,
        "route_rules": route_rules,
    }))
}

/// The shipped wire file (one wire, Drake, which the synthetic country's
/// sections take).
const CABLES: &str = include_str!("../../../libraries/cables/acsr-examples.ohlw");
const DRAKE: &str = "acsr-drake-26-7";

/// One Update library pins of the bench: the time it was answered, the
/// time its plan and its carrying out held the authority (ms), whether in
/// place (C3's question 20); none: nothing to update.
fn update_pins(
    server: &ohl_server::server::Server,
    j: &mut Joined,
    id: &mut u64,
    code: &str,
) -> Result<Option<[f64; 4]>, String> {
    *id += 1;
    let answered = match request_op(
        j,
        *id,
        code,
        Op::UpdateLibraryPins {
            kinds: vec!["cables".into()],
            release: None,
            route: None,
        },
    ) {
        Ok(t) => t,
        Err(e) if e.contains("nothing to update") => return Ok(None),
        Err(e) => return Err(e),
    };
    let stats: Value =
        serde_json::from_str(&server.probe(ohl_server::network::Probe::Stats)?).map_err(err)?;
    let last = |key: &str| stats[key].as_array().and_then(|a| a.last()).cloned();
    let plan = last("pins_plan_ms").and_then(|v| v.as_f64());
    let held = last("applied_ms").and_then(|v| v.as_f64());
    let in_place = last("pins_in_place").and_then(|v| v.as_bool());
    match (plan, held, in_place) {
        (Some(p), Some(h), Some(i)) => Ok(Some([answered, p, h, if i { 1.0 } else { 0.0 }])),
        _ => Err("Update library pins: no stats".into()),
    }
}

/// C3's question 20 (decided 2026-12-11): Update library pins on the
/// model, as its network admin. The network's wire file (the shipped one)
/// put and released and the model's pins moved to it (the first: the
/// model's files of before replaced, at large); then `rounds` releases
/// adding a wire nothing uses (in place) and `2 × rounds` changing the
/// wire the line takes (Drake's diameter and back: at large), each taken
/// by Update library pins; then the model compared with the model read
/// again. Edits the network's library (releases tagged `bm<time>-<n>`).
fn library_pins(
    server: &ohl_server::server::Server,
    j: &mut Joined,
    id: &mut u64,
    b: &ModelBench,
    code: &str,
    rounds: usize,
) -> Result<Value, String> {
    use ohl_store_pg::library::LibraryCommand as L;
    let net = Network::connect(&b.database).map_err(err)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let at = CABLES
        .find("[[cable]]")
        .ok_or("no wire in the shipped file")?;
    let entry = &CABLES[at..];
    // The file: Drake of `diameter`, `spares` wires more nothing uses.
    let file = |diameter: &str, spares: usize| {
        let mut out = format!("{}{}", &CABLES[..at], entry.replace("1.108 in", diameter));
        for k in 0..spares {
            out.push_str(&format!(
                "\n{}",
                entry.replace(DRAKE, &format!("bench-spare-{stamp}-{k}"))
            ));
        }
        out
    };
    let mut tag = 0;
    let mut release = |text: String| -> Result<(), String> {
        net.library_command(
            &b.user,
            &L::PutFile {
                kind: "cables".into(),
                file: "acsr-examples.ohlw".into(),
                text,
                emergency: true,
            },
        )
        .map_err(err)?;
        tag += 1;
        match net.library_command(
            &b.user,
            &L::Release {
                kind: "cables".into(),
                tag: format!("bm{stamp}-{tag}"),
                notes: "bench-model".into(),
            },
        ) {
            Ok(_) => Ok(()),
            Err(e) if e.to_string().contains("not changed") => Ok(()),
            Err(e) => Err(err(e)),
        }
    };
    let one = |x: Option<[f64; 4]>| match x {
        Some([answered, plan, held, in_place]) => json!({
            "answered_ms": answered,
            "plan_ms": plan,
            "held_ms": held,
            "in_place": in_place > 0.5,
        }),
        None => json!("nothing to update"),
    };
    release(file("1.108 in", 0))?;
    let first = update_pins(server, j, id, code)?;
    let mut series =
        |changes: &mut dyn FnMut(usize) -> String, n: usize| -> Result<[Vec<f64>; 4], String> {
            let mut out: [Vec<f64>; 4] = Default::default();
            for k in 0..n {
                release(changes(k))?;
                let x = update_pins(server, j, id, code)?.ok_or("nothing to update")?;
                for (v, x) in out.iter_mut().zip(x) {
                    v.push(x);
                }
            }
            Ok(out)
        };
    let in_place = series(&mut |k| file("1.108 in", k + 1), rounds)?;
    let at_large = series(
        &mut |k| file(if k % 2 == 0 { "1.109 in" } else { "1.108 in" }, rounds),
        2 * rounds,
    )?;
    let t = Instant::now();
    let compared = server
        .probe(ohl_server::network::Probe::Compare(code.to_owned()))
        .map(|_| "the same as read again".to_owned())
        .unwrap_or_else(|e| format!("DIFFERS: {e}"));
    let compare_s = t.elapsed().as_secs_f64();
    let part = |v: &[Vec<f64>; 4]| {
        json!({
            "answered_ms": summary(&v[0]),
            "plan_ms": summary(&v[1]),
            "held_ms": summary(&v[2]),
            "in_place": v[3].iter().map(|x| *x > 0.5).collect::<Vec<_>>(),
        })
    };
    Ok(json!({
        "first": one(first),
        "nothing_in_use_changed": part(&in_place),
        "the_line_wire_changed": part(&at_large),
        "compared": compared,
        "compare_s": (compare_s * 1000.0).round() / 1000.0,
    }))
}

/// C2: route-scoped rights and protected routes ([`ModelBench::routes`]).
#[allow(clippy::too_many_arguments)]
fn route_rules(
    server: &ohl_server::server::Server,
    admin: &mut Joined,
    id: &mut u64,
    b: &ModelBench,
    code: &str,
    routes: &[String],
    structures: &[(String, [f64; 3])],
    sections: &[String],
    rounds: usize,
) -> Result<Value, String> {
    use ohl_session::rights::{Scope, Subject};
    use ohl_store_pg::rights::RightsCommand as R;
    const WHO: &str = "bench-routes";
    let net = Network::connect(&b.database).map_err(err)?;
    let t = Instant::now();
    if !net.rights().map_err(err)?.users.contains_key(WHO) {
        net.rights_command(
            &b.user,
            &R::AddUser {
                name: WHO.into(),
                display: None,
            },
        )
        .map_err(err)?;
    }
    for r in routes {
        net.rights_command(
            &b.user,
            &R::Assign {
                subject: Subject::User(WHO.into()),
                role: Some("designer".into()),
                deny: false,
                scope: Scope {
                    route: Some(r.clone()),
                    ..Scope::default()
                },
                note: "bench-model --routes".into(),
            },
        )
        .map_err(err)?;
    }
    let assign_s = t.elapsed().as_secs_f64();
    eprintln!("bench-model: {} route-scoped assignments", routes.len());
    let mut j = join_network(
        &server.invitation_for(WHO),
        WHO,
        &NetJoin::default(),
        &mut |_| {},
    )?;
    pump(&mut j, Duration::from_secs(120), |m| {
        matches!(m, ServerMsg::Network(_))
    })?;
    let moves = |j: &mut Joined, id: &mut u64| -> Result<(Vec<f64>, Vec<f64>), String> {
        let (mut answered, mut held) = (Vec::new(), Vec::new());
        for k in 0..2 * rounds.max(10) {
            let (sid, p) = &structures[(k / 2 * 37 + 5) % structures.len()];
            let dx = if k.is_multiple_of(2) { 1.0 } else { 0.0 };
            *id += 1;
            answered.push(request(
                j,
                *id,
                code,
                Command::MoveStructure {
                    id: sid.clone(),
                    position: [p[0] + dx, p[1], p[2]],
                },
            )?);
            held.push(last_applied(server)?);
        }
        Ok((answered, held))
    };
    let winds = |j: &mut Joined, id: &mut u64| -> Result<(Vec<f64>, Vec<f64>), String> {
        let (mut answered, mut held) = (Vec::new(), Vec::new());
        for k in 0..2 * rounds.max(10) {
            *id += 1;
            answered.push(request(j, *id, code, wind(sections, k))?);
            held.push(last_applied(server)?);
        }
        Ok((answered, held))
    };
    let (designer_move, designer_move_held) = moves(&mut j, id)?;
    let (designer_wind, designer_wind_held) = winds(&mut j, id)?;
    eprintln!("bench-model: every route protected");
    let t = Instant::now();
    let protect = |on: bool| -> Result<(), String> {
        for r in routes {
            net.rights_command(
                &b.user,
                &R::SetRoute {
                    route: r.clone(),
                    owner_group: None,
                    built: None,
                    protected: Some(on),
                },
            )
            .map_err(err)?;
        }
        Ok(())
    };
    protect(true)?;
    let protect_s = t.elapsed().as_secs_f64();
    // The server takes the rights before its next job: a first command
    // not measured.
    *id += 1;
    request(admin, *id, code, wind(sections, 0))?;
    *id += 1;
    request(admin, *id, code, wind(sections, 1))?;
    let (admin_move, admin_move_held) = moves(admin, id)?;
    let (admin_wind, admin_wind_held) = winds(admin, id)?;
    let (sid, p) = &structures[5 % structures.len()];
    *id += 1;
    let (refused, _) = refusal(
        &mut j,
        *id,
        code,
        Command::MoveStructure {
            id: sid.clone(),
            position: [p[0] + 1.0, p[1], p[2]],
        },
    )?;
    protect(false)?;
    drop(j);
    Ok(json!({
        "assignments": routes.len(),
        "assign_s": (assign_s * 1000.0).round() / 1000.0,
        "protect_every_route_s": (protect_s * 1000.0).round() / 1000.0,
        "designer_move_answered_ms": summary(&designer_move),
        "designer_move_held_ms": summary(&designer_move_held),
        "designer_wind_factor_answered_ms": summary(&designer_wind),
        "designer_wind_factor_held_ms": summary(&designer_wind_held),
        "protected_admin_move_answered_ms": summary(&admin_move),
        "protected_admin_move_held_ms": summary(&admin_move_held),
        "protected_admin_wind_factor_answered_ms": summary(&admin_wind),
        "protected_admin_wind_factor_held_ms": summary(&admin_wind_held),
        "protected_designer_move_refused": refused,
    }))
}
