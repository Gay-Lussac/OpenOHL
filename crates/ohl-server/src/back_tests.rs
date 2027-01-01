// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O17's C4 on a network's server, on a throwaway PostgreSQL cluster (the
//! synthetic country as one model): chosen routes exported (recorded with
//! their route revisions and the perimeter) and the file brought back as
//! new branches over its routes, one per project line — an id clashing
//! with the model renamed `BRANCH-id`, a library file left out, a project
//! line brought back twice refused naming its branch, a later state as a
//! further branch, another user's file and a project made apart refused
//! whole; through the protocol as through the command line's way. A
//! property: over random edits and rights taken away between the export
//! and the return, a line comes back only if every object it changes may
//! be changed by its user on the branch — else nothing of it is kept.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ohl_session::rights::{Scope, Subject};
use ohl_session::versions::MAIN;
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use ohl_store_pg::rights::RightsCommand as R;

use crate::client::{NetJoin, join_network};
use crate::network_tests::{add_user, local, net_options};
use crate::rights_tests::{pump, pump_for};
use crate::routes_tests::{admin, model, one_model};
use crate::server::{OfflineJob, Server};
use crate::{BranchesBack, ClientMsg, OfflineExported, ServerMsg};

/// A small generator (the property's random choices, by seed).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

fn export(server: &Server, who: &str, routes: &[&str], out: &Path) -> OfflineExported {
    let v = server
        .offline(
            who,
            OfflineJob::Export {
                working_set: WorkingSetSpec {
                    name: String::new(),
                    model: "CH".into(),
                    picks: routes
                        .iter()
                        .map(|r| Pick::Route {
                            route: (*r).to_owned(),
                        })
                        .collect(),
                },
                reach: None,
                out: out.to_owned(),
            },
        )
        .unwrap();
    serde_json::from_value(v).unwrap()
}

fn back(server: &Server, who: &str, file: &Path) -> Result<BranchesBack, String> {
    server
        .offline(
            who,
            OfflineJob::ImportBranches {
                file: file.to_owned(),
            },
        )
        .map(|v| serde_json::from_value(v).unwrap())
}

/// The model as the network holds it now (a reader of its own).
fn on_network(url: &str) -> Session {
    let net = Network::connect(url).unwrap();
    Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap()
}

fn position(s: &Session, line: &str, id: &str) -> Option<[f64; 3]> {
    s.line_object_value(line, Kind::Structure, id)
        .map(|v| serde_json::from_value::<[f64; 3]>(v.value()["position"].clone()).unwrap())
}

/// Moves structure `id` of the file worked on by `dx` m.
fn shift(s: &mut Session, user: &str, id: &str, dx: f64) {
    let p = s.line().structure(id).unwrap().position;
    s.apply(
        user,
        Command::MoveStructure {
            id: id.to_owned(),
            position: [p[0] + dx, p[1], p[2]],
        },
    )
    .unwrap();
}

/// The structures on route `r` alone (no other route's), in order.
fn own_structures(m: &crate::routes_tests::Model, r: &str) -> Vec<String> {
    m.structures
        .iter()
        .filter(|(_, (routes, _))| routes.len() == 1 && routes[0] == r)
        .map(|(id, _)| id.clone())
        .collect()
}

/// The whole model (a route's export takes every section through its
/// structures, some on other routes too).
fn model_scope() -> Scope {
    Scope {
        line: Some("CH".into()),
        ..Scope::default()
    }
}

fn copy_file(from: &Path, to: &Path) {
    std::fs::copy(from, to).unwrap();
}

