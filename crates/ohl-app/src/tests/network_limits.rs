// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A field against its limit, asked of a network, of the offline file
//! exported there and of the field windows on that file (2026-12-31): the
//! three agree on what is over it, on what is exactly at it, and that a wire
//! left out takes the green away. The lines are invented (synthetic country).

use std::path::Path;
use std::time::{Duration, Instant};

use ohl_document::Judgement;
use ohl_electrical::limit::Judged;
use ohl_server::client::{Incoming, Joined, NetJoin, join_network};
use ohl_server::network::NetOptions;
use ohl_server::server::{Options, Server};
use ohl_server::{ClientMsg, ScopedCheck, ScopedReport, ServerMsg};
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use ohl_store_pg::import::{ImportOptions, import, twins};
use ohl_store_pg::rights::RightsCommand;

use super::*;
use crate::field_common::FieldPage;
use crate::model::Sources;

const CASE: &str = "10 °C";
const AMPS: f64 = 500.0;

/// Which field.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Field {
    Magnetic,
    Electric,
}
use Field::{Electric, Magnetic};

impl Field {
    fn check(self, limit: Option<f64>) -> ScopedCheck {
        match self {
            Magnetic => ScopedCheck::Fields {
                case: CASE.into(),
                distance: None,
                amps: Some(AMPS),
                limit_ut: limit,
            },
            Electric => ScopedCheck::ElectricField {
                case: CASE.into(),
                distance: None,
                limit_kv_m: limit,
            },
        }
    }
}

/// The server's answer to `ask`, as `take` finds it.
fn answer<T>(j: &Joined, ask: ClientMsg, take: impl Fn(ServerMsg) -> Option<T>) -> T {
    j.link.send(ask).unwrap();
    let started = Instant::now();
    let mut told = Vec::new();
    while started.elapsed() < Duration::from_secs(300) {
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(ServerMsg::Notice { text })) => told.push(text),
            Some(Incoming::Msg(m)) => {
                if let Some(t) = take(m) {
                    return t;
                }
            }
            Some(Incoming::Closed(why)) => panic!("closed: {why}, {told:?}"),
            None => {}
        }
    }
    panic!("no answer: {told:?}");
}

/// Asks a check of the network and of the file: their reports.
type Ask<'a> = &'a dyn Fn(&ScopedCheck) -> [ScopedReport; 2];

/// What `asks` asks of the network at `url` and of the working set exported
/// there to `file`: each check's two reports.
fn reports(url: &str, spec: &WorkingSetSpec, file: &Path, asks: &dyn Fn(Ask<'_>)) {
    let options = Options {
        bind: "127.0.0.1:0".parse().unwrap(),
        code: Some("abcd2345".into()),
        newcomers: None,
        ..Options::default()
    };
    let net = NetOptions {
        database: url.to_owned(),
        idle_solve: false,
        ..NetOptions::default()
    };
    let server = Server::start_network(options, net).unwrap();
    let invitation = server.invitation_for("tester");
    let j = join_network(&invitation, "tester", &NetJoin::default(), &mut |_| {}).unwrap();
    let export = ClientMsg::ExportWorkingSet {
        id: 1,
        working_set: spec.clone(),
        reach: None,
    };
    let exported = answer(&j, export, |m| match m {
        ServerMsg::WorkingSetExported { result, .. } => Some(result.unwrap()),
        _ => None,
    });
    std::fs::write(file, ohl_server::base64::decode(&exported.file).unwrap()).unwrap();
    asks(&|check| {
        let ask = ClientMsg::Check {
            id: 2,
            working_set: Some(spec.clone()),
            check: check.clone(),
        };
        let of_net = answer(&j, ask, |m| match m {
            ServerMsg::CheckResult { result, .. } => Some(*result.unwrap()),
            _ => None,
        });
        let of_file = ohl_server::offline_checks::check_offline(file, check).unwrap();
        [of_net, of_file]
    });
    server.stop();
}

/// The field window on the offline file `ws`, the working set's spans ticked,
/// its profiles the network's (the plane ground, ±50 m, every 5 m).
fn window(ws: &Path) -> Harness<'static, App> {
    let sources = Sources {
        file: ws.to_path_buf(),
        point_budget: 1000,
        corridor: 60.0,
        user: Some("tester".into()),
        // (The cases the network takes for a line without its own.)
        weather: Some(root().join("libraries/weather/default-weather-cases.ohlwc")),
        ..Sources::default()
    };
    let mut m = crate::model::load(sources, &|_| {}).unwrap();
    m.library = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 800.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run_steps(3);
    h
}

