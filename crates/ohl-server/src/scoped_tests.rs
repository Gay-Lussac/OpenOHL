// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Scoped checks on a network's server (phase 10), on a throwaway
//! PostgreSQL cluster holding a synthetic country (each route a line,
//! towers shared by two routes twins): a check on a route with a shared
//! tower pulls in the other line's wires; a user who may see only that
//! route gets the same numbers — the hidden neighbour computed on the
//! server — without a hidden id or place; the loads on the shared tower
//! carry the other line's sections; the field says what it leaves out;
//! a change of what a result used makes it stale, told once, named only
//! as the user may see it.

use std::time::Duration;

use ohl_session::rights::Scope;
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_store_pg::Network;

use crate::client::{NetJoin, join_network};
use crate::network_tests::{add_user, local, moved, net_options, test_network, test_network_of};
use crate::rights_tests::{hidden_for, no_leak, pump, pump_for};
use crate::server::Server;
use crate::{ClientMsg, ScopedCheck, ScopedReport, ServerMsg};

pub(crate) const RULES: &str = r#"
[[rule]]
name = "other lines"
target = "other_lines"
vertical = { by_voltage = [[150, 5.0], [420, 7.0]] }
radial = { by_voltage = [[150, 4.0], [420, 6.5]] }
[[rule]]
name = "phase to phase"
target = "same_line"
radial = "3 m"
"#;

/// A line with a tower shared with another line: (its code, its route,
/// the other line, the twin there, the tower's place).
pub(crate) fn shared(url: &str, codes: &[String]) -> (String, String, String, String, [f64; 3]) {
    let net = Network::connect(url).unwrap();
    for code in codes {
        let twins = ohl_store_pg::import::twins(&net, code, 0.5).unwrap();
        if let Some(t) = twins.first() {
            let s =
                ohl_session::Session::open_on(Box::new(net.store(code).unwrap()), code).unwrap();
            let route = s.line().routes[0].id.clone();
            let p = s.line().structure(&t.structure).unwrap().position;
            return (
                code.clone(),
                route,
                t.other_line.clone(),
                t.other.clone(),
                p,
            );
        }
    }
    panic!("no shared tower")
}

/// A square area of half side `r` around `p`.
pub(crate) fn area(p: [f64; 3], r: f64) -> Pick {
    Pick::Area {
        polygon: vec![
            [p[0] - r, p[1] - r],
            [p[0] + r, p[1] - r],
            [p[0] + r, p[1] + r],
            [p[0] - r, p[1] + r],
        ],
    }
}

fn ask(
    j: &crate::client::Joined,
    log: &mut Vec<ServerMsg>,
    id: u64,
    spec: &WorkingSetSpec,
    check: ScopedCheck,
) -> Result<ScopedReport, String> {
    j.link
        .send(ClientMsg::Check {
            id,
            working_set: Some(spec.clone()),
            check,
        })
        .unwrap();
    let got = pump_for(j, log, Duration::from_secs(120), |m| {
        matches!(m, ServerMsg::CheckResult { id: i, .. } if *i == id)
            || matches!(m, ServerMsg::Notice { .. })
    });
    match got.last() {
        Some(ServerMsg::CheckResult { result, .. }) => result.clone().map(|r| *r),
        other => Err(format!("no result: {other:?}")),
    }
}

/// Gives line `code` the shipped wire library as its own, with one wire
/// type more that does not read (`faulty`).
pub(crate) fn with_a_faulty_wire_type(url: &str, code: &str) {
    let net = Network::connect(url).unwrap();
    let mut s = ohl_session::Session::open_on(Box::new(net.store(code).unwrap()), code).unwrap();
    let shipped = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
    for file in std::fs::read_dir(shipped).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        let text = match name {
            "acsr-examples.ohlw" => crate::tests::wires_with_a_second("stone/m"),
            _ if name.ends_with(".ohlw") => std::fs::read_to_string(&path).unwrap(),
            _ => continue,
        };
        s.put_library_file("admin", "cables", name, &text).unwrap();
    }
}

/// The wire types left out a report's notes say.
fn left_out(r: &ScopedReport) -> Vec<&str> {
    let notes = r.notes.iter().map(String::as_str);
    notes.filter(|n| n.contains("left out: ")).collect()
}