#[test]
fn chosen_routes_go_out_and_come_back_as_branches() {
    let Some((cluster, url)) = one_model("c4back", 300) else {
        return;
    };
    let m = model(&url, "CH");
    let r = m
        .routes
        .iter()
        .find(|r| own_structures(&m, r).len() >= 4)
        .unwrap()
        .clone();
    {
        let net = Network::connect(&url).unwrap();
        add_user(&net, "dora", "designer", model_scope());
        add_user(&net, "pat", "designer", model_scope());
    }
    let server = Server::start_network(local("c4back23"), net_options(&url)).unwrap();
    let dir: PathBuf = cluster.scratch().join("back");
    std::fs::create_dir_all(&dir).unwrap();
    // 1. The export of route r: recorded with its route revision and the
    // perimeter.
    let file = dir.join("work.ohl");
    let out = export(&server, "dora", &[r.as_str()], &file);
    assert_eq!(out.routes, std::slice::from_ref(&r));
    assert!(out.route_revisions.contains_key(&r), "{out:?}");
    assert_eq!(out.perimeter_m, 100.0);
    let record = Network::connect(&url)
        .unwrap()
        .offline_export(&out.export)
        .unwrap()
        .unwrap();
    assert_eq!(record.route_revisions, out.route_revisions);
    assert_eq!(record.perimeter, 100.0);
    {
        let s = Session::open_read_only(&file).unwrap();
        let meta = s.offline_meta().unwrap().unwrap();
        assert_eq!(meta.route_revisions, out.route_revisions);
    }
    // 2. Worked on: main moves one structure, adds one under an id the
    // model has elsewhere and changes a library file; a second project
    // line moves another; a third is main as it is.
    let own = own_structures(&m, &r);
    // A structure of the model the file does not hold (not even as
    // context).
    let elsewhere = {
        let s = Session::open_read_only(&file).unwrap();
        m.structures
            .keys()
            .find(|id| s.line().structure(id).is_none())
            .unwrap()
            .clone()
    };
    let user;
    {
        let mut s = Session::open(&file).unwrap();
        user = s.offline_meta().unwrap().unwrap().user;
        shift(&mut s, &user, &own[0], 2.0);
        let mut added = s.line().structure(&own[1]).unwrap().clone();
        added.id = elsewhere.clone();
        added.position[0] += 30.0;
        s.apply(
            &user,
            Command::Put {
                kind: Kind::Structure,
                id: elsewhere.clone(),
                value: serde_json::to_value(&added).unwrap(),
                ord: None,
            },
        )
        .unwrap();
        // A library file added: a library change.
        let (kind, name, text) = ("cables", "mine.ohlw", "x = 1");
        let id = format!("{kind}/c4-{name}");
        s.apply(
            &user,
            Command::Put {
                kind: Kind::Library,
                id: id.clone(),
                value: serde_json::json!({
                    "id": id, "kind": kind, "name": format!("c4-{name}"), "text": text
                }),
                ord: None,
            },
        )
        .unwrap();
        s.commit(&user, "T moved, one added").unwrap();
        s.create_line(&user, "phase 2", MAIN).unwrap();
        s.select_line("phase 2").unwrap();
        shift(&mut s, &user, &own[2], -3.0);
        s.commit(&user, "phase 2: another moved").unwrap();
        s.create_line(&user, "same", MAIN).unwrap();
    }
    // 3. Brought back: a branch per project line, from the export's base.
    let b = back(&server, "dora", &file).unwrap();
    assert_eq!(b.routes, std::slice::from_ref(&r));
    let line = |name: &str| b.lines.iter().find(|l| l.line == name).unwrap().clone();
    let main = line(MAIN);
    assert_eq!(main.branch.as_deref(), Some("work-main"), "{b:?}");
    let renamed = format!("work-main-{elsewhere}");
    assert_eq!(
        main.renamed,
        [format!("structure {elsewhere} ➡ {renamed}")],
        "{main:?}"
    );
    assert!(main.routes_changed.contains(&r), "{main:?}");
    assert_eq!(main.libraries_left_out.len(), 1, "{main:?}");
    assert!(main.libraries_left_out[0].contains("/c4-"), "{main:?}");
    let phase = line("phase 2");
    assert_eq!(phase.branch.as_deref(), Some("work-phase-2"), "{b:?}");
    // The same head as main's: brought back already, its branch named.
    let same = line("same");
    assert!(
        same.branch.is_none()
            && same
                .refused
                .as_deref()
                .is_some_and(|e| e.contains("brought back already, as branch work-main")),
        "{same:?}"
    );
    {
        let s = on_network(&url);
        let at_main = position(&s, MAIN, &own[0]).unwrap();
        let moved = position(&s, "work-main", &own[0]).unwrap();
        assert!((moved[0] - at_main[0] - 2.0).abs() < 1e-9);
        // The model's own object untouched on the branch; the added one
        // under its new id.
        assert_eq!(
            position(&s, "work-main", &elsewhere),
            position(&s, MAIN, &elsewhere)
        );
        assert!(position(&s, "work-main", &renamed).is_some());
        assert!(position(&s, MAIN, &renamed).is_none());
        let p2 = position(&s, "work-phase-2", &own[2]).unwrap();
        assert!((p2[0] - position(&s, MAIN, &own[2]).unwrap()[0] + 3.0).abs() < 1e-9);
        let rb = s.route_branch("work-main").unwrap();
        assert_eq!(rb.by, "dora");
        assert_eq!(rb.from, out.base);
        assert_eq!(
            rb.bases.get(&r),
            out.route_revisions.get(&r),
            "the bases are the recorded route revisions"
        );
    }
    // 4. Again: every line brought back already; nothing new made.
    let again = back(&server, "dora", &file).unwrap();
    assert!(again.lines.iter().all(|l| l.branch.is_none()), "{again:?}");
    // A later state of main: a further branch.
    {
        let mut s = Session::open(&file).unwrap();
        s.select_line(MAIN).unwrap();
        shift(&mut s, &user, &own[3], 1.0);
        s.commit(&user, "later").unwrap();
    }
    let later = back(&server, "dora", &file).unwrap();
    let main = later.lines.iter().find(|l| l.line == MAIN).unwrap();
    assert_eq!(main.branch.as_deref(), Some("work-main-2"), "{later:?}");
    // 5. Refused whole: another user's file, a project made apart.
    let e = back(&server, "pat", &file).unwrap_err();
    assert!(e.contains("made by another user"), "{e}");
    let apart = dir.join("apart.ohl");
    {
        let mut s = Session::open(&apart).unwrap();
        let example = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json");
        s.import(&ohl_line::Line::load(&example).unwrap(), "dora")
            .unwrap();
    }
    let e = back(&server, "dora", &apart).unwrap_err();
    assert!(e.contains("not exported from a network"), "{e}");
    // 6. Through the protocol: a further state, its file sent.
    {
        let mut s = Session::open(&file).unwrap();
        shift(&mut s, &user, &own[3], 1.0);
        s.commit(&user, "sent").unwrap();
    }
    let j = join_network(
        &server.invitation_for("dora"),
        "dora",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    pump(&j, &mut Vec::new(), |m| matches!(m, ServerMsg::Network(_)));
    let sent = dir.join("sent.ohl");
    copy_file(&file, &sent);
    {
        // The file as one: its log folded in.
        let s = Session::open(&sent).unwrap();
        s.checkpoint().unwrap();
    }
    j.link
        .send(ClientMsg::ImportBranches {
            id: 9,
            name: "sent.ohl".into(),
            file: crate::base64::encode(&std::fs::read(&sent).unwrap()),
        })
        .unwrap();
    let got = pump_for(&j, &mut Vec::new(), Duration::from_secs(120), |m| {
        matches!(m, ServerMsg::BranchesImported { id: 9, .. })
    });
    match got.last() {
        Some(ServerMsg::BranchesImported { result: Ok(b), .. }) => {
            let main = b.lines.iter().find(|l| l.line == MAIN).unwrap();
            assert_eq!(main.branch.as_deref(), Some("sent-main"), "{b:?}");
        }
        other => panic!("{other:?}"),
    }
    assert!(audit_has(&url, "import branches", "work-main"));
    server.stop();
}

fn audit_has(url: &str, action: &str, part: &str) -> bool {
    Network::connect(url)
        .unwrap()
        .audit_rows()
        .unwrap()
        .iter()
        .any(|a| a[2] == action && a.iter().any(|x| x.contains(part)))
}

/// Over random edits on the exported route and rights taken away from its
/// user between the export and the return: a project line comes back only
/// if every structure it moves may still be edited by its user, and then
/// as moved; else it is refused and no branch is left.
#[test]
fn what_comes_back_is_capped_by_the_rights_now() {
    let Some((cluster, url)) = one_model("c4rights", 300) else {
        return;
    };
    let m = model(&url, "CH");
    let r = m
        .routes
        .iter()
        .find(|r| own_structures(&m, r).len() >= 6)
        .unwrap()
        .clone();
    let own = own_structures(&m, &r);
    {
        let net = Network::connect(&url).unwrap();
        add_user(&net, "dora", "designer", model_scope());
    }
    let server = Server::start_network(local("c4right2"), net_options(&url)).unwrap();
    let dir: PathBuf = cluster.scratch().join("rights");
    std::fs::create_dir_all(&dir).unwrap();
    let exported = dir.join("x.ohl");
    let _ = export(&server, "dora", &[r.as_str()], &exported);
    let mut rng = Rng(0x00c4_5eed);
    let mut denied: Vec<String> = Vec::new();
    let (mut came, mut refused) = (0, 0);
    for round in 0..8 {
        // Rights taken away now and then: edit denied on one structure.
        if rng.below(3) == 0 {
            let id = own[rng.below(own.len())].clone();
            admin(
                &url,
                "admin",
                R::Assign {
                    subject: Subject::User("dora".into()),
                    role: Some("designer".into()),
                    deny: true,
                    scope: Scope {
                        line: Some("CH".into()),
                        kind: Some("structure".into()),
                        object: Some(id.clone()),
                        ..Scope::default()
                    },
                    note: String::new(),
                },
            )
            .unwrap();
            denied.push(id);
        }
        let file = dir.join(format!("r{round}.ohl"));
        copy_file(&exported, &file);
        let moved: Vec<String> = {
            let mut s = Session::open(&file).unwrap();
            let user = s.offline_meta().unwrap().unwrap().user;
            let mut moved = Vec::new();
            for _ in 0..1 + rng.below(3) {
                let id = own[rng.below(own.len())].clone();
                if !moved.contains(&id) {
                    shift(&mut s, &user, &id, 1.0 + round as f64);
                    moved.push(id);
                }
            }
            s.commit(&user, &format!("round {round}")).unwrap();
            moved
        };
        let b = back(&server, "dora", &file).unwrap();
        let l = b.lines.iter().find(|l| l.line == MAIN).unwrap();
        let allowed = moved.iter().all(|id| !denied.contains(id));
        let s = on_network(&url);
        match (&l.branch, allowed) {
            (Some(branch), true) => {
                came += 1;
                for id in &moved {
                    let (a, b) = (
                        position(&s, branch, id).unwrap(),
                        position(&s, MAIN, id).unwrap(),
                    );
                    assert!((a[0] - b[0] - 1.0 - round as f64).abs() < 1e-9, "{id}");
                }
            }
            // Refused where a moved structure is denied; also where it
            // reaches an object its user may no longer see (a section
            // through a denied structure: on the safe side) — nothing kept.
            (None, false) | (None, true)
                if !allowed
                    || l.refused
                        .as_deref()
                        .is_some_and(|e| e.contains("no access")) =>
            {
                refused += 1;
                let name = format!("r{round}-main");
                assert!(!s.is_line(&name), "{name}: nothing kept");
                assert!(s.route_branch(&name).is_err(), "{name}: no record");
            }
            (b, allowed) => panic!("round {round}: {b:?} but allowed {allowed}: {l:?}"),
        }
        // Main never changes.
        for id in &moved {
            assert_eq!(position(&s, MAIN, id), Some(m.structures[id].1));
        }
    }
    assert!(came > 0, "some lines came back");
    eprintln!("rights property: {came} came back, {refused} refused");
    server.stop();
}

/// Offline work that deletes a tower comes back, as a file and as a bundle
/// (what stops one: `ohl_session`'s offline tests).
#[test]
fn deletions_come_back_with_what_was_seen() {
    let Some((cluster, url)) = one_model("c4delete", 240) else {
        return;
    };
    let m = model(&url, "CH");
    let r = (m.routes.iter())
        .find(|r| own_structures(&m, r).len() >= 6)
        .unwrap()
        .clone();
    let ids = own_structures(&m, &r);
    {
        let net = Network::connect(&url).unwrap();
        add_user(&net, "dora", "designer", model_scope());
    }
    let server = Server::start_network(local("c4delete"), net_options(&url)).unwrap();
    let dir: PathBuf = cluster.scratch().join("deletes");
    std::fs::create_dir_all(&dir).unwrap();
    let exported = dir.join("x.ohl");
    let _ = export(&server, "dora", &[r.as_str()], &exported);
    let work = |name: &str, id: &str| -> PathBuf {
        let file = dir.join(name);
        copy_file(&exported, &file);
        let mut s = Session::open(&file).unwrap();
        let user = s.offline_meta().unwrap().unwrap().user;
        let (kind, id, confirm) = (Kind::Structure, id.to_owned(), true);
        s.apply(&user, Command::Delete { kind, id, confirm })
            .unwrap();
        s.commit(&user, "a tower less").unwrap();
        file
    };
    // (A tower whose sections all are the export's: the desktop deletes it.)
    let id = ids[ids.len() / 2].clone();
    let file = work("a.ohl", &id);
    let b = back(&server, "dora", &file).unwrap();
    let l = b.lines.iter().find(|l| l.line == MAIN).unwrap();
    let branch = l.branch.clone().unwrap_or_else(|| panic!("{l:?}"));
    let desk = Session::open(&file).unwrap();
    let s = on_network(&url);
    assert_eq!(position(&s, &branch, &id), None);
    assert!(position(&s, MAIN, &id).is_some());
    let main = s.line().clone();
    let mut left = 0;
    for x in &main.sections {
        if x.points.iter().any(|p| p.structure == id) {
            let here = s.line_object_value(&branch, Kind::Section, &x.id);
            assert!(here.is_none(), "{} is still there", x.id);
            assert!(desk.line().sections.iter().all(|d| d.id != x.id));
        } else {
            left += 1;
            assert!(s.line_object_value(&branch, Kind::Section, &x.id).is_some());
        }
    }
    assert!(left > 0);
    let bundle = desk.offline_bundle().unwrap();
    let import = |bundle: ohl_session::versions::Bundle, branch: &str| {
        server.offline(
            "dora",
            crate::server::OfflineJob::Import {
                bundle: Box::new(bundle),
                branch: Some(branch.into()),
            },
        )
    };
    // (Brought back once already.)
    let e = import(bundle, "again").unwrap_err();
    assert!(e.contains("brought back already"), "{e}");
    let other = ids[1].clone();
    let desk = Session::open(&work("b.ohl", &other)).unwrap();
    import(desk.offline_bundle().unwrap(), "as-a-bundle").unwrap();
    assert_eq!(position(&on_network(&url), "as-a-bundle", &other), None);
    server.stop();
}

/// This process's resident memory now, MB (`ps`; none where it cannot
/// say).
fn rss_mb() -> Option<f64> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .map(|kb| kb / 1024.0)
}