/// How the window judges `field` with `limit`: its verdict, its notes and the
/// largest value compared.
fn judged(
    h: &mut Harness<'_, App>,
    field: Field,
    sections: &[String],
    limit: f64,
) -> (Judgement, String, Vec<String>, f64) {
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    let case = (r.model.cases.iter())
        .position(|c| c.case.name == CASE)
        .unwrap();
    macro_rules! ask {
        ($w:expr) => {{
            let w = $w;
            w.set_limit(Some(limit));
            w.common.tick_sections(&r.model, sections);
            w.common.page = FieldPage::Profiles;
            (w.common.height, w.common.width, w.common.step) = (1.0, 50.0, 5.0);
            w.show(case);
            w.start(&r.model, &ctx);
        }};
    }
    match field {
        Magnetic => {
            for c in ohl_electrical::magnetic::circuits(&r.model.line) {
                r.magnetic_field.set_current(&c.label(), AMPS);
            }
            r.magnetic_field.others_amps = AMPS.to_string();
            ask!(&mut r.magnetic_field);
        }
        Electric => {
            r.electric_field.use_plane_ground();
            ask!(&mut r.electric_field);
        }
    }
    let of = |j: &Option<Judged>, notes: &[String]| {
        let j = j.as_ref().expect("a limit");
        let (judgement, line) = j.verdict(notes);
        let top = j.places.values().map(|p| p.value).fold(0.0, f64::max);
        (judgement, line, notes.to_vec(), top)
    };
    let started = Instant::now();
    loop {
        h.run_steps(2);
        let r = h.state_mut().ready().unwrap();
        let answer = match field {
            Magnetic => (!r.magnetic_field.common.job.running())
                .then_some(r.magnetic_field.common.job.result.as_ref())
                .flatten()
                .map(|a| a.as_ref().map(|a| of(&a.judged, &a.field.notes))),
            Electric => (!r.electric_field.common.job.running())
                .then_some(r.electric_field.common.job.result.as_ref())
                .flatten()
                .map(|a| a.as_ref().map(|a| of(&a.judged, &a.field.notes))),
        };
        if let Some(a) = answer {
            return a.unwrap();
        }
        assert!(started.elapsed() < Duration::from_secs(1800), "no field");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The note of what is over the limit.
fn exceeded(notes: &[String]) -> Option<&String> {
    notes.iter().find(|n| n.starts_with("LIMIT EXCEEDED"))
}

#[test]
fn a_fields_limit_is_judged_alike_on_the_network_its_file_and_in_the_window() {
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-limits") else {
        return;
    };
    cluster.create_db("net");
    let url = cluster.url("net");
    let dir = cluster.scratch();
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 150,
        ..Default::default()
    })
    .unwrap();
    let files =
        ohl_synth::project::write_line_projects(&country, &dir.join("lines"), "tester").unwrap();
    let (code, spec) = {
        let net = Network::connect_writer(&url).unwrap();
        let mut codes = Vec::new();
        for (code, path, _) in files {
            let mut o = ImportOptions::new(&code, "tester");
            o.revision = false;
            import(&net, &path, &o).unwrap();
            codes.push(code);
        }
        let user = "tester".to_owned();
        net.rights_command("tester", &RightsCommand::Bootstrap { user })
            .unwrap();
        // The spans about a tower shared with another line.
        let shared = |c: &String| twins(&net, c, 0.5).unwrap().into_iter().next();
        let (code, twin) = (codes.iter())
            .find_map(|c| Some((c.clone(), shared(c)?)))
            .expect("a shared tower");
        let s = Session::open_on(Box::new(net.store(&code).unwrap()), &code).unwrap();
        let [x, y, _] = s.line().structure(&twin.structure).unwrap().position;
        let r = 400.0;
        let polygon = [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(a, b)| [x + a, y + b]);
        let spec = WorkingSetSpec {
            name: String::new(),
            model: code.clone(),
            picks: vec![Pick::Area {
                polygon: polygon.to_vec(),
            }],
        };
        (code, spec)
    };
    cluster.wait_for_locks_gone("net");

    let whole = dir.join("whole.ohl");
    let sections = |file: &Path| -> Vec<String> {
        let held = Session::open(file).unwrap();
        let part = held.part().unwrap();
        let of = part.iter().filter(|(k, _)| *k == Kind::Section);
        of.map(|(_, id)| id.clone()).collect()
    };
    reports(&url, &spec, &whole, &|ask| {
        let sections = sections(&whole);
        let mut h = window(&whole);
        for field in [Magnetic, Electric] {
            // Without a limit nothing is said of one.
            let free = ask(&field.check(None));
            for r in &free {
                assert!(
                    r.all_checked(),
                    "{field:?} {:?} {:?}",
                    r.not_all_checked,
                    r.notes
                );
                assert!(r.failing().is_none() && r.counted().ends_with("no limit given"));
                assert!(
                    !r.notes.iter().any(|n| n.contains("the limit")),
                    "{:?}",
                    r.notes
                );
            }
            let mut tops: Vec<f64> = free[0].findings.iter().map(|f| f.value).collect();
            tops.sort_by(f64::total_cmp);
            tops.dedup();
            let top = *tops.last().unwrap();
            assert!(top > 0.0 && tops.len() > 1, "{tops:?}");

            // One place over it: by how much, in the window's words.
            let below = tops[tops.len() - 2];
            let limit = below + (top - below) / 2.0;
            let [net, file] = ask(&field.check(Some(limit)));
            let (judgement, verdict, notes, here) = judged(&mut h, field, &sections, limit);
            assert_eq!(judgement, Judgement::Over, "{verdict}");
            let said = exceeded(&notes).expect("the window");
            assert!(said.contains("(over the limit by "), "{said}");
            for r in [&net, &file] {
                assert_eq!(exceeded(&r.notes), Some(said), "{:?}", r.notes);
                assert!(r.violations > 0 && r.all_checked(), "{r:?}");
                let place = "compared with the limit only at the places computed: one station";
                assert!(r.notes.iter().any(|n| n.contains(place)), "{:?}", r.notes);
                let text = crate::network_offline::report_text(r);
                let over = format!("{} over the limit;", r.violations);
                assert!(r.failing().is_some() && text.contains(&over), "{text}");
                assert_eq!(text.matches("VIOLATED").count(), 1, "{text}");
            }
            assert_eq!(net.violations, file.violations);

            // Exactly at it: holds.
            for r in &ask(&field.check(Some(top))) {
                assert_eq!((r.violations, exceeded(&r.notes)), (0, None), "{field:?}");
                assert!(!r.findings.iter().any(|f| f.violates), "{:?}", r.findings);
                assert!(r.all_checked(), "{:?}", r.notes);
            }
            // (The window solves the wires itself: its own largest value, a few
            // millionths off the network's.)
            assert!((here - top).abs() < 1e-5 * top, "{field:?} {here} {top}");
            let (judgement, verdict, notes, _) = judged(&mut h, field, &sections, here);
            assert_eq!(judgement, Judgement::Holds, "{verdict}");
            assert_eq!(exceeded(&notes), None);
        }
    });

    // A wire of the working set that does not solve, the limit far away.
    {
        let net = Network::connect(&url).unwrap();
        let mut s = Session::open_on(Box::new(net.store(&code).unwrap()), &code).unwrap();
        let of = sections(&whole);
        assert!(of.len() > 1, "{of:?}");
        let slack = Command::SetStringing {
            section: of[0].clone(),
            stringing: ohl_line::Stringing::tension(100.0, 10.0),
        };
        s.apply("tester", slack).unwrap();
    }
    let missing = dir.join("missing.ohl");
    reports(&url, &spec, &missing, &|ask| {
        let sections = sections(&missing);
        let mut h = window(&missing);
        for field in [Magnetic, Electric] {
            let reports = ask(&field.check(Some(1000.0)));
            let (judgement, verdict, notes, _) = judged(&mut h, field, &sections, 1000.0);
            assert_eq!(judgement, Judgement::NotAllChecked, "{verdict}");
            let open = |notes: &[String]| {
                let said = "NOT ALL CHECKED: not every place asked was compared with the limit";
                notes.iter().any(|n| n.starts_with(said))
            };
            assert!(open(&notes), "{notes:?}");
            for r in &reports {
                assert_eq!(r.status, "NOT ALL CHECKED");
                assert!(r.violations == 0 && open(&r.notes), "{:?}", r.notes);
            }
        }
    });
}