#[test]
fn scoped_checks_on_the_server() {
    let Some(t) = test_network("scoped", 300) else {
        return;
    };
    let (code, route, other, twin, at) = shared(&t.url, &t.codes);
    with_a_faulty_wire_type(&t.url, &code);
    with_a_faulty_wire_type(&t.url, &other);
    add_user(
        &Network::connect(&t.url).unwrap(),
        "pat",
        "designer",
        Scope {
            route: Some(route.clone()),
            ..Scope::default()
        },
    );
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    // The sections within 400 m of the shared tower (snapped out to whole
    // tension sections).
    let spec = WorkingSetSpec {
        name: String::new(),
        model: code.clone(),
        picks: vec![area(at, 400.0)],
    };
    let clearances = ScopedCheck::Clearances {
        case: "10 °C".into(),
        rules: RULES.into(),
    };
    let mut log = Vec::new();
    let admin = join_network(
        &server.invitation_for("admin"),
        "admin",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let full = ask(&admin, &mut log, 1, &spec, clearances.clone()).unwrap();
    assert_eq!(full.status, "every part checked", "{full:?}");
    assert!(full.pulled.lines.contains(&other), "{:?}", full.pulled);
    assert_eq!(full.pulled.hidden, 0);
    // The wire types left out, of the own line and the other, each once.
    // (Of several files, with the file it is in.)
    let said = |line: &str| {
        format!(
            "{line}: wire library: acsr-examples.ohlw: wire type faulty left out: does not read: "
        )
    };
    let notes = left_out(&full);
    assert_eq!(notes.len(), 2, "{:?}", full.notes);
    assert!(notes[0].starts_with(&said(&code)), "{notes:?}");
    assert!(notes[1].starts_with(&said(&other)), "{notes:?}");
    assert!(full.violations > 0, "{full:?}");
    assert!(full.reach.starts_with("wires within"), "{}", full.reach);
    assert!(
        full.findings.iter().any(|f| f
            .against
            .as_deref()
            .is_some_and(|a| a.starts_with(&format!("line {other}:")))),
        "{:?}",
        full.findings
    );
    // Pat may see the route only: the same numbers, the other line hidden.
    let before = hidden_for(&t, "pat");
    let mut pat_log = Vec::new();
    let pat = join_network(
        &server.invitation_for("pat"),
        "pat",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let mine = ask(&pat, &mut pat_log, 2, &spec, clearances.clone()).unwrap();
    assert_eq!(mine.results, full.results);
    assert_eq!(mine.violations, full.violations);
    assert!(mine.pulled.hidden > 0, "{:?}", mine.pulled);
    assert!(!mine.pulled.lines.contains(&other));
    // Of a line pat sees nothing of, not even that there is such a note.
    let notes = left_out(&mine);
    assert_eq!(notes.len(), 1, "{:?}", mine.notes);
    assert!(notes[0].starts_with(&said(&code)), "{notes:?}");
    assert!(
        !mine.notes.iter().any(|n| n.contains("a note about")),
        "{:?}",
        mine.notes
    );
    // But that something of it makes the result unsafe is told (its strings
    // have no wind area).
    assert!(
        mine.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: something left out about a neighbour")),
        "{:?}",
        mine.notes
    );
    let hidden: Vec<_> = mine.findings.iter().filter(|f| f.hidden).collect();
    assert!(!hidden.is_empty());
    for f in &hidden {
        assert_eq!(f.at, None);
        assert_eq!(
            f.against.as_deref(),
            Some("a hidden object of another line")
        );
        if f.violates {
            assert!(
                f.on.contains("limited by an object you may not see"),
                "{f:?}"
            );
        }
    }
    // The loads on the shared tower: the other line's sections in them.
    let loads = ScopedCheck::StructureLoads {
        structures: Vec::new(),
    };
    let l = ask(&admin, &mut log, 3, &spec, loads.clone()).unwrap();
    assert!(l.results > 0, "{l:?}");
    assert!(
        l.notes.iter().any(|n| n.contains("twin(s) of other lines")),
        "{:?}",
        l.notes
    );
    assert!(
        l.pulled.objects.iter().any(|o| o.contains(&twin)),
        "{:?}",
        l.pulled
    );
    let lp = ask(&pat, &mut pat_log, 4, &spec, loads).unwrap();
    assert_eq!(lp.results, l.results);
    assert!(lp.pulled.hidden > 0);
    assert!(
        lp.notes.iter().any(|n| n.contains("you may not see")),
        "{:?}",
        lp.notes
    );
    // The field says what it leaves out.
    let f = ask(
        &pat,
        &mut pat_log,
        5,
        &spec,
        ScopedCheck::Fields {
            case: "40 °C".into(),
            distance: None,
            amps: Some(500.0),
            limit_ut: Some(1.0),
        },
    )
    .unwrap();
    assert!(
        f.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE")),
        "{:?}",
        f.notes
    );
    assert!(f.findings.iter().all(|x| x.measure == "B (µT)"));
    // Bob moves the twin: the results using it are stale, once.
    let bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let net = Network::connect(&t.url).unwrap();
    let s = ohl_session::Session::open_on(Box::new(net.store(&other).unwrap()), &other).unwrap();
    let p = s.line().structure(&twin).unwrap().position;
    let mut bob_log = Vec::new();
    bob.link
        .send(ClientMsg::RequestOn {
            id: 9,
            model: other.clone(),
            op: moved(&twin, [p[0] + 0.2, p[1], p[2]]),
            line: "main".into(),
        })
        .unwrap();
    pump(&bob, &mut bob_log, |m| {
        matches!(m, ServerMsg::Response { id: 9, .. })
    });
    let got = pump(&admin, &mut log, |m| {
        matches!(m, ServerMsg::CheckStale { id: 1, .. })
    });
    let Some(ServerMsg::CheckStale { reason, .. }) = got.last() else {
        panic!()
    };
    assert!(reason.contains("changed (by bob)"), "{reason}");
    let got = pump(&pat, &mut pat_log, |m| {
        matches!(m, ServerMsg::CheckStale { id: 2, .. })
    });
    let Some(ServerMsg::CheckStale { reason, .. }) = got.last() else {
        panic!()
    };
    assert!(reason.contains("you may not see"), "{reason}");
    // Told once: a second move sends nothing more for these.
    bob.link
        .send(ClientMsg::RequestOn {
            id: 10,
            model: other.clone(),
            op: moved(&twin, p),
            line: "main".into(),
        })
        .unwrap();
    pump(&bob, &mut bob_log, |m| {
        matches!(m, ServerMsg::Response { id: 10, .. })
    });
    let until = std::time::Instant::now() + Duration::from_millis(400);
    let more = pump(&pat, &mut pat_log, |_| std::time::Instant::now() >= until);
    assert!(
        !more
            .iter()
            .any(|m| matches!(m, ServerMsg::CheckStale { id: 2, .. })),
        "{more:?}"
    );
    // Nothing pat was sent holds a hidden id or place.
    let after = hidden_for(&t, "pat");
    no_leak(&pat_log, &before, &after, "scoped checks");
    drop((admin, pat, bob));
    server.stop();
}

/// The type `tower` with the points, wire points and strings of `s`, `kn`
/// allowed at each point.
fn tower_type(s: &ohl_line::Structure, kn: f64) -> String {
    use std::fmt::Write as _;
    let local = |p| ohl_structures::structures::to_local(s.position, s.orientation_deg, p);
    let at = |p| {
        let q = local(p);
        format!("[\"{} m\", \"{} m\", \"{} m\"]", q[0], q[1], q[2])
    };
    let mut out = "format = \"ohl-structure\"\nversion = 2\nid = \"tower\"\nname = \"tower\"\n\
                   kind = \"other\"\n"
        .to_owned();
    for p in &s.points {
        let _ = write!(
            out,
            "\n[[point]]\nlabel = {:?}\npoint = {}\n",
            p.label,
            at(p.position)
        );
    }
    for w in &s.wires {
        let _ = write!(
            out,
            "\n[[wire]]\nlabel = {:?}\npoint = {}\n",
            w.label,
            at(w.position)
        );
        if let Some(set) = w.set {
            let _ = writeln!(out, "set = {set}");
        }
    }
    for x in &s.strings {
        let _ = write!(
            out,
            "\n[[string]]\nlabel = {:?}\ntop = {:?}\nwire = {:?}\nweight = \"{} N\"\nstrain = {}\n",
            x.label, x.top, x.wire, x.weight, x.strain
        );
    }
    for p in &s.points {
        let _ = write!(
            out,
            "\n[[capacity.attachment]]\npoint = {:?}\nvertical = \"{kn} kN\"\nuplift = \"{kn} kN\"\n\
             transverse = \"{kn} kN\"\nlongitudinal = \"{kn} kN\"\n",
            p.label
        );
    }
    out
}

/// **A shared tower as each line has it** (2026-12-26): the two lines hold a
/// type of one name. One version in both: every part checked, on the network
/// and offline, nothing said. The other line's weaker: the network keeps its
/// usage and names the line — not to a user who may not see it; the offline
/// file, which holds no other line's types, says that it is not all checked. A
/// twin whose points stand otherwise is said not to be the same tower.
#[test]
fn a_shared_tower_is_checked_as_each_line_has_it() {
    let Some(t) = test_network("versions", 300) else {
        return;
    };
    let (code, route, other, twin, at) = shared(&t.url, &t.codes);
    let on_route = Scope {
        route: Some(route),
        ..Scope::default()
    };
    add_user(
        &Network::connect(&t.url).unwrap(),
        "pat",
        "designer",
        on_route,
    );
    let open = |code: &str| {
        let net = Network::connect(&t.url).unwrap();
        ohl_session::Session::open_on(Box::new(net.store(code).unwrap()), code).unwrap()
    };
    let own = ohl_store_pg::import::twins(&Network::connect(&t.url).unwrap(), &code, 0.5)
        .unwrap()
        .into_iter()
        .find(|x| x.other_line == other && x.other == twin)
        .unwrap()
        .structure;
    // Each line's tower of the type, made of what stands there.
    let of_type = |code: &str, id: &str| {
        let mut s = open(code);
        let stands = s.line().structure(id).unwrap().clone();
        let text = tower_type(&stands, 40.0);
        s.put_library_file("admin", "structures", "tower.ohls", &text)
            .unwrap();
        let value = serde_json::json!({
            "id": id,
            "position": stands.position,
            "orientation_deg": stands.orientation_deg,
            "type": "tower",
        });
        s.apply(
            "admin",
            ohl_session::Command::Put {
                kind: ohl_session::Kind::Structure,
                id: id.to_owned(),
                value,
                ord: None,
            },
        )
        .unwrap();
        text
    };
    let same = of_type(&code, &own);
    {
        use ohl_structures::LibraryItem;
        let path = std::path::Path::new("tower.ohls");
        let mut types = ohl_structures::StructureLibrary::default();
        let tower = ohl_structures::StructureType::parse(path, &same).expect("a type");
        types.insert(path, tower).unwrap();
        let line = open(&code).line().clone();
        let read = line
            .resolve_with(&types, &Default::default(), None)
            .expect("the line of the typed tower");
        let wires = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
        let wires = ohl_cables::Library::load(&wires).unwrap();
        let case = ohl_weather::WeatherCase::still(
            "10 °C",
            ohl_core::units::Temperature::from_celsius(10.0),
        );
        for s in &read.sections {
            if s.points.iter().any(|p| p.structure == own) {
                ohl_line::solve::solve_one(&read, s, &wires, &case).unwrap();
            }
        }
    }
    // (The other line's tower as this one's: its own points may differ.)
    let _ = of_type(&other, &twin);
    let put = |text: &str| {
        let mut s = open(&other);
        s.put_library_file("admin", "structures", "tower.ohls", text)
            .unwrap();
    };
    let spec = WorkingSetSpec {
        name: String::new(),
        model: code.clone(),
        picks: vec![area(at, 400.0)],
    };
    let loads = ScopedCheck::StructureLoads {
        structures: vec![own.clone()],
    };
    // Each state asked of a server started on it, as the admin and as pat; and
    // of an offline file exported there.
    let ask_all = |name: &str| {
        let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
        let path = t.dir.join(format!("{name}.ohl"));
        let mut said = Vec::new();
        for user in ["admin", "pat"] {
            let j = join_network(
                &server.invitation_for(user),
                user,
                &NetJoin::default(),
                &mut |_| {},
            )
            .unwrap();
            let mut log = Vec::new();
            said.push(ask(&j, &mut log, 1, &spec, loads.clone()).unwrap());
            if user == "admin" {
                crate::offline_tests::export_via(&j, &mut log, 2, &spec, &path).unwrap();
            }
        }
        said.push(crate::offline_checks::check_offline(&path, &loads).unwrap());
        server.stop();
        said
    };
    let weaker = |r: &ScopedReport| {
        let all = r.not_all_checked.iter().chain(&r.notes);
        all.filter(|n| n.contains("as that line has it is not checked"))
            .count()
    };
    let named = |r: &ScopedReport| {
        let text = format!("{:?}", r.findings);
        text.contains(&format!("line {other}'s version of its type"))
    };
    put(&same);
    for r in ask_all("same") {
        assert!(!r.findings.is_empty(), "{r:?}");
        assert!(weaker(&r) == 0 && !named(&r), "{r:?}");
    }
    // Half as strong in the other line.
    let stands = open(&code).line().structure(&own).unwrap().clone();
    assert!(stands.points.is_empty(), "typed: its points are the type's");
    let weak = same.replace("\"40 kN\"", "\"20 kN\"");
    put(&weak);
    let r = ask_all("weak");
    assert!(named(&r[0]) && weaker(&r[0]) == 0, "{:?}", r[0]);
    assert!(
        !named(&r[1]) && !format!("{:?}", r[1]).contains(&other),
        "{:?}",
        r[1]
    );
    assert!(format!("{:?}", r[1].findings).contains("a version you may not see"));
    assert!(!named(&r[2]) && weaker(&r[2]) == 1, "{:?}", r[2]);
    // A point of the other line's 3 m higher: no one tower.
    let line = same
        .lines()
        .position(|l| l.starts_with("point = ["))
        .expect("a point");
    let higher: Vec<String> = (same.lines().enumerate())
        .map(|(k, l)| match (k == line, l.rsplit_once(", ")) {
            (true, Some((xy, _))) => format!("{xy}, \"99 m\"]"),
            _ => l.to_owned(),
        })
        .collect();
    put(&higher.join("\n"));
    for (k, r) in ask_all("higher").iter().enumerate() {
        // (Pat is told that it is unsafe, not whose tower.)
        let told = [
            "cannot be the same tower",
            "NOT ON THE SAFE SIDE: something left out about",
        ];
        let said = |n: &String| n.contains(told[usize::from(k == 1)]);
        assert!(r.not_all_checked.iter().any(said), "{r:?}");
    }
}

/// **A hidden neighbour's wire that does not solve is counted, never named**
/// (2026-12-31): a user of one route beside another line, and beside another
/// route of the same line, two of whose wires are of a type the library does
/// not hold. NOT ALL CHECKED stays said, in the field's limit too; no id, no
/// circuit, no system and no wire type of the neighbour reaches them.
#[test]
fn a_hidden_neighbours_missing_wire_is_counted_not_named() {
    const WIRE: &str = "hidden-wire-7";
    const CIRCUIT: &str = "Hidden circuit 7";
    for one_line in [false, true] {
        let name = ["hiddenwire", "hiddenroute"][usize::from(one_line)];
        let Some(t) = test_network_of(name, 150, one_line) else {
            return;
        };
        let open = |code: &str| {
            let net = Network::connect(&t.url).unwrap();
            ohl_session::Session::open_on(Box::new(net.store(code).unwrap()), code).unwrap()
        };
        let (code, other, at, route) = match one_line {
            false => {
                let (code, route, other, _, at) = shared(&t.url, &t.codes);
                (code, other, at, route)
            }
            // A tower that wires of two routes hang on.
            true => {
                let code = t.codes[0].clone();
                let mut s = open(&code);
                let line = s.line().clone();
                let keys: Vec<_> = (line.structures.iter())
                    .map(|x| (ohl_session::Kind::Structure, x.id.clone()))
                    .collect();
                let routes = s.object_routes(&keys);
                let k = routes.iter().position(|r| r.len() > 1).expect("shared");
                let route = routes[k].iter().next().unwrap().clone();
                (code.clone(), code, line.structures[k].position, route)
            }
        };
        // The neighbour's wires nearest the tower, two of them broken.
        let mut s = open(&other);
        let line = s.line().clone();
        let keys: Vec<_> = (line.sections.iter())
            .map(|x| (ohl_session::Kind::Section, x.id.clone()))
            .collect();
        let hidden_too = |r: &std::collections::BTreeSet<String>| !one_line || !r.contains(&route);
        let on_routes = s.object_routes(&keys);
        // (A system of a section on pat's route is theirs to see.)
        let known: std::collections::BTreeSet<String> = (on_routes.iter().zip(&line.sections))
            .filter(|(r, _)| !hidden_too(r))
            .filter_map(|(_, x)| x.system.clone())
            .collect();
        let mut near: Vec<(f64, usize)> = (on_routes.iter().enumerate())
            .filter(|(k, r)| hidden_too(r) && line.sections[*k].system.is_some())
            .map(|(k, _)| {
                let far = |p: &ohl_line::SectionPoint| {
                    let q = line.structure(&p.structure).unwrap().position;
                    (q[0] - at[0]).hypot(q[1] - at[1])
                };
                let points = line.sections[k].points.iter();
                (points.map(far).fold(f64::INFINITY, f64::min), k)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut broken = Vec::new();
        let mut systems = std::collections::BTreeSet::new();
        for (_, k) in &near[..2] {
            let mut x = line.sections[*k].clone();
            (x.cable, x.circuit_name) = (WIRE.into(), CIRCUIT.into());
            systems.extend(x.system.clone().filter(|y| !known.contains(y)));
            broken.push(x.id.clone());
            let put = ohl_session::Command::Put {
                kind: ohl_session::Kind::Section,
                id: x.id.clone(),
                value: serde_json::to_value(&x).unwrap(),
                ord: None,
            };
            s.apply("admin", put).unwrap();
        }
        drop(s);
        let on_route = Scope {
            route: Some(route.clone()),
            ..Scope::default()
        };
        add_user(
            &Network::connect(&t.url).unwrap(),
            "pat",
            "designer",
            on_route,
        );
        let hidden = hidden_for(&t, "pat");
        let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
        let join = |who: &str| {
            let inv = server.invitation_for(who);
            join_network(&inv, who, &NetJoin::default(), &mut |_| {}).unwrap()
        };
        let (admin, pat) = (join("admin"), join("pat"));
        let spec = WorkingSetSpec {
            name: String::new(),
            model: code.clone(),
            picks: vec![Pick::Route {
                route: route.clone(),
            }],
        };
        let magnetic = |amps| ScopedCheck::Fields {
            case: "10 °C".into(),
            distance: None,
            amps,
            limit_ut: Some(1000.0),
        };
        let checks = [
            magnetic(None),
            magnetic(Some(500.0)),
            ScopedCheck::ElectricField {
                case: "10 °C".into(),
                distance: None,
                limit_kv_m: Some(1000.0),
            },
            ScopedCheck::Clearances {
                case: "10 °C".into(),
                rules: RULES.into(),
            },
        ];
        let (mut log, mut pat_log) = (Vec::new(), Vec::new());
        for (k, check) in checks.iter().enumerate() {
            let what = format!("{name}, {k}: {}", check.name());
            let id = 1 + k as u64;
            let all = ask(&admin, &mut log, id, &spec, check.clone()).unwrap();
            let mine = ask(&pat, &mut pat_log, id, &spec, check.clone()).unwrap();
            // The admin is told which.
            let named = (all.not_all_checked.iter())
                .filter(|n| broken.iter().any(|b| n.contains(b.as_str())))
                .count();
            assert!(named >= 2, "{what}: {:?}", all.not_all_checked);
            // Pat how many, and that not everything was checked.
            for r in [&all, &mine] {
                assert_eq!(r.status, "NOT ALL CHECKED", "{what}");
            }
            let n = (all.not_all_checked.len()) - (mine.not_all_checked.len() - 1);
            let counted = format!("{n} parts of neighbours you may not see could not be read");
            assert!(
                n >= named && mine.not_all_checked.iter().any(|x| x.starts_with(&counted)),
                "{what}: {n}, {:?}",
                mine.not_all_checked
            );
            if check.name() != "clearances" {
                let open = "NOT ALL CHECKED: not every place asked was compared with the limit";
                for r in [&all, &mine] {
                    assert!(r.notes.iter().any(|n| n.starts_with(open)), "{:?}", r.notes);
                }
            }
            let text = serde_json::to_string(&mine).unwrap();
            let names = [WIRE, CIRCUIT]
                .into_iter()
                .chain(broken.iter().map(String::as_str));
            for hidden in names {
                assert!(!text.contains(hidden), "{what}: {hidden} in {text}");
            }
            // Too near a wire of the other route: told so, without its name.
            if one_line && check.name() == "clearances" {
                let hidden = mine.findings.iter().find(|f| f.hidden && f.violates);
                let f = hidden.expect("one");
                assert_eq!(f.against.as_deref(), Some("a hidden object of this line"));
                assert!(f.on.contains("limited by an object you may not see") && f.at.is_none());
                assert_eq!(mine.violations, all.violations);
            }
            // (A section's id may begin with its system's.)
            for y in &systems {
                let named = ohl_session::rights::names_id(&text, y);
                assert!(!named, "{what}: system {y} in {text}");
            }
        }
        no_leak(&pat_log, &hidden, &hidden, name);
        drop((admin, pat));
        server.stop();
    }
}

/// A clearance result of an older program (before 2026-12-17: no
/// `both_still_shapes`) is still read, and never passes for one that
/// looked at both shapes a jumper can rest in without wind: what it left
/// out is said, not on the safe side. One made now says nothing; nor does
/// an older field result, which takes no jumper's clearance.
#[test]
fn an_older_clearance_result_says_the_shape_it_left_out() {
    let old = r#"{"check":"clearances","model":"A","reach":"r","status":"every part checked",
        "findings":[],"results":3,"violations":0,
        "pulled":{"lines":[],"routes":[],"objects":[],"hidden":0,"read":0},
        "not_all_checked":[],"notes":[],"seconds":0.1}"#;
    let mut r: ScopedReport = serde_json::from_str(old).expect("an older result is read");
    assert!(!r.both_still_shapes);
    let said = ScopedReport::left_out(&r).expect("said");
    assert!(said.starts_with("NOT ON THE SAFE SIDE"), "{said}");
    r.check = "magnetic field".into();
    assert_eq!(ScopedReport::left_out(&r), None);
    (r.check, r.both_still_shapes) = ("clearances".into(), true);
    assert_eq!(ScopedReport::left_out(&r), None);
    let text = serde_json::to_string(&r).expect("written");
    let again: ScopedReport = serde_json::from_str(&text).expect("read again");
    assert_eq!(again, r);
}

/// **One model of the whole country** (2026-12-31): a check on one route reads
/// the wires of the other routes near and gives a user of that route alone the
/// numbers of who sees everything, naming no hidden route; the loads on the
/// towers of several routes are found without being named; on the worker, from
/// a part of the line, as on the authority, from the whole; stale when a hidden
/// route's wire near moves.
#[test]
fn a_route_of_one_model_is_checked_with_the_routes_near() {
    let Some(t) = test_network_of("one-model", 240, true) else {
        return;
    };
    let code = t.codes[0].clone();
    let net = Network::connect(&t.url).unwrap();
    let line = ohl_session::Session::open_on(Box::new(net.store(&code).unwrap()), &code)
        .unwrap()
        .line()
        .clone();
    let section_routes: std::collections::BTreeMap<String, _> = {
        let mut s =
            ohl_session::Session::open_on(Box::new(net.store(&code).unwrap()), &code).unwrap();
        let keys: Vec<_> = (line.sections.iter())
            .map(|s| (ohl_session::Kind::Section, s.id.clone()))
            .collect();
        let on = s.object_routes(&keys);
        keys.into_iter().map(|(_, id)| id).zip(on).collect()
    };
    let shared: Vec<Vec<String>> = (line.structure_routes().into_values())
        .filter(|r| r.len() > 1)
        .collect();
    let checks = [
        ScopedCheck::Clearances {
            case: "10 °C".into(),
            rules: "[[rule]]\nname = \"near\"\ntarget = \"same_line\"\nradial = \"60 m\"\n".into(),
        },
        ScopedCheck::StructureLoads {
            structures: Vec::new(),
        },
        ScopedCheck::Fields {
            case: "10 °C".into(),
            distance: None,
            amps: Some(500.0),
            limit_ut: Some(1.0),
        },
    ];
    let spec = |route: &str| WorkingSetSpec {
        name: String::new(),
        model: code.clone(),
        picks: vec![Pick::Route {
            route: route.to_owned(),
        }],
    };
    let start = |check_worker: bool| {
        let options = crate::network::NetOptions {
            check_worker,
            ..net_options(&t.url)
        };
        Server::start_network(local("abcd2345"), options).unwrap()
    };
    let join = |server: &Server, user: &str| {
        let how = NetJoin::default();
        join_network(&server.invitation_for(user), user, &how, &mut |_| {}).unwrap()
    };
    // A route with a tower of several and another route's wire near.
    let server = start(true);
    let admin = join(&server, "admin");
    let mut log = Vec::new();
    let (mut tried, mut asked) = (std::collections::BTreeSet::new(), 0);
    let (route, hidden) = (shared.iter().flatten())
        .filter(|r| tried.insert((*r).clone()))
        .find_map(|r| {
            asked += 1;
            let got = ask(&admin, &mut log, asked, &spec(r), checks[0].clone()).unwrap();
            let away = got.pulled.objects.iter().find_map(|o| {
                let s = o.strip_prefix(&format!("line {code}: section "))?;
                (!section_routes[s].contains(r)).then(|| s.to_owned())
            })?;
            Some((r.clone(), away))
        })
        .expect("a route with another one near");
    drop(admin);
    server.stop();
    add_user(
        &Network::connect(&t.url).unwrap(),
        "pat",
        "designer",
        Scope {
            route: Some(route.clone()),
            ..Scope::default()
        },
    );
    let before = hidden_for(&t, "pat");
    let mut pat_log = Vec::new();
    let mut reports = |worker: bool, user: &str| -> Vec<ScopedReport> {
        let server = start(worker);
        let j = join(&server, user);
        let mut log = Vec::new();
        let out = (checks.iter().zip(1..))
            .map(|(c, id)| {
                let r = ask(&j, &mut log, id, &spec(&route), c.clone()).unwrap();
                ScopedReport { seconds: 0.0, ..r }
            })
            .collect();
        if user == "pat" {
            pat_log.append(&mut log);
        }
        drop(j);
        server.stop();
        out
    };
    let full = reports(true, "admin");
    let text = |r: &[ScopedReport]| serde_json::to_string(r).unwrap();
    assert_eq!(text(&full), text(&reports(false, "admin")));
    let mine = reports(true, "pat");
    assert_eq!(text(&mine), text(&reports(false, "pat")));
    for (a, b) in full.iter().zip(&mine) {
        assert_eq!((a.results, a.violations), (b.results, b.violations));
        assert_eq!(a.status, b.status, "{:?} {:?}", a.notes, b.notes);
        let lowest = |r: &ScopedReport| r.findings.iter().map(|f| f.value).fold(f64::MAX, f64::min);
        assert_eq!(lowest(a), lowest(b), "{}", a.check);
    }
    // The other route's wires near: named to who may see them, else counted.
    let near = &full[0].pulled;
    assert!(near.routes.len() > 1 && near.hidden == 0, "{near:?}");
    assert!(mine[0].pulled.hidden > 0, "{:?}", mine[0].pulled);
    assert!(mine[0].findings.iter().any(|f| f.hidden && f.at.is_none()));
    // The towers of several routes, found without being named.
    let on = |r: &ScopedReport, words: &str| {
        (r.notes.iter()).any(|n| n.contains(": on several routes (") && n.contains(words))
    };
    assert!(full[1].results > 0 && on(&full[1], &route), "{:?}", full[1]);
    assert!(!on(&full[1], "you may not see"));
    assert!(on(&mine[1], "1 you may not see"), "{:?}", mine[1].notes);
    // A tower of the hidden wire near moves: stale, not named.
    let server = start(true);
    let pat = join(&server, "pat");
    let bob = join(&server, "bob");
    ask(&pat, &mut pat_log, 7, &spec(&route), checks[0].clone()).unwrap();
    let away = line.sections.iter().find(|s| s.id == hidden).unwrap();
    let on = line.structure_routes();
    let tower = (away.points.iter().map(|p| &p.structure))
        .find(|s| !on[*s].contains(&route))
        .and_then(|s| line.structure(s))
        .expect("a tower of the other route alone");
    let p = tower.position;
    let mut bob_log = Vec::new();
    bob.link
        .send(ClientMsg::RequestOn {
            id: 9,
            model: code.clone(),
            op: moved(&tower.id, [p[0] + 0.2, p[1], p[2]]),
            line: "main".into(),
        })
        .unwrap();
    pump(&bob, &mut bob_log, |m| {
        matches!(m, ServerMsg::Response { id: 9, .. })
    });
    let got = pump(&pat, &mut pat_log, |m| {
        matches!(m, ServerMsg::CheckStale { id: 7, .. })
    });
    let Some(ServerMsg::CheckStale { reason, .. }) = got.last() else {
        panic!()
    };
    assert!(reason.contains("you may not see"), "{reason}");
    let after = hidden_for(&t, "pat");
    no_leak(&pat_log, &before, &after, "one model");
    drop((pat, bob));
    server.stop();
}