/// C4's measures (`OHL_C4_BENCH_PYLONS=12000 … --ignored`, the synthetic
/// country as one model, through the server hosted in this process): an
/// export of 1, 10 and all routes, and a file brought back as branches
/// with edits on 1 and on 10 routes — time on the server and the
/// process's memory. Printed as one JSON line.
#[test]
#[ignore]
fn measured_c4() {
    let pylons: usize = std::env::var("OHL_C4_BENCH_PYLONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(400);
    let rounds = 3;
    let t = std::time::Instant::now();
    let Some((cluster, url)) = one_model("c4bench", pylons) else {
        return;
    };
    let import_s = t.elapsed().as_secs_f64();
    let m = model(&url, "CH");
    let mut by_size: Vec<(usize, String)> = m
        .routes
        .iter()
        .map(|r| (own_structures(&m, r).len(), r.clone()))
        .collect();
    by_size.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let one: Vec<String> = vec![by_size[0].1.clone()];
    let ten: Vec<String> = by_size.iter().take(10).map(|x| x.1.clone()).collect();
    let all: Vec<String> = m.routes.clone();
    {
        let net = Network::connect(&url).unwrap();
        add_user(&net, "dora", "designer", model_scope());
    }
    let server = Server::start_network(local("c4bench2"), net_options(&url)).unwrap();
    let dir: PathBuf = cluster.scratch().join("bench");
    std::fs::create_dir_all(&dir).unwrap();
    let rss_start = rss_mb();
    let mut rss_peak = rss_start.unwrap_or(0.0);
    let peak = |v: &mut f64| {
        if let Some(x) = rss_mb() {
            *v = v.max(x);
        }
    };
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    let p50 = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let mut exports = serde_json::Map::new();
    let mut files: BTreeMap<&str, PathBuf> = BTreeMap::new();
    for (label, routes, n) in [("1", &one, rounds), ("10", &ten, rounds), ("all", &all, 1)] {
        let (mut wall, mut server_s) = (Vec::new(), Vec::new());
        let mut last = None;
        for k in 0..n {
            let file = dir.join(format!("export-{label}-{k}.ohl"));
            let refs: Vec<&str> = routes.iter().map(String::as_str).collect();
            let t = std::time::Instant::now();
            let out = export(&server, "dora", &refs, &file);
            wall.push(ms(t));
            server_s.push(out.seconds * 1e3);
            peak(&mut rss_peak);
            if k == 0 {
                files.insert(label, file);
            }
            last = Some(out);
        }
        let out = last.unwrap();
        exports.insert(
            label.to_owned(),
            serde_json::json!({
                "routes": routes.len(),
                "wall_ms": wall,
                "wall_p50_ms": p50(wall.clone()),
                "server_p50_ms": p50(server_s),
                "bytes": out.bytes,
                "editable": out.wanted,
                "read_only": out.context,
                "perimeter_sections": out.perimeter_sections,
            }),
        );
    }
    let rss_after_exports = rss_mb();
    // Brought back: edits on 1 route (20 structures moved) and on 10
    // routes (5 on each), a fresh copy of the export each round.
    let mut imports = serde_json::Map::new();
    for (label, routes, per) in [("1", &one, 20usize), ("10", &ten, 5usize)] {
        let (mut wall, mut server_s) = (Vec::new(), Vec::new());
        let mut puts = 0;
        for k in 0..rounds {
            let file = dir.join(format!("back-{label}-{k}.ohl"));
            copy_file(&files[label], &file);
            {
                let mut s = Session::open(&file).unwrap();
                let user = s.offline_meta().unwrap().unwrap().user;
                for r in routes.iter() {
                    for id in own_structures(&m, r).iter().take(per) {
                        shift(&mut s, &user, id, 0.01 * (k + 1) as f64);
                    }
                }
                s.commit(&user, &format!("round {k}")).unwrap();
            }
            let t = std::time::Instant::now();
            let b = back(&server, "dora", &file).unwrap();
            wall.push(ms(t));
            server_s.push(b.seconds * 1e3);
            peak(&mut rss_peak);
            let l = b.lines.iter().find(|l| l.line == MAIN).unwrap();
            assert!(l.branch.is_some(), "{l:?}");
            puts = l.puts;
        }
        imports.insert(
            label.to_owned(),
            serde_json::json!({
                "routes": routes.len(),
                "objects_put": puts,
                "wall_ms": wall,
                "wall_p50_ms": p50(wall.clone()),
                "server_p50_ms": p50(server_s),
            }),
        );
    }
    println!(
        "{}",
        serde_json::json!({
            "pylons": pylons,
            "structures": m.structures.len(),
            "routes": m.routes.len(),
            "import_s": import_s,
            "exports": exports,
            "brought_back": imports,
            "rss_mb_start": rss_start,
            "rss_mb_after_exports": rss_after_exports,
            "rss_mb_peak": rss_peak,
        })
    );
    server.stop();
}
